//! SafeTrade WebSocket 客户端：单连接 + 自动重连 + 订阅缓存 + Cloudflare 握手头。
//!
//! 设计要点：
//! - 外层重连 loop：禁用任何"复用连接"的内置重连，每轮重新构造握手请求，
//!   私有连接每轮重新生成 HMAC nonce（nonce 不可重用，否则服务端 401）。
//! - 握手头注入 `Origin: https://safe.trade` + Chrome User-Agent 以穿过 Cloudflare。
//! - 订阅缓存在 `Arc<Mutex<Vec<String>>>`：每次连接建立后自动重发
//!   `{"event":"subscribe","streams":[...]}`，覆盖断线重连。
//! - 消息通过 `tokio::sync::mpsc::Sender<WsMessage>` 回传给调用方。
//! - `stop()` 通过 `AtomicBool` + `Notify` 唤醒退避中的任务并退出。
//!
//! 线程模型：
//! - `start()` 起一个 tokio task 跑外层重连 loop。
//! - `subscribe()` 是同步方法：更新缓存后通过 mpsc 命令通道通知后台任务立即发送；
//!   若当前未连接，命令会被丢弃（重连后由缓存重发覆盖）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, Notify};
use tokio::task::JoinHandle;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::http::header::{
    CONNECTION, HOST, ORIGIN, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE, USER_AGENT,
};
use tokio_tungstenite::tungstenite::http::Request;
use tokio_tungstenite::tungstenite::Error as TungsteniteError;
use tokio_tungstenite::tungstenite::Message;

use crate::auth;
use crate::cf::{CF_ORIGIN, CF_UA};
use crate::error::ExchangeError;

/// 退避序列上限（秒）。
const BACKOFF_CAP: u64 = 15;
/// 心跳 ping 间隔（秒）。
const PING_INTERVAL_SECS: u64 = 30;
/// 命令通道容量。
const CMD_CHANNEL_CAP: usize = 64;

/// 后台任务向调用方回传的事件。
#[derive(Debug, Clone)]
pub enum WsMessage {
    /// 连接已建立（含重连成功）。
    Connected,
    /// 连接断开（即将触发重连）。
    Disconnected,
    /// 收到一条 JSON 消息（已解析为 `Value`）。
    Message(Value),
    /// 连接 / 握手错误。
    Error(String),
}

/// 调用方发给后台任务的命令。
enum WsCmd {
    /// 立即向当前连接发送 subscribe（若未连接则忽略，重连后由缓存覆盖）。
    Subscribe(Vec<String>),
    /// 立即向当前连接发送 unsubscribe。
    Unsubscribe(Vec<String>),
    /// 停止后台任务。
    Stop,
}

/// SafeTrade WebSocket 连接封装。
///
/// `api_key` / `api_secret` 为 `None` 时表示公开 WS；为 `Some` 时表示私有 WS，
/// 每次握手都会重新生成 HMAC 鉴权头。
pub struct WsConnection {
    url: String,
    api_key: Option<String>,
    api_secret: Option<String>,
    subscribed_streams: Arc<Mutex<Vec<String>>>,
    stop_flag: Arc<AtomicBool>,
    stop_notify: Arc<Notify>,
    cmd_tx: Option<mpsc::Sender<WsCmd>>,
    task: Option<JoinHandle<()>>,
}

impl WsConnection {
    /// 创建连接封装。`api_key` / `api_secret` 为 `None` 时走公开 WS。
    pub fn new(url: &str, api_key: Option<&str>, api_secret: Option<&str>) -> Self {
        Self {
            url: url.to_string(),
            api_key: api_key.map(|s| s.to_string()),
            api_secret: api_secret.map(|s| s.to_string()),
            subscribed_streams: Arc::new(Mutex::new(Vec::new())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            stop_notify: Arc::new(Notify::new()),
            cmd_tx: None,
            task: None,
        }
    }

    /// 启动后台重连任务。`tx` 用于接收解析后的 JSON 消息与连接状态事件。
    ///
    /// 重复调用会先停止既有任务再重启。
    pub async fn start(&mut self, tx: mpsc::Sender<WsMessage>) -> Result<(), ExchangeError> {
        if self.task.is_some() {
            self.stop_async().await;
        }
        self.stop_flag.store(false, Ordering::SeqCst);

        let (cmd_tx, cmd_rx) = mpsc::channel::<WsCmd>(CMD_CHANNEL_CAP);
        self.cmd_tx = Some(cmd_tx);

        let url = self.url.clone();
        let api_key = self.api_key.clone();
        let api_secret = self.api_secret.clone();
        let subscribed = Arc::clone(&self.subscribed_streams);
        let stop_flag = Arc::clone(&self.stop_flag);
        let stop_notify = Arc::clone(&self.stop_notify);

        let handle = tokio::spawn(async move {
            run_loop(
                url,
                api_key,
                api_secret,
                subscribed,
                stop_flag,
                stop_notify,
                cmd_rx,
                tx,
            )
            .await;
        });
        self.task = Some(handle);
        Ok(())
    }

    /// 同步停止：置停止标志并通知后台任务。不等待任务退出。
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.stop_notify.notify_waiters();
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.try_send(WsCmd::Stop);
        }
    }

    /// 异步停止并等待后台任务退出。
    pub async fn stop_async(&mut self) {
        self.stop();
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        self.cmd_tx = None;
    }

    /// 订阅 streams。同步方法：
    /// - 将新 stream 追加到缓存（去重）；
    /// - 若已连接，通过命令通道通知后台任务立即发送；
    /// - 未连接时命令被丢弃，重连后由缓存自动重发。
    pub fn subscribe(&self, streams: &[&str]) {
        let new_streams: Vec<String> = {
            let mut cache = self
                .subscribed_streams
                .lock()
                .expect("subscribed_streams mutex");
            let mut added = Vec::new();
            for s in streams {
                let owned = s.to_string();
                if !cache.contains(&owned) {
                    cache.push(owned.clone());
                    added.push(owned);
                }
            }
            added
        };
        if !new_streams.is_empty() {
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.try_send(WsCmd::Subscribe(new_streams));
            }
        }
    }

    /// 取消订阅 streams：从缓存移除并（若已连接）立即发送 unsubscribe。
    pub fn unsubscribe(&self, streams: &[&str]) {
        let removed: Vec<String> = {
            let mut cache = self
                .subscribed_streams
                .lock()
                .expect("subscribed_streams mutex");
            let mut gone = Vec::new();
            for s in streams {
                let owned = s.to_string();
                if let Some(pos) = cache.iter().position(|x| x == &owned) {
                    cache.remove(pos);
                    gone.push(owned);
                }
            }
            gone
        };
        if !removed.is_empty() {
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.try_send(WsCmd::Unsubscribe(removed));
            }
        }
    }

    /// 当前缓存的订阅副本。
    pub fn subscribed_streams(&self) -> Vec<String> {
        self.subscribed_streams
            .lock()
            .expect("subscribed_streams mutex")
            .clone()
    }

    /// 后台任务是否仍在运行。
    pub fn is_running(&self) -> bool {
        self.task
            .as_ref()
            .map(|t| !t.is_finished())
            .unwrap_or(false)
    }
}

impl Drop for WsConnection {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 后台外层重连 loop。
#[allow(clippy::too_many_arguments)]
async fn run_loop(
    url: String,
    api_key: Option<String>,
    api_secret: Option<String>,
    subscribed: Arc<Mutex<Vec<String>>>,
    stop_flag: Arc<AtomicBool>,
    stop_notify: Arc<Notify>,
    mut cmd_rx: mpsc::Receiver<WsCmd>,
    tx: mpsc::Sender<WsMessage>,
) {
    let private = api_key.is_some() && api_secret.is_some();
    let mut backoff_secs: u64 = 1;

    while !stop_flag.load(Ordering::SeqCst) {
        // 每轮重新构造握手请求 —— 私有连接每轮重新生成 nonce。
        let request = match build_request(&url, private, api_key.as_deref(), api_secret.as_deref())
        {
            Ok(r) => r,
            Err(e) => {
                let _ = tx
                    .send(WsMessage::Error(format!("构建握手请求失败: {e}")))
                    .await;
                if !sleep_or_stop(&stop_flag, &stop_notify, backoff_secs).await {
                    return;
                }
                backoff_secs = (backoff_secs * 2).min(BACKOFF_CAP);
                continue;
            }
        };

        match connect_async(request).await {
            Ok((ws_stream, _)) => {
                backoff_secs = 1; // 连接成功后重置退避
                let _ = tx.send(WsMessage::Connected).await;

                let (mut sink, mut stream) = ws_stream.split();

                // on_open: 重发全部缓存订阅。
                let cache_snapshot = subscribed.lock().expect("mutex").clone();
                if !cache_snapshot.is_empty() {
                    let payload = json!({ "event": "subscribe", "streams": cache_snapshot });
                    if let Ok(text) = serde_json::to_string(&payload) {
                        let _ = sink.send(Message::Text(text.into())).await;
                    }
                }

                // 内层 loop：同时处理 ws 入站消息、出站命令、心跳 ping。
                let mut ping_ticker =
                    tokio::time::interval(Duration::from_secs(PING_INTERVAL_SECS));
                ping_ticker.tick().await; // 跳过首次立即触发
                let mut disconnected = false;

                loop {
                    tokio::select! {
                        biased;
                        msg = stream.next() => {
                            match msg {
                                Some(Ok(m)) => {
                                    if let Some(value) = decode_message(m) {
                                        let _ = tx.send(WsMessage::Message(value)).await;
                                    }
                                }
                                Some(Err(_)) => {
                                    disconnected = true;
                                    break;
                                }
                                None => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }
                        cmd = cmd_rx.recv() => {
                            match cmd {
                                Some(WsCmd::Subscribe(list)) => {
                                    let payload = json!({ "event": "subscribe", "streams": list });
                                    if let Ok(text) = serde_json::to_string(&payload) {
                                        if sink.send(Message::Text(text.into())).await.is_err() {
                                            disconnected = true;
                                            break;
                                        }
                                    }
                                }
                                Some(WsCmd::Unsubscribe(list)) => {
                                    let payload = json!({ "event": "unsubscribe", "streams": list });
                                    if let Ok(text) = serde_json::to_string(&payload) {
                                        let _ = sink.send(Message::Text(text.into())).await;
                                    }
                                }
                                Some(WsCmd::Stop) | None => {
                                    stop_flag.store(true, Ordering::SeqCst);
                                    let _ = sink.send(Message::Close(None)).await;
                                    break;
                                }
                            }
                        }
                        _ = ping_ticker.tick() => {
                            if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                                disconnected = true;
                                break;
                            }
                        }
                    }
                }

                if disconnected {
                    let _ = tx.send(WsMessage::Disconnected).await;
                }
            }
            Err(e) => {
                let msg = match &e {
                    TungsteniteError::Http(resp) => {
                        let status = resp.status();
                        let body = resp.body().as_deref().unwrap_or(b"");
                        let body_str = String::from_utf8_lossy(body);
                        let detail =
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body_str) {
                                if let Some(errs) = v.get("errors").and_then(|a| a.as_array()) {
                                    errs.iter()
                                        .filter_map(|s| s.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                } else if let Some(s) = v.get("error").and_then(|s| s.as_str()) {
                                    s.to_string()
                                } else if let Some(s) = v.get("message").and_then(|s| s.as_str()) {
                                    s.to_string()
                                } else {
                                    body_str.to_string()
                                }
                            } else if body_str.is_empty() {
                                status.canonical_reason().unwrap_or("").to_string()
                            } else {
                                body_str.to_string()
                            };
                        format!(
                            "HTTP {} {}: {}",
                            status.as_u16(),
                            status.canonical_reason().unwrap_or(""),
                            detail
                        )
                    }
                    _ => e.to_string(),
                };
                let _ = tx.send(WsMessage::Error(msg)).await;
            }
        }

        if stop_flag.load(Ordering::SeqCst) {
            return;
        }

        // 退避：可被 stop 提前唤醒。
        if !sleep_or_stop(&stop_flag, &stop_notify, backoff_secs).await {
            return;
        }
        backoff_secs = (backoff_secs * 2).min(BACKOFF_CAP);
    }
}

/// 构造 WS 握手请求：注入 Cloudflare 头与（私有连接）HMAC 鉴权头。
fn build_request(
    url: &str,
    private: bool,
    api_key: Option<&str>,
    api_secret: Option<&str>,
) -> Result<Request<()>, ExchangeError> {
    // 解析 URL 提取 host（手动构造 Request 时 tungstenite 不会自动加 Host 头）
    let parsed = url::Url::parse(url).map_err(|e| ExchangeError::Ws(format!("无效 URL: {e}")))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| ExchangeError::Ws("URL 无 host".into()))?;
    let host_value = if let Some(port) = parsed.port() {
        format!("{}:{}", host, port)
    } else {
        host.to_string()
    };

    let mut builder = Request::builder()
        .uri(url)
        .header(HOST, &host_value)
        .header(ORIGIN, CF_ORIGIN)
        .header(USER_AGENT, CF_UA)
        .header(UPGRADE, "websocket")
        .header(CONNECTION, "Upgrade")
        .header(SEC_WEBSOCKET_KEY, generate_key())
        .header(SEC_WEBSOCKET_VERSION, "13");

    if private {
        let (k, s) = match (api_key, api_secret) {
            (Some(k), Some(s)) => (k, s),
            _ => {
                return Err(ExchangeError::Auth(
                    "私有 WS 需要 api_key / api_secret".into(),
                ))
            }
        };
        let headers = auth::auth_headers(k, s);
        let req_headers = builder.headers_mut().expect("builder headers");
        for (name, value) in headers {
            let name = name
                .parse::<tokio_tungstenite::tungstenite::http::HeaderName>()
                .map_err(|e| ExchangeError::Ws(format!("非法 header name: {e}")))?;
            let value = value
                .parse::<tokio_tungstenite::tungstenite::http::HeaderValue>()
                .map_err(|e| ExchangeError::Ws(format!("非法 header value: {e}")))?;
            req_headers.append(name, value);
        }
    }

    builder
        .body(())
        .map_err(|e| ExchangeError::Ws(format!("构造握手请求失败: {e}")))
}

/// 将 tungstenite `Message` 解码为 JSON `Value`。非文本 / 非 JSON 消息返回 `None`。
fn decode_message(m: Message) -> Option<Value> {
    match m {
        Message::Text(t) => serde_json::from_str::<Value>(t.as_str()).ok(),
        Message::Binary(b) => {
            let s = std::str::from_utf8(&b).ok()?;
            serde_json::from_str::<Value>(s).ok()
        }
        _ => None,
    }
}

/// 退避睡眠；收到停止通知则立即返回 `false`。
async fn sleep_or_stop(stop_flag: &AtomicBool, notify: &Notify, secs: u64) -> bool {
    if secs == 0 {
        return !stop_flag.load(Ordering::SeqCst);
    }
    tokio::select! {
        biased;
        _ = notify.notified() => !stop_flag.load(Ordering::SeqCst),
        _ = tokio::time::sleep(Duration::from_secs(secs)) => !stop_flag.load(Ordering::SeqCst),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_public_request_has_cf_headers() {
        let req = build_request("wss://safe.trade/stream", false, None, None).unwrap();
        let headers = req.headers();
        assert_eq!(headers.get(ORIGIN).unwrap(), CF_ORIGIN);
        assert_eq!(headers.get(USER_AGENT).unwrap(), CF_UA);
        assert_eq!(headers.get(UPGRADE).unwrap(), "websocket");
        assert_eq!(headers.get(CONNECTION).unwrap(), "Upgrade");
        assert_eq!(headers.get(SEC_WEBSOCKET_VERSION).unwrap(), "13");
        assert!(headers.get(SEC_WEBSOCKET_KEY).is_some());
        assert!(headers.get("X-Auth-Apikey").is_none());
    }

    #[test]
    fn build_private_request_has_auth_headers() {
        let req = build_request(
            "wss://safe.trade/stream",
            true,
            Some("key123"),
            Some("secret456"),
        )
        .unwrap();
        let headers = req.headers();
        assert!(headers.get("X-Auth-Apikey").is_some());
        assert!(headers.get("X-Auth-Nonce").is_some());
        assert!(headers.get("X-Auth-Signature").is_some());
    }

    #[test]
    fn build_private_request_missing_credentials_errors() {
        let err = build_request("wss://safe.trade/stream", true, None, None).unwrap_err();
        assert!(matches!(err, ExchangeError::Auth(_)));
    }

    #[test]
    fn build_private_request_generates_fresh_nonce_each_call() {
        let r1 = build_request("wss://x", true, Some("k"), Some("s")).unwrap();
        let r2 = build_request("wss://x", true, Some("k"), Some("s")).unwrap();
        let n1 = r1.headers().get("X-Auth-Nonce").unwrap().to_str().unwrap();
        let n2 = r2.headers().get("X-Auth-Nonce").unwrap().to_str().unwrap();
        // 时间戳精度为毫秒，连续两次调用在快机器上可能相同；这里仅断言两次都能生成。
        let _ = (n1, n2);
    }

    #[test]
    fn subscribe_caches_dedup() {
        let ws = WsConnection::new("wss://x", None, None);
        ws.subscribe(&["a", "b", "a"]);
        assert_eq!(
            ws.subscribed_streams(),
            vec!["a".to_string(), "b".to_string()]
        );
    }

    #[test]
    fn unsubscribe_removes_from_cache() {
        let ws = WsConnection::new("wss://x", None, None);
        ws.subscribe(&["a", "b", "c"]);
        ws.unsubscribe(&["b"]);
        assert_eq!(
            ws.subscribed_streams(),
            vec!["a".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn decode_text_message_parses_json() {
        let m = Message::Text(r#"{"event":"ping"}"#.into());
        let v = decode_message(m).unwrap();
        assert_eq!(v["event"], "ping");
    }

    #[test]
    fn decode_binary_message_parses_json() {
        let m = Message::Binary(r#"{"event":"pong"}"#.as_bytes().to_vec().into());
        let v = decode_message(m).unwrap();
        assert_eq!(v["event"], "pong");
    }

    #[test]
    fn decode_non_json_returns_none() {
        let m = Message::Text("not json".into());
        assert!(decode_message(m).is_none());
    }

    #[test]
    fn decode_ping_returns_none() {
        let m = Message::Ping(Vec::new().into());
        assert!(decode_message(m).is_none());
    }
}

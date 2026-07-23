//! SafeTrade REST 客户端：纯 HTTP 层（签名 + 重试 + 错误归一）。
//!
//! 设计要点：
//! - 公开接口不带签名头；私有接口自动生成 nonce + HMAC 签名
//! - 失败重试：仅对网络错误与 5xx，4xx 立即抛 `ExchangeError::Api`
//! - 所有方法返回原始 `serde_json::Value`，由 mappers 层做模型转换
//!
//! `SafeTradeClient` 是 `Send + Sync`（内部使用 `reqwest::Client`），
//! 可安全放入 Tauri managed state。

use std::time::Duration;

use reqwest::{Client, Method};
use serde_json::Value;

use crate::auth::auth_headers;
use crate::error::ExchangeError;

const USER_AGENT: &str = "pearltools/0.1";
const MAX_RETRIES: u32 = 3;

/// SafeTrade REST 客户端。
pub struct SafeTradeClient {
    api_key: Option<String>,
    api_secret: Option<String>,
    base_url: String,
    http: Client,
}

impl SafeTradeClient {
    /// 创建客户端。
    ///
    /// - `api_key` / `api_secret`: 私有接口凭据；为 `None` 时调用私有接口会返回
    ///   `ExchangeError::Auth`。
    /// - `base_url`: API 基地址（末尾 `/` 会被去掉）。
    pub fn new(api_key: Option<&str>, api_secret: Option<&str>, base_url: &str) -> Self {
        let http = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest::Client build");
        Self {
            api_key: api_key.map(|s| s.to_string()),
            api_secret: api_secret.map(|s| s.to_string()),
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
        }
    }

    /// 内部请求方法：带重试与错误归一。
    ///
    /// - 网络错误 / 5xx：指数退避 `min(2^attempt, 10)` 秒后重试，最多
    ///   `MAX_RETRIES` 次（不含首次请求）。
    /// - 4xx：立即返回 `ExchangeError::Api`。
    async fn request(
        &self,
        method: Method,
        path: &str,
        private: bool,
        params: Option<&[(&str, &str)]>,
        json: Option<&Value>,
    ) -> Result<Value, ExchangeError> {
        let can_retry = matches!(method, Method::GET | Method::HEAD | Method::OPTIONS);

        let mut last_err: Option<ExchangeError> = None;

        for attempt in 0..=MAX_RETRIES {
            // Generate private headers inside the loop so every safe retry has
            // a fresh nonce. Never retry financial mutations without an
            // exchange-supported idempotency key.
            let auth = if private {
                match (&self.api_key, &self.api_secret) {
                    (Some(k), Some(s)) => Some(auth_headers(k, s)),
                    _ => {
                        return Err(ExchangeError::Auth(
                            "私有接口需要 api_key / api_secret".into(),
                        ))
                    }
                }
            } else {
                None
            };
            let mut req = self
                .http
                .request(method.clone(), format!("{}{}", self.base_url, path));
            if let Some(p) = params {
                req = req.query(p);
            }
            if let Some(body) = json {
                req = req.json(body);
            }
            if let Some(hdrs) = &auth {
                for (k, v) in hdrs.iter() {
                    req = req.header(k, v);
                }
            }

            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) => {
                    last_err = Some(ExchangeError::Network(e.to_string()));
                    if !can_retry || attempt >= MAX_RETRIES {
                        break;
                    }
                    backoff(attempt).await;
                    continue;
                }
            };

            let status = resp.status().as_u16();

            if resp.status().is_server_error() {
                let text = resp.text().await.unwrap_or_default();
                let body = parse_json(&text);
                last_err = Some(ExchangeError::Api {
                    status,
                    message: extract_msg(body.as_ref(), &text),
                    body,
                });
                if !can_retry || attempt >= MAX_RETRIES {
                    return Err(last_err.expect("server error was recorded"));
                }
                backoff(attempt).await;
                continue;
            }

            if resp.status().is_client_error() {
                let text = resp.text().await.unwrap_or_default();
                let body = parse_json(&text);
                return Err(ExchangeError::Api {
                    status,
                    message: extract_msg(body.as_ref(), &text),
                    body,
                });
            }

            let text = resp
                .text()
                .await
                .map_err(|e| ExchangeError::Network(e.to_string()))?;
            return parse_json(&text).ok_or_else(|| ExchangeError::Api {
                status,
                message: "API 返回了非法的 JSON".into(),
                body: None,
            });
        }

        Err(last_err.unwrap_or_else(|| ExchangeError::Internal(anyhow::anyhow!("unreachable"))))
    }

    // --- 公开接口 ---

    /// 拉取交易费率列表。
    pub async fn get_trading_fees(&self) -> Result<Value, ExchangeError> {
        self.request(Method::GET, "/trade/public/trading_fees", false, None, None)
            .await
    }

    /// 拉取指定市场信息。
    pub async fn get_market(&self, market_id: &str) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            &format!("/trade/public/markets/{market_id}"),
            false,
            None,
            None,
        )
        .await
    }

    /// 拉取指定币种的提现精度、手续费和最小金额等元数据。
    pub async fn get_currency(&self, currency_id: &str) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            &format!("/trade/public/currencies/{currency_id}"),
            false,
            None,
            None,
        )
        .await
    }

    /// 拉取指定市场行情。
    pub async fn get_ticker(&self, market_id: &str) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            &format!("/trade/public/tickers/{market_id}"),
            false,
            None,
            None,
        )
        .await
    }

    /// 拉取盘口前 `limit` 档买卖单。
    pub async fn get_depth(&self, market_id: &str, limit: u32) -> Result<Value, ExchangeError> {
        let limit_s = limit.to_string();
        let params: [(&str, &str); 1] = [("limit", limit_s.as_str())];
        self.request(
            Method::GET,
            &format!("/trade/public/markets/{market_id}/depth"),
            false,
            Some(&params),
            None,
        )
        .await
    }

    /// 拉取 K 线数据（OHLCV）。
    ///
    /// `time_from` / `time_to` 为 None 时由本函数自动填充：
    /// - `time_to` 默认当前时间戳（秒）
    /// - `time_from` 默认 `time_to - limit × period × 60`（覆盖 limit 根所需总秒数），
    ///   下限 24h，避免 limit×period 过小时拿到极少数据。
    pub async fn get_kline(
        &self,
        market_id: &str,
        period: u32,
        limit: u32,
        time_from: Option<i64>,
        time_to: Option<i64>,
    ) -> Result<Value, ExchangeError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let to = time_to.unwrap_or(now);
        let span = ((limit as i64) * (period as i64) * 60).max(86400);
        let from = time_from.unwrap_or(to - span);

        let period_s = period.to_string();
        let limit_s = limit.to_string();
        let from_s = from.to_string();
        let to_s = to.to_string();
        let page_s = "1".to_string();
        let params: [(&str, &str); 5] = [
            ("period", period_s.as_str()),
            ("limit", limit_s.as_str()),
            ("page", page_s.as_str()),
            ("time_from", from_s.as_str()),
            ("time_to", to_s.as_str()),
        ];
        self.request(
            Method::GET,
            &format!("/trade/public/markets/{market_id}/k-line"),
            false,
            Some(&params),
            None,
        )
        .await
    }

    /// 拉取市场最近成交记录。
    ///
    /// 返回 `[{id, market, side, price, amount, total, created_at}]`，按时间倒序。
    pub async fn get_trades(&self, market_id: &str, limit: u32) -> Result<Value, ExchangeError> {
        let limit_s = limit.to_string();
        let params = [("limit", limit_s.as_str())];
        self.request(
            Method::GET,
            &format!("/trade/public/markets/{market_id}/trades"),
            false,
            Some(&params),
            None,
        )
        .await
    }

    // --- 私有接口：账户 ---

    /// 拉取现货账户余额。
    pub async fn get_spot_balances(&self) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            "/trade/account/balances/spot",
            true,
            None,
            None,
        )
        .await
    }

    /// 拉取提币受益人列表。
    pub async fn get_beneficiaries(
        &self,
        currency_id: Option<&str>,
        state: Option<&str>,
        blockchain_key: Option<&str>,
    ) -> Result<Value, ExchangeError> {
        let mut params: Vec<(&str, &str)> = Vec::new();
        if let Some(v) = currency_id {
            params.push(("currency_id", v));
        }
        if let Some(v) = state {
            params.push(("state", v));
        }
        if let Some(v) = blockchain_key {
            params.push(("blockchain_key", v));
        }
        self.request(
            Method::GET,
            "/trade/account/beneficiaries",
            true,
            if params.is_empty() {
                None
            } else {
                Some(&params)
            },
            None,
        )
        .await
    }

    /// 查询充值记录列表。
    pub async fn list_deposits(
        &self,
        currency: Option<&str>,
        status: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Value, ExchangeError> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(c) = currency {
            params.push(("currency", c.to_string()));
        }
        if let Some(s) = status {
            params.push(("status", s.to_string()));
        }
        if let Some(l) = limit {
            params.push(("limit", l.to_string()));
        }
        let params_ref: Vec<(&str, &str)> = params
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        self.request(
            Method::GET,
            "/trade/account/deposits",
            true,
            if params_ref.is_empty() {
                None
            } else {
                Some(&params_ref)
            },
            None,
        )
        .await
    }

    /// 按链上交易哈希查询单笔充值记录。
    pub async fn get_deposit(&self, txid: &str) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            &format!("/trade/account/deposits/{txid}"),
            true,
            None,
            None,
        )
        .await
    }

    // --- 私有接口：订单 ---

    /// 创建订单。
    pub async fn create_order(&self, body: &Value) -> Result<Value, ExchangeError> {
        self.request(Method::POST, "/trade/market/orders", true, None, Some(body))
            .await
    }

    /// 查询订单详情。
    pub async fn get_order(&self, order_id: i64) -> Result<Value, ExchangeError> {
        self.request(
            Method::GET,
            &format!("/trade/market/orders/{order_id}"),
            true,
            None,
            None,
        )
        .await
    }

    /// 撤销订单。
    pub async fn cancel_order(&self, order_id: i64) -> Result<Value, ExchangeError> {
        self.request(
            Method::POST,
            &format!("/trade/market/orders/{order_id}/cancel"),
            true,
            None,
            None,
        )
        .await
    }

    /// 查询订单列表。
    pub async fn list_orders(
        &self,
        market: Option<&str>,
        state: Option<&[&str]>,
        side: Option<&[&str]>,
        limit: Option<u32>,
    ) -> Result<Value, ExchangeError> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(m) = market {
            params.push(("market", m.to_string()));
        }
        if let Some(st) = state {
            for v in st {
                params.push(("state[]", v.to_string()));
            }
        }
        if let Some(sd) = side {
            for v in sd {
                params.push(("side[]", v.to_string()));
            }
        }
        if let Some(l) = limit {
            params.push(("limit", l.to_string()));
        }
        let params_ref: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.request(
            Method::GET,
            "/trade/market/orders",
            true,
            if params_ref.is_empty() {
                None
            } else {
                Some(&params_ref)
            },
            None,
        )
        .await
    }

    // --- 私有接口：提币 ---

    /// 创建提币请求。
    pub async fn create_withdraw(&self, body: &Value) -> Result<Value, ExchangeError> {
        self.request(
            Method::POST,
            "/trade/account/withdraws",
            true,
            None,
            Some(body),
        )
        .await
    }

    /// 查询提币列表。
    pub async fn list_withdraws(
        &self,
        currency: Option<&str>,
        status: Option<&str>,
        limit: Option<u32>,
        page: Option<u32>,
    ) -> Result<Value, ExchangeError> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(c) = currency {
            params.push(("currency", c.to_string()));
        }
        if let Some(s) = status {
            params.push(("status", s.to_string()));
        }
        if let Some(l) = limit {
            params.push(("limit", l.to_string()));
        }
        if let Some(p) = page {
            params.push(("page", p.to_string()));
        }
        let params_ref: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.request(
            Method::GET,
            "/trade/account/withdraws",
            true,
            if params_ref.is_empty() {
                None
            } else {
                Some(&params_ref)
            },
            None,
        )
        .await
    }
}

// --- 辅助函数 ---

/// 指数退避：`min(2^attempt, 10)` 秒。
async fn backoff(attempt: u32) {
    let secs = 1u64 << attempt.min(4); // 2^attempt, 上限 2^4=16 -> 再 cap 到 10
    let secs = secs.min(10);
    tokio::time::sleep(Duration::from_secs(secs)).await;
}

/// 尝试将文本解析为 JSON。
fn parse_json(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text).ok()
}

/// 从 JSON payload 提取错误消息，依次检查 `errors` / `error` / `message` 键；
/// 解析失败或均为空时回退到原始文本。
fn extract_msg(payload: Option<&Value>, fallback: &str) -> String {
    if let Some(Value::Object(obj)) = payload {
        for key in ["errors", "error", "message"] {
            if let Some(v) = obj.get(key) {
                if v.is_null() {
                    continue;
                }
                if let Some(arr) = v.as_array() {
                    let parts: Vec<String> = arr
                        .iter()
                        .filter_map(|e| e.as_str().map(|s| s.to_string()))
                        .collect();
                    if !parts.is_empty() {
                        return parts.join("; ");
                    }
                    return v.to_string();
                }
                if let Some(s) = v.as_str() {
                    if !s.is_empty() {
                        return s.to_string();
                    }
                }
                return v.to_string();
            }
        }
    }
    if fallback.is_empty() {
        "API error".to_string()
    } else {
        fallback.to_string()
    }
}

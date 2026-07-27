//! 交易所 Tauri commands（封装 SafeTradeClient + mappers）。
//!
//! 每个 command 从 `ExchangeState` 取出 `SafeTradeClient`，调用对应 REST 方法，
//! 经 `mappers` 转换为强类型后返回。
//!
//! `exchange_ws_start` / `exchange_ws_stop` 管理 SafeTrade 公开 / 私有 WebSocket：
//! 启动时分别创建一条公开和私有 `WsConnection`，spawn 后台任务把 `WsMessage` 转成
//! Tauri 事件推送给前端。旧的 `exchange_connect` / `exchange_disconnect` 保留为别名
//! 直接调用新实现，避免破坏前端旧 API。

use log::{error, info, warn};
use pearl_exchange::client::SafeTradeClient;
use pearl_exchange::error::ExchangeError;
use pearl_exchange::mappers;
use pearl_exchange::state::ExchangeState;
use pearl_exchange::types::{
    Balance, Beneficiary, CreateOrderParams, CreateWithdrawParams, Currency, Deposit, Market,
    Order, OrderBookDepth, Ticker, Withdraw,
};
use pearl_exchange::ws::{WsConnection, WsMessage};
use pearl_system::config::AppConfig;
use pearl_system::secrets::{SecretStore, SAFETRADE_API_KEY, SAFETRADE_API_SECRET};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::sync::Mutex as StdMutex;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;

/// 锁定客户端：取 tokio 异步锁，返回 guard（tokio 的 `lock()` 不返回 `Result`，
/// 因此无 poison 错误）。guard 跨 `.await` 持有是 `Send` 安全的。
async fn lock_client<'a>(
    state: &'a State<'_, ExchangeState>,
) -> tokio::sync::MutexGuard<'a, SafeTradeClient> {
    state.client.lock().await
}

// --- 公开接口 ---

/// 拉取指定市场行情。
#[tauri::command]
pub async fn exchange_ticker(
    state: State<'_, ExchangeState>,
    market: String,
) -> Result<Ticker, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_ticker(&market).await?;
    Ok(mappers::map_ticker(&raw))
}

/// 拉取盘口买卖单（`limit` 档）。
#[tauri::command]
pub async fn exchange_depth(
    state: State<'_, ExchangeState>,
    market: String,
    limit: u32,
) -> Result<OrderBookDepth, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_depth(&market, limit).await?;
    Ok(mappers::map_depth(&raw))
}

/// 拉取 K 线（OHLCV）。`time_from` / `time_to` 缺省时由 `limit` × `period` 自动推算。
#[tauri::command]
pub async fn exchange_kline(
    state: State<'_, ExchangeState>,
    market: String,
    period: u32,
    limit: u32,
    time_from: Option<i64>,
    time_to: Option<i64>,
) -> Result<Value, ExchangeError> {
    let now = chrono::Utc::now().timestamp();
    let to = time_to.unwrap_or(now);
    // period 单位是分钟。覆盖 limit 根所需的总秒数。
    let from = time_from.unwrap_or(to - (limit as i64) * (period as i64) * 60);
    let client = lock_client(&state).await;
    client
        .get_kline(&market, period, limit, Some(from), Some(to))
        .await
}

/// 拉取市场最近成交记录（REST 公开接口）。
#[tauri::command]
pub async fn exchange_trades(
    state: State<'_, ExchangeState>,
    market: String,
    limit: Option<u32>,
) -> Result<Value, ExchangeError> {
    let client = lock_client(&state).await;
    client.get_trades(&market, limit.unwrap_or(50)).await
}

/// 拉取交易费率列表（原始 JSON，结构由前端解析）。
#[tauri::command]
pub async fn exchange_trading_fees(
    state: State<'_, ExchangeState>,
) -> Result<Value, ExchangeError> {
    let client = lock_client(&state).await;
    client.get_trading_fees().await
}

/// 拉取指定市场信息。
#[tauri::command]
pub async fn exchange_market(
    state: State<'_, ExchangeState>,
    market: String,
) -> Result<Market, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_market(&market).await?;
    Ok(mappers::map_market(&raw))
}

#[tauri::command]
pub async fn exchange_currency(
    state: State<'_, ExchangeState>,
    currency: String,
    blockchain_key: Option<String>,
) -> Result<Currency, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_currency(&currency).await?;
    match blockchain_key {
        Some(blockchain_key) => mappers::map_currency_for_network(&raw, &blockchain_key)
            .ok_or_else(|| {
                ExchangeError::Validation(format!(
                    "SafeTrade 没有返回所选网络 {blockchain_key} 的币种元数据"
                ))
            }),
        None => Ok(mappers::map_currency(&raw)),
    }
}

// --- 私有接口：账户 ---

/// 拉取现货账户余额列表。
#[tauri::command]
pub async fn exchange_balances_spot(
    state: State<'_, ExchangeState>,
) -> Result<Vec<Balance>, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_spot_balances().await?;
    let arr = raw.as_array().cloned().unwrap_or_else(Vec::new);
    Ok(arr.iter().map(mappers::map_balance).collect())
}

/// 拉取提币受益人列表（可按 `currency_id` / `state` / `blockchain_key` 过滤）。
#[tauri::command]
pub async fn exchange_beneficiaries(
    state: State<'_, ExchangeState>,
    currency_id: Option<String>,
    state_filter: Option<String>,
    blockchain_key: Option<String>,
) -> Result<Vec<Beneficiary>, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client
        .get_beneficiaries(
            currency_id.as_deref(),
            state_filter.as_deref(),
            blockchain_key.as_deref(),
        )
        .await?;
    let arr = raw.as_array().cloned().unwrap_or_default();
    Ok(arr.iter().map(mappers::map_beneficiary).collect())
}

/// 查询充值记录（可按 `currency` / `status` / `limit` 过滤）。
#[tauri::command]
pub async fn exchange_deposits_list(
    state: State<'_, ExchangeState>,
    currency: Option<String>,
    status: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<Deposit>, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client
        .list_deposits(currency.as_deref(), status.as_deref(), limit)
        .await?;
    let arr = raw.as_array().cloned().unwrap_or_default();
    Ok(arr.iter().map(mappers::map_deposit).collect())
}

/// 按链上交易哈希查询单笔充值记录。
#[tauri::command]
pub async fn exchange_deposit_get(
    state: State<'_, ExchangeState>,
    txid: String,
) -> Result<Deposit, ExchangeError> {
    if txid.trim().is_empty() {
        return Err(ExchangeError::Validation("交易哈希不能为空".into()));
    }
    let client = lock_client(&state).await;
    let raw = client.get_deposit(txid.trim()).await?;
    Ok(mappers::map_deposit(&raw))
}

// --- 私有接口：订单 ---

/// 创建订单。
#[tauri::command]
pub async fn exchange_place_order(
    state: State<'_, ExchangeState>,
    market: String,
    side: String,
    amount: Option<Decimal>,
    price: Option<Decimal>,
    total: Option<Decimal>,
    stop_price: Option<Decimal>,
) -> Result<Order, ExchangeError> {
    if market.trim().is_empty() {
        return Err(ExchangeError::Validation("市场不能为空".into()));
    }
    if side != "buy" && side != "sell" {
        return Err(ExchangeError::Validation(
            "交易方向无效，请使用 buy 或 sell".into(),
        ));
    }
    if let Some(ref a) = amount {
        if *a <= Decimal::ZERO {
            return Err(ExchangeError::Validation("数量必须大于零".into()));
        }
    }
    if let Some(ref p) = price {
        if *p <= Decimal::ZERO {
            return Err(ExchangeError::Validation("价格必须大于零".into()));
        }
    }
    info!("[Exchange] 下单: market={market}, side={side}, amount={amount:?}, price={price:?}");
    let params = CreateOrderParams {
        market,
        side,
        amount,
        price,
        total,
        stop_price,
    };
    let body = serde_json::to_value(&params)?;
    let client = lock_client(&state).await;
    let raw = client.create_order(&body).await?;
    let order = mappers::map_order(&raw);
    info!(
        "[Exchange] 下单成功: id={}, state={}",
        order.id, order.state
    );
    Ok(order)
}

/// 查询订单详情。
#[tauri::command]
pub async fn exchange_get_order(
    state: State<'_, ExchangeState>,
    id: i64,
) -> Result<Order, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.get_order(id).await?;
    Ok(mappers::map_order(&raw))
}

/// 撤销订单。
#[tauri::command]
pub async fn exchange_cancel_order(
    state: State<'_, ExchangeState>,
    id: i64,
) -> Result<Order, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client.cancel_order(id).await?;
    Ok(mappers::map_order(&raw))
}

/// 查询订单列表（可按 `market` / `state` / `side` / `limit` 过滤）。
///
/// `state` / `side` 接受单个字符串；底层 REST 调用将其作为 `state[]` / `side[]`
/// 数组参数传递（SafeTrade 支持单值数组）。
#[tauri::command]
pub async fn exchange_orders_list(
    state: State<'_, ExchangeState>,
    market: Option<String>,
    order_state: Option<String>,
    side: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<Order>, ExchangeError> {
    let state_vec: Vec<String> = order_state.into_iter().collect();
    let side_vec: Vec<String> = side.into_iter().collect();
    let state_refs: Vec<&str> = state_vec.iter().map(|s| s.as_str()).collect();
    let side_refs: Vec<&str> = side_vec.iter().map(|s| s.as_str()).collect();
    let client = lock_client(&state).await;
    let raw: Value = client
        .list_orders(
            market.as_deref(),
            if state_refs.is_empty() {
                None
            } else {
                Some(&state_refs)
            },
            if side_refs.is_empty() {
                None
            } else {
                Some(&side_refs)
            },
            limit,
        )
        .await?;
    let arr = raw.as_array().cloned().unwrap_or_default();
    Ok(arr.iter().map(mappers::map_order).collect())
}

// --- 私有接口：提币 ---

/// 创建提币请求。
#[tauri::command]
pub async fn exchange_withdraw_create(
    state: State<'_, ExchangeState>,
    currency: String,
    blockchain_key: String,
    amount: Decimal,
    beneficiary_id: i64,
) -> Result<Withdraw, ExchangeError> {
    if currency.trim().is_empty() {
        return Err(ExchangeError::Validation("币种不能为空".into()));
    }
    if blockchain_key.trim().is_empty() {
        return Err(ExchangeError::Validation("区块链标识不能为空".into()));
    }
    if amount <= Decimal::ZERO {
        return Err(ExchangeError::Validation("金额必须大于零".into()));
    }
    if beneficiary_id <= 0 {
        return Err(ExchangeError::Validation("白名单地址无效".into()));
    }
    info!("[Exchange] 提币: currency={currency}, amount={amount}, beneficiary_id={beneficiary_id}");
    let params = CreateWithdrawParams {
        currency,
        blockchain_key,
        amount,
        beneficiary_id: Some(beneficiary_id),
    };
    let body = serde_json::to_value(&params)?;
    let client = lock_client(&state).await;
    let raw = client.create_withdraw(&body).await?;
    let withdraw = mappers::map_withdraw(&raw);
    info!(
        "[Exchange] 提币成功: id={}, status={}",
        withdraw.id, withdraw.status
    );
    Ok(withdraw)
}

/// 查询提币列表（可按 `currency` / `status` / `limit` 过滤）。
#[tauri::command]
pub async fn exchange_withdraws_list(
    state: State<'_, ExchangeState>,
    currency: Option<String>,
    status: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<Withdraw>, ExchangeError> {
    let client = lock_client(&state).await;
    let raw = client
        .list_withdraws(currency.as_deref(), status.as_deref(), limit, None)
        .await?;
    let arr = raw.as_array().cloned().unwrap_or_default();
    Ok(arr.iter().map(mappers::map_withdraw).collect())
}

// --- WebSocket 生命周期 ---

/// 从 AppConfig + SecretStore 解析公开 / 私有 WebSocket 的 URL 与凭据。
///
/// - 公开 URL: `{ws_url}/websocket/public`（ws_url 为空则用默认 `wss://safe.trade/api/v2`）。
/// - 私有 URL: `{ws_url}/websocket/private`，凭据从 keyring 读取；
///   任一字段缺失则不启动私有连接（返回 `(public_url, None)`）。
fn resolve_ws_endpoints(secrets: &SecretStore) -> (String, Option<(String, String, String)>) {
    let cfg = AppConfig::load().unwrap_or_else(|_| AppConfig::default_config());
    let mut base = cfg.exchange.safetrade.ws_url.trim().to_string();
    if base.is_empty() {
        base = "wss://safe.trade/api/v2".to_string();
    }
    let base = base.trim_end_matches('/').to_string();
    let public_url = format!("{base}/websocket/public");
    let private_url = format!("{base}/websocket/private");

    let api_key = secrets.get(SAFETRADE_API_KEY).ok().flatten();
    let api_secret = secrets.get(SAFETRADE_API_SECRET).ok().flatten();
    let private = match (api_key, api_secret) {
        (Some(k), Some(s)) if !k.is_empty() && !s.is_empty() => Some((private_url, k, s)),
        _ => None,
    };
    (public_url, private)
}

/// spawn 后台 task：把 `WsMessage` 转换为 Tauri 事件并 `app.emit` 给前端。
///
/// 事件命名约定：
/// - `exchange:ws:<channel>` 连接状态（`{ "kind": "connected" | "disconnected" | "error", ... }`）
/// - 公开消息：`exchange:tickers` / `exchange:depth`（按 stream 后缀分发）
/// - 私有消息：`exchange:order` / `exchange:balance`
fn spawn_ws_forwarder(app: AppHandle, channel: &'static str, mut rx: mpsc::Receiver<WsMessage>) {
    tauri::async_runtime::spawn(async move {
        let status_event = format!("exchange:ws:{channel}");
        while let Some(msg) = rx.recv().await {
            match msg {
                WsMessage::Connected => {
                    info!("[WS:{channel}] 连接成功");
                    let _ = app.emit(&status_event, json!({ "kind": "connected" }));
                }
                WsMessage::Disconnected => {
                    warn!("[WS:{channel}] 连接断开，即将重连");
                    let _ = app.emit(&status_event, json!({ "kind": "disconnected" }));
                }
                WsMessage::Error(e) => {
                    error!("[WS:{channel}] 连接错误: {e}");
                    let _ = app.emit(&status_event, json!({ "kind": "error", "message": e }));
                }
                WsMessage::Message(value) => {
                    dispatch_payload(&app, channel, &value);
                }
            }
        }
    });
}

/// 根据 SafeTrade WS 消息的 JSON 结构分发到具体事件。
///
/// SafeTrade 的消息形如 `{ "<stream>.update": {...} }` 或 `{ "<market>.trades": [...] }`，
/// 这里做最小映射：
/// - 公开：`trades` → `exchange:trades`；`tickers` → `exchange:tickers`；`depth` → `exchange:depth`。
/// - 私有：`order` → `exchange:order`；`trade` → `exchange:trade`；`balance` → `exchange:balance`。
///
/// 命中以外的消息原样推到通用 `exchange:ws:<channel>:raw` 事件。
fn dispatch_payload(app: &AppHandle, channel: &str, value: &Value) {
    if let Some(obj) = value.as_object() {
        for (key, payload) in obj {
            let k = key.to_ascii_lowercase();
            // 顺序敏感：先匹配更具体的子串
            let event = if k.contains("trades") {
                Some("exchange:trades")
            } else if k.contains("tickers") {
                Some("exchange:tickers")
            } else if k.contains("depth") {
                Some("exchange:depth")
            } else if k.contains("order") {
                Some("exchange:order")
            } else if k.contains("trade") {
                Some("exchange:trade")
            } else if k.contains("balance") {
                Some("exchange:balance")
            } else {
                None
            };
            if let Some(ev) = event {
                let _ = app.emit(ev, json!({ "stream": key, "data": payload }));
                return;
            }
        }
    }
    let _ = app.emit(&format!("exchange:ws:{channel}:raw"), value.clone());
}

/// 启动 SafeTrade WebSocket：分别建立公开 / 私有连接并订阅默认 streams。
///
/// 公开订阅：`global.tickers`、`{default_market}.depth`。
/// 私有订阅：`order`、`balance`。
///
/// 凭据缺失时仅启动公开连接，不视为错误（前端可只用公开行情）。
/// 旧连接若存在先 `stop_async()` 再重建。
#[tauri::command]
pub async fn exchange_ws_start(
    state: State<'_, ExchangeState>,
    secrets: State<'_, StdMutex<SecretStore>>,
    app: AppHandle,
) -> Result<(), ExchangeError> {
    let (public_url, private) = {
        let store = secrets.lock().expect("secret store mutex poisoned");
        resolve_ws_endpoints(&store)
    };

    // --- 公开连接 ---
    {
        let mut guard = state.ws_public.lock().await;
        if let Some(mut old) = guard.take() {
            old.stop_async().await;
        }
        let mut ws = WsConnection::new(&public_url, None, None);
        let (tx, rx) = mpsc::channel::<WsMessage>(128);
        ws.start(tx).await?;
        let tickers_stream = "global.tickers".to_string();
        // 同时订阅 prlusdt 与 mdlusdt 两个市场的 depth/trades；
        // 前端组件按 stream 前缀（market）过滤各自所需数据。
        let prl_depth_stream = "prlusdt.depth".to_string();
        let prl_trades_stream = "prlusdt.trades".to_string();
        let mdl_depth_stream = "mdlusdt.depth".to_string();
        let mdl_trades_stream = "mdlusdt.trades".to_string();
        ws.subscribe(&[
            tickers_stream.as_str(),
            prl_depth_stream.as_str(),
            prl_trades_stream.as_str(),
            mdl_depth_stream.as_str(),
            mdl_trades_stream.as_str(),
        ]);
        spawn_ws_forwarder(app.clone(), "public", rx);
        *guard = Some(ws);
    }

    // --- 私有连接（仅在凭据齐全时启动）---
    if let Some((private_url, api_key, api_secret)) = private {
        let mut guard = state.ws_private.lock().await;
        if let Some(mut old) = guard.take() {
            old.stop_async().await;
        }
        let mut ws = WsConnection::new(&private_url, Some(&api_key), Some(&api_secret));
        let (tx, rx) = mpsc::channel::<WsMessage>(128);
        ws.start(tx).await?;
        ws.subscribe(&["order", "trade", "balance"]);
        spawn_ws_forwarder(app, "private", rx);
        *guard = Some(ws);
    } else {
        // 凭据缺失：确保旧的私有连接被清理。
        let mut guard = state.ws_private.lock().await;
        if let Some(mut old) = guard.take() {
            old.stop_async().await;
        }
    }

    Ok(())
}

/// 停止 SafeTrade WebSocket：异步等待两条连接退出后释放。
#[tauri::command]
pub async fn exchange_ws_stop(state: State<'_, ExchangeState>) -> Result<(), ExchangeError> {
    {
        let mut guard = state.ws_public.lock().await;
        if let Some(mut ws) = guard.take() {
            ws.stop_async().await;
        }
    }
    {
        let mut guard = state.ws_private.lock().await;
        if let Some(mut ws) = guard.take() {
            ws.stop_async().await;
        }
    }
    Ok(())
}

/// 旧 API 别名：转调 `exchange_ws_start`（保持前端兼容）。
#[tauri::command]
pub async fn exchange_connect(
    state: State<'_, ExchangeState>,
    secrets: State<'_, StdMutex<SecretStore>>,
    app: AppHandle,
) -> Result<(), ExchangeError> {
    exchange_ws_start(state, secrets, app).await
}

/// 旧 API 别名：转调 `exchange_ws_stop`。
#[tauri::command]
pub async fn exchange_disconnect(state: State<'_, ExchangeState>) -> Result<(), ExchangeError> {
    exchange_ws_stop(state).await
}

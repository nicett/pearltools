//! 交易所模块共享状态（由 Tauri manage 管理）。

use crate::client::SafeTradeClient;
use crate::ws::WsConnection;
use std::sync::Arc;
use tokio::sync::Mutex;

/// 交易所模块共享状态。
///
/// - `client`: SafeTrade REST 客户端，封装在 `tokio::sync::Mutex` 中供 Tauri
///   commands 共享。使用异步 Mutex 是因为 `SafeTradeClient` 的方法均为 `async`，
///   guard 需要跨 `.await` 持有（`std::sync::MutexGuard` 不是 `Send`，会导致 Tauri
///   command 返回的 future 不满足 `Send`）。
/// - `default_market`: 默认市场 ID（来自 `AppConfig.exchange.safetrade.default_market`）。
/// - `ws_public` / `ws_private`: SafeTrade 公开 / 私有 WebSocket 连接句柄。
///   `exchange_ws_start` 创建并持有，`exchange_ws_stop` 异步关闭。`None` 表示未启动。
pub struct ExchangeState {
    pub client: Mutex<SafeTradeClient>,
    pub default_market: String,
    pub ws_public: Arc<Mutex<Option<WsConnection>>>,
    pub ws_private: Arc<Mutex<Option<WsConnection>>>,
}

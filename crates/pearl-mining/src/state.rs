//! 矿池模块共享状态（由 Tauri manage 管理）。

use crate::client::PearlFortuneClient;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

/// 矿池模块共享状态。
///
/// - `client`: PearlFortune REST 客户端，封装在 `tokio::sync::Mutex` 中供 Tauri
///   commands 共享。使用异步 Mutex 是因为 `PearlFortuneClient` 的方法均为 `async`，
///   guard 需要跨 `.await` 持有。
/// - `base_url` / `poll_interval_sec`: 来自 `AppConfig.mining.pools` 中首个
///   `enabled=true` 的池。
/// - `polling_task`: 后台轮询任务句柄，启动/停止时管理。
pub struct MiningState {
    pub client: Mutex<PearlFortuneClient>,
    pub base_url: String,
    pub poll_interval_sec: u64,
    pub polling_task: Arc<Mutex<Option<JoinHandle<()>>>>,
}

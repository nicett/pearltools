//! 矿池 Tauri commands（封装 PearlFortuneClient）。
//!
//! 每个 command 从 `MiningState` 取出 `PearlFortuneClient`，调用对应 REST 方法，
//! 返回强类型结果。`pool_start_polling` / `pool_stop_polling` 启动后台轮询任务，
//! 定时拉 connections / overview 并 emit 事件到前端。

use pearl_mining::client::PearlFortuneClient;
use pearl_mining::error::MiningError;
use pearl_mining::state::MiningState;
use pearl_mining::types::{
    LedgerEntry, MarketPrice, MinerConnections, MinerOverview, PoolBlockPage, PoolSummary,
    ShareRow,
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

/// 锁定客户端：取 tokio 异步锁，返回 guard（tokio 的 `lock()` 不返回 `Result`，
/// 因此无 poison 错误）。guard 跨 `.await` 持有是 `Send` 安全的。
async fn lock_client<'a>(
    state: &'a State<'_, MiningState>,
) -> tokio::sync::MutexGuard<'a, PearlFortuneClient> {
    state.client.lock().await
}

/// 拉取矿工连接信息（含 worker 列表与摘要）。
#[tauri::command]
pub async fn pool_connections(
    state: State<'_, MiningState>,
    address: String,
) -> Result<MinerConnections, MiningError> {
    let client = lock_client(&state).await;
    client.get_connections(&address).await
}

/// 拉取矿工 shares 列表（可按 `status` 过滤，分页 `page` / `page_size`）。
#[tauri::command]
pub async fn pool_shares(
    state: State<'_, MiningState>,
    address: String,
    status: Option<String>,
    page: Option<u32>,
    page_size: Option<u32>,
) -> Result<Vec<ShareRow>, MiningError> {
    let p = page.unwrap_or(1);
    let ps = page_size.unwrap_or(50);
    let client = lock_client(&state).await;
    client.get_shares(&address, status.as_deref(), p, ps).await
}

/// 拉取矿工账本（分页 `page` / `page_size`）。
#[tauri::command]
pub async fn pool_ledger(
    state: State<'_, MiningState>,
    address: String,
    page: Option<u32>,
    page_size: Option<u32>,
) -> Result<Vec<LedgerEntry>, MiningError> {
    let p = page.unwrap_or(1);
    let ps = page_size.unwrap_or(50);
    let client = lock_client(&state).await;
    client.get_ledger(&address, p, ps).await
}

// --- 聚合端点（U3） ---

/// 拉取矿工聚合视图（余额/待入账/累计入账/小时算力）。
///
/// `chain` 为空或 None 时查 PRL 链（用 time_window）；
/// `chain = Some("modelos")` 时查 MDL 链（用 chain/hours/tz_offset_min=480）。
#[tauri::command]
pub async fn pool_miner_overview(
    state: State<'_, MiningState>,
    address: String,
    time_window: String,
    chain: Option<String>,
) -> Result<MinerOverview, MiningError> {
    let client = lock_client(&state).await;
    client
        .get_miner_overview(&address, &time_window, chain.as_deref())
        .await
}

/// 拉取网络/池子汇总（高度、出块奖励、难度、网络算力等）。
#[tauri::command]
pub async fn pool_summary(
    state: State<'_, MiningState>,
    time_window: String,
) -> Result<PoolSummary, MiningError> {
    let client = lock_client(&state).await;
    client.get_summary(&time_window).await
}

/// 拉取 PRL/USD 行情。
#[tauri::command]
pub async fn pool_market_price(
    state: State<'_, MiningState>,
) -> Result<MarketPrice, MiningError> {
    let client = lock_client(&state).await;
    client.get_market_price().await
}

/// 拉取矿池出块记录（分页 `page` / `page_size`）。
#[tauri::command]
pub async fn pool_blocks(
    state: State<'_, MiningState>,
    page: Option<u32>,
    page_size: Option<u32>,
) -> Result<PoolBlockPage, MiningError> {
    let p = page.unwrap_or(1);
    let ps = page_size.unwrap_or(100);
    let client = lock_client(&state).await;
    client.get_blocks(p, ps).await
}

// --- 后台轮询 ---

/// 启动矿池后台轮询。
///
/// 每 `interval_sec`（默认 15s）轮询一次 connections 和 miner_overview，
/// 通过 Tauri events emit 给前端：
/// - `mining:connections` → MinerConnections 数据
/// - `mining:overview` → MinerOverview 数据（time_window=24h）
/// - `mining:error` → 连续失败时
///
/// 重复调用会先停止旧任务再启动新任务（支持切换地址）。
#[tauri::command]
pub async fn pool_start_polling(
    state: State<'_, MiningState>,
    app: AppHandle,
    address: String,
    interval_sec: Option<u64>,
) -> Result<(), MiningError> {
    let interval = interval_sec.unwrap_or(state.poll_interval_sec).max(5);

    // 停止旧任务（如果有）
    {
        let mut g = state.polling_task.lock().await;
        if let Some(handle) = g.take() {
            handle.abort();
        }
    }

    // 克隆 client 字段到独立 client 实例（避免锁 state.client 阻塞前台调用）
    let base_url = state.base_url.clone();
    let app_clone = app.clone();

    let handle = tokio::spawn(async move {
        let client = PearlFortuneClient::new(&base_url);
        let mut ticker = tokio::time::interval(Duration::from_secs(interval));
        // 首次立即触发（默认 MissedTickBehavior 是 Burst，但 first tick 是立即的）
        loop {
            ticker.tick().await;

            // connections
            match client.get_connections(&address).await {
                Ok(c) => {
                    let _ = app_clone.emit("mining:connections", &c);
                }
                Err(e) => {
                    let _ = app_clone.emit(
                        "mining:error",
                        serde_json::json!({"source": "connections", "message": e.to_string()}),
                    );
                }
            }

            // overview（24h 时间窗，前端如需其他时间窗可手动 invalidate）
            match client.get_miner_overview(&address, "24h", None).await {
                Ok(o) => {
                    let _ = app_clone.emit("mining:overview", &o);
                }
                Err(e) => {
                    let _ = app_clone.emit(
                        "mining:error",
                        serde_json::json!({"source": "overview", "message": e.to_string()}),
                    );
                }
            }

            // overview（MDL 链，modelos）— 复用同一地址，emit 到 mining:overview:mdl
            match client
                .get_miner_overview(&address, "24h", Some("modelos"))
                .await
            {
                Ok(o) => {
                    let _ = app_clone.emit("mining:overview:mdl", &o);
                }
                Err(e) => {
                    let _ = app_clone.emit(
                        "mining:error",
                        serde_json::json!({"source": "overview_mdl", "message": e.to_string()}),
                    );
                }
            }

            // blocks（最近 100 个块，用于区块命中率）
            match client.get_blocks(1, 100).await {
                Ok(b) => {
                    let _ = app_clone.emit("mining:blocks", &b);
                }
                Err(e) => {
                    let _ = app_clone.emit(
                        "mining:error",
                        serde_json::json!({"source": "blocks", "message": e.to_string()}),
                    );
                }
            }
        }
    });

    {
        let mut g = state.polling_task.lock().await;
        *g = Some(handle);
    }

    Ok(())
}

/// 停止后台轮询。
#[tauri::command]
pub async fn pool_stop_polling(state: State<'_, MiningState>) -> Result<(), MiningError> {
    let mut g = state.polling_task.lock().await;
    if let Some(handle) = g.take() {
        handle.abort();
    }
    Ok(())
}
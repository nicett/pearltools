use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GpuInfo {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub memory_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClientInfo {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub gpus: Vec<GpuInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Worker {
    #[serde(default)]
    pub worker: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub connected_at: String,
    #[serde(default)]
    pub last_stats_at: String,
    #[serde(default)]
    pub stale: bool,
    #[serde(default)]
    pub reported_hashrate: f64,
    #[serde(default)]
    pub reported_gpus: u32,
    #[serde(default)]
    pub remote: String,
    #[serde(default)]
    pub remote_hash: String,
    #[serde(default)]
    pub client_info: ClientInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Summary {
    #[serde(default)]
    pub worker_count: u32,
    #[serde(default)]
    pub session_count: u32,
    #[serde(default)]
    pub authorized_session_count: u32,
    #[serde(default)]
    pub reported_hashrate: f64,
    #[serde(default)]
    pub reported_gpus: u32,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub stale_after_s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MinerConnections {
    #[serde(default)]
    pub configured: bool,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub summary: Summary,
    #[serde(default)]
    pub workers: Vec<Worker>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShareStatus {
    Credited,
    Pending,
    Error,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShareRow {
    #[serde(default)]
    pub block_hash: String,
    #[serde(default)]
    pub block_height: i64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub effort: f64,
    #[serde(default)]
    pub shares: i64,
    #[serde(default)]
    pub total_shares: i64,
    #[serde(default)]
    pub ratio: f64,
    #[serde(default)]
    pub submit_status: String,
    #[serde(default)]
    pub window_total_shares: i64,
    #[serde(default)]
    pub window_id: Option<String>,
    #[serde(default)]
    pub window_status: Option<String>,
    #[serde(default)]
    pub window_reward_atomic: Option<i64>,
    #[serde(default)]
    pub account_windows_share: Option<i64>,
    #[serde(default)]
    pub credit_amount: Option<i64>,
    #[serde(default)]
    pub credit_created: Option<String>,
    #[serde(default)]
    pub credit_type: Option<String>,
    #[serde(default)]
    pub pending_estimate_atomic: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LedgerEntryType {
    Credit,
    Payout,
    ManualMigration,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LedgerEntry {
    #[serde(default)]
    pub entry_id: String,
    #[serde(default)]
    pub entry_type: String,
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub amount_atomic: String,
    #[serde(default)]
    pub amount_coin: String,
    #[serde(default)]
    pub affects_balance: bool,
    #[serde(default)]
    pub balance_effect_atomic: String,
    #[serde(default)]
    pub balance_effect_coin: String,
    #[serde(default)]
    pub event_time: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub source_id: i64,
    #[serde(default)]
    pub window_id: Option<String>,
    #[serde(default)]
    pub credit_type: Option<String>,
    #[serde(default)]
    pub shares: Option<i64>,
    #[serde(default)]
    pub window_status: Option<String>,
    #[serde(default)]
    pub window_reward_atomic: Option<String>,
    #[serde(default)]
    pub window_total_shares: Option<i64>,
    #[serde(default)]
    pub end_block_height: Option<i64>,
    #[serde(default)]
    pub end_block_hash: Option<String>,
    #[serde(default)]
    pub to_address: Option<String>,
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub tx_hash: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub from_address: Option<String>,
}

// --- Aggregated endpoints (U3) ---

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BalanceInfo {
    #[serde(default)]
    pub balance_atomic: i64,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PendingByWindow {
    #[serde(default)]
    pub h1: i64,
    #[serde(default)]
    pub h8: i64,
    #[serde(default)]
    pub h24: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HourlyAmount {
    #[serde(default)]
    pub hour: i64,
    #[serde(default)]
    pub amount_atomic: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PendingShares {
    #[serde(default)]
    pub pending_estimate_amount_atomic: i64,
    #[serde(default)]
    pub pending_estimate_by_window_atomic: PendingByWindow,
    #[serde(default)]
    pub pending_estimate_hourly_atomic: Vec<HourlyAmount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Credits {
    #[serde(default)]
    pub sum_amount_atomic: i64,
    #[serde(default)]
    pub sum_shares: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HourlyShareRow {
    #[serde(default)]
    pub hour: i64,
    #[serde(default)]
    pub share_sum: i64,
    #[serde(default)]
    pub total_share_sum: i64,
    #[serde(default)]
    pub pool_hashrate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RollingHashrate {
    #[serde(default)]
    pub hours: i64,
    #[serde(default)]
    pub hashrate: f64,
    #[serde(default)]
    pub hashrate_str: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HourlyShares {
    #[serde(default)]
    pub hours: i64,
    #[serde(default)]
    pub start_time: i64,
    #[serde(default)]
    pub series: Vec<HourlyShareRow>,
    #[serde(default)]
    pub rolling_hashrates: Vec<RollingHashrate>,
    #[serde(default)]
    pub credited_amount_by_window_atomic: PendingByWindow,
    #[serde(default)]
    pub credited_amount_hourly_atomic: Vec<HourlyAmount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MinerOverview {
    #[serde(default)]
    pub miner_address: String,
    #[serde(default)]
    pub generated_at: i64,
    #[serde(default)]
    pub balance: BalanceInfo,
    #[serde(default)]
    pub pending_shares: PendingShares,
    #[serde(default)]
    pub credits: Credits,
    #[serde(default)]
    pub hourly_shares: HourlyShares,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkStats {
    #[serde(default)]
    pub latest_height: i64,
    #[serde(default)]
    pub latest_block_reward: f64,
    #[serde(default)]
    pub latest_difficulty: f64,
    #[serde(default)]
    pub network_hashrate: String,
    #[serde(default)]
    pub sync_progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PoolSummary {
    #[serde(default)]
    pub chain: String,
    #[serde(default)]
    pub generated_at: i64,
    #[serde(default)]
    pub stats: NetworkStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MarketPrice {
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub price_usd: f64,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Paged<T> {
    #[serde(default)]
    pub rows: Vec<T>,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub page_size: u32,
    #[serde(default)]
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PoolBlock {
    #[serde(default)]
    pub chain_name: String,
    #[serde(default)]
    pub block_height: i64,
    #[serde(default)]
    pub block_hash: String,
    #[serde(default)]
    pub block_reward: f64,
    #[serde(default)]
    pub effort: f64,
    #[serde(default)]
    pub worker_name: String,
    #[serde(default)]
    pub miner_address: String,
    #[serde(default)]
    pub submit_status: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PoolBlockPage {
    #[serde(default)]
    pub blocks: Vec<PoolBlock>,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub page_size: u32,
    #[serde(default)]
    pub total_pages: u32,
}

import { invoke } from "@tauri-apps/api/core";

// --- Types (mirror crates/pearl-mining/src/types.rs) ---

export interface GpuInfo {
  model: string;
  count: number;
  memory_mb: number;
}

export interface ClientInfo {
  version: string;
  os: string;
  gpus: GpuInfo[];
}

export interface Worker {
  worker: string;
  session_id: string;
  connected_at: string;
  last_stats_at: string;
  stale: boolean;
  reported_hashrate: number;
  reported_gpus: number;
  remote: string;
  remote_hash: string;
  client_info: ClientInfo;
}

export interface Summary {
  worker_count: number;
  session_count: number;
  authorized_session_count: number;
  reported_hashrate: number;
  reported_gpus: number;
  generated_at: string;
  stale_after_s: number;
}

export interface MinerConnections {
  configured: boolean;
  online: boolean;
  address: string;
  summary: Summary;
  workers: Worker[];
}

export interface ShareRow {
  block_hash: string;
  block_height: number;
  created_at: string;
  effort: number;
  shares: number;
  total_shares: number;
  ratio: number;
  submit_status: string;
  window_total_shares: number;
  window_id?: string;
  window_status?: string;
  window_reward_atomic?: number;
  account_windows_share?: number;
  credit_amount?: number;
  credit_created?: string;
  credit_type?: string;
  pending_estimate_atomic?: number;
}

export interface LedgerEntry {
  entry_id: string;
  entry_type: string;
  direction: string;
  amount_atomic: string;
  amount_coin: string;
  affects_balance: boolean;
  balance_effect_atomic: string;
  balance_effect_coin: string;
  event_time: string;
  created_at: string;
  updated_at: string;
  source_id: number;
  window_id?: string;
  credit_type?: string;
  shares?: number;
  window_status?: string;
  window_reward_atomic?: string;
  window_total_shares?: number;
  end_block_height?: number;
  end_block_hash?: string;
  to_address?: string;
  batch_id?: string;
  tx_hash?: string;
  status?: string;
  from_address?: string;
}

// --- Wrappers ---
// Tauri 2 default argument_case is camelCase.

export const poolConnections = (address: string): Promise<MinerConnections> =>
  invoke("pool_connections", { address });

export const poolShares = (params: {
  address: string;
  status?: string;
  page?: number;
  pageSize?: number;
}): Promise<ShareRow[]> => invoke("pool_shares", params);

export const poolLedger = (params: {
  address: string;
  page?: number;
  pageSize?: number;
}): Promise<LedgerEntry[]> => invoke("pool_ledger", params);

export const poolStartPolling = (params: {
  address: string;
  intervalSec?: number;
}): Promise<void> => invoke("pool_start_polling", params);

// --- Aggregated endpoints (U3) ---

export interface BalanceInfo {
  balance_atomic: number;
  updated_at: string;
}

export interface PendingByWindow {
  h1: number;
  h8: number;
  h24: number;
}

export interface HourlyAmount {
  hour: number;
  amount_atomic: number;
}

export interface PendingShares {
  pending_estimate_amount_atomic: number;
  pending_estimate_by_window_atomic: PendingByWindow;
  pending_estimate_hourly_atomic: HourlyAmount[];
}

export interface Credits {
  sum_amount_atomic: number;
  sum_shares: number;
}

export interface HourlyShareRow {
  hour: number;
  share_sum: number;
  total_share_sum: number;
  pool_hashrate: number;
}

export interface RollingHashrate {
  hours: number;
  hashrate: number;
  hashrate_str: string;
}

export interface HourlyShares {
  hours: number;
  start_time: number;
  series: HourlyShareRow[];
  rolling_hashrates: RollingHashrate[];
  credited_amount_by_window_atomic: PendingByWindow;
  credited_amount_hourly_atomic: HourlyAmount[];
}

export interface MinerOverview {
  miner_address: string;
  generated_at: number;
  balance: BalanceInfo;
  pending_shares: PendingShares;
  credits: Credits;
  hourly_shares: HourlyShares;
}

export interface NetworkStats {
  latest_height: number;
  latest_block_reward: number;
  latest_difficulty: number;
  network_hashrate: string;
  sync_progress: number;
}

export interface PoolSummary {
  chain: string;
  generated_at: number;
  stats: NetworkStats;
}

export interface MarketPrice {
  symbol: string;
  price_usd: number;
  source: string;
  updated_at: string;
}

export type TimeWindow = "24h" | "72h" | "360h";

export const poolMinerOverview = (params: {
  address: string;
  timeWindow: TimeWindow;
  chain?: string;
}): Promise<MinerOverview> => invoke("pool_miner_overview", params);

export const poolSummary = (params: {
  timeWindow: TimeWindow;
}): Promise<PoolSummary> => invoke("pool_summary", params);

export const poolMarketPrice = (): Promise<MarketPrice> =>
  invoke("pool_market_price");

export interface PoolBlock {
  chain_name: string;
  block_height: number;
  block_hash: string;
  block_reward: number;
  effort: number;
  worker_name: string;
  miner_address: string;
  submit_status: string;
  created_at: string;
  updated_at: string;
}

export interface PoolBlockPage {
  blocks: PoolBlock[];
  total: number;
  page: number;
  page_size: number;
  total_pages: number;
}

export const poolBlocks = (params: {
  page?: number;
  pageSize?: number;
}): Promise<PoolBlockPage> => invoke("pool_blocks", params);

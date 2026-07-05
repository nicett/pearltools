use crate::types::*;
use serde_json::Value;

pub fn map_connections(value: &Value) -> MinerConnections {
    let data = value.get("data").unwrap_or(value);
    serde_json::from_value(data.clone()).unwrap_or_default()
}

pub fn map_shares(value: &Value) -> Vec<ShareRow> {
    value["data"]["rows"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|row| serde_json::from_value(row.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

pub fn map_ledger(value: &Value) -> Vec<LedgerEntry> {
    value["data"]["entries"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|row| serde_json::from_value(row.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

pub fn map_miner_overview(value: &Value) -> MinerOverview {
    let data = value.get("data").unwrap_or(value);
    serde_json::from_value(data.clone()).unwrap_or_default()
}

pub fn map_pool_summary(value: &Value) -> PoolSummary {
    let data = value.get("data").unwrap_or(value);
    serde_json::from_value(data.clone()).unwrap_or_default()
}

pub fn map_market_price(value: &Value) -> MarketPrice {
    let data = value.get("data").unwrap_or(value);
    serde_json::from_value(data.clone()).unwrap_or_default()
}

pub fn map_blocks(value: &Value) -> PoolBlockPage {
    let data = value.get("data").unwrap_or(value);
    serde_json::from_value(data.clone()).unwrap_or_default()
}

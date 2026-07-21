use log::warn;

use crate::types::*;
use rust_decimal::Decimal;
use serde_json::Value;

fn value_to_decimal(v: &Value) -> Option<Decimal> {
    if let Some(s) = v.as_str() {
        Decimal::try_from(s).ok()
    } else if let Some(f) = v.as_f64() {
        Decimal::try_from(f).ok()
    } else if let Some(i) = v.as_i64() {
        Some(Decimal::from(i))
    } else {
        v.as_u64().map(Decimal::from)
    }
}

fn map_level(level: &Value) -> Option<OrderBookLevel> {
    let price = value_to_decimal(level.get(0)?)?;
    let amount = value_to_decimal(level.get(1)?)?;
    Some(OrderBookLevel { price, amount })
}

fn map_levels(arr: &[Value]) -> Vec<OrderBookLevel> {
    arr.iter().filter_map(map_level).collect()
}

pub fn map_market(raw: &Value) -> Market {
    serde_json::from_value(raw.clone()).unwrap_or_default()
}

pub fn map_ticker(raw: &Value) -> Ticker {
    let data = if let Some(t) = raw.get("ticker") {
        t
    } else {
        raw
    };
    serde_json::from_value(data.clone()).unwrap_or_default()
}

pub fn map_depth(raw: &Value) -> OrderBookDepth {
    let asks = raw
        .get("asks")
        .and_then(|v| v.as_array())
        .map(|arr| map_levels(arr))
        .unwrap_or_default();
    let bids = raw
        .get("bids")
        .and_then(|v| v.as_array())
        .map(|arr| map_levels(arr))
        .unwrap_or_default();
    let sequence = raw.get("sequence").and_then(|v| v.as_i64());
    OrderBookDepth {
        asks,
        bids,
        sequence,
    }
}

pub fn map_balance(raw: &Value) -> Balance {
    serde_json::from_value(raw.clone()).unwrap_or_default()
}

pub fn map_order(raw: &Value) -> Order {
    let target = raw.get("order").unwrap_or(raw);
    serde_json::from_value(target.clone()).unwrap_or_else(|e| {
        warn!("[Exchange] 订单反序列化失败: {e}, raw={raw}");
        Order::default()
    })
}

pub fn map_deposit(raw: &Value) -> Deposit {
    serde_json::from_value(raw.clone()).unwrap_or_default()
}

pub fn map_withdraw(raw: &Value) -> Withdraw {
    serde_json::from_value(raw.clone()).unwrap_or_default()
}

pub fn map_beneficiary(raw: &Value) -> Beneficiary {
    serde_json::from_value(raw.clone()).unwrap_or_default()
}

use log::warn;

use crate::types::*;
use rust_decimal::Decimal;
use serde_json::Value;

fn value_to_decimal(v: &Value) -> Option<Decimal> {
    if let Some(s) = v.as_str() {
        Decimal::try_from(s).ok()
    } else if v.is_number() {
        Decimal::try_from(v.to_string().as_str()).ok()
    } else {
        None
    }
}

fn value_to_bool(v: &Value) -> Option<bool> {
    v.as_bool()
        .or_else(|| v.as_str().and_then(|text| text.parse::<bool>().ok()))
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
    let target = raw.get("market").unwrap_or(raw);
    serde_json::from_value(target.clone()).unwrap_or_default()
}

pub fn map_currency(raw: &Value) -> Currency {
    let target = raw.get("currency").unwrap_or(raw);
    let text = |key: &str| {
        target
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let precision = target
        .get("precision")
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(u32::MAX);
    let withdrawal_enabled = target.get("withdrawal_enabled").and_then(value_to_bool);
    Currency {
        id: text("id"),
        precision,
        blockchain_key: None,
        withdraw_fee: target.get("withdraw_fee").and_then(value_to_decimal),
        withdraw_fee_ratio: target.get("withdraw_fee_ratio").and_then(value_to_decimal),
        min_withdraw_amount: target.get("min_withdraw_amount").and_then(value_to_decimal),
        withdrawal_enabled,
    }
}

/// Map withdrawal constraints for one exact SafeTrade network.
///
/// Current SafeTrade currency responses keep fees, minimums, and withdrawal
/// availability under `networks[]`. They are network-specific and must never
/// be borrowed from the default network when a beneficiary selects another
/// `blockchain_key`.
pub fn map_currency_for_network(raw: &Value, blockchain_key: &str) -> Option<Currency> {
    if blockchain_key.is_empty() {
        return None;
    }
    let target = raw.get("currency").unwrap_or(raw);
    let mut matches = target
        .get("networks")?
        .as_array()?
        .iter()
        .filter(|network| {
            network.get("blockchain_key").and_then(Value::as_str) == Some(blockchain_key)
        });
    let network = matches.next()?;
    if matches.next().is_some() {
        return None;
    }

    let mut currency = map_currency(target);
    currency.blockchain_key = network
        .get("blockchain_key")
        .and_then(Value::as_str)
        .map(str::to_string);
    currency.withdraw_fee = network.get("withdraw_fee").and_then(value_to_decimal);
    currency.withdraw_fee_ratio = network.get("withdraw_fee_ratio").and_then(value_to_decimal);
    currency.min_withdraw_amount = network
        .get("min_withdraw_amount")
        .and_then(value_to_decimal);
    currency.withdrawal_enabled = network
        .get("withdraw_enabled")
        .or_else(|| network.get("withdrawal_enabled"))
        .and_then(value_to_bool);
    Some(currency)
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

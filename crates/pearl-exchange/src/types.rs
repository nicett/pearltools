use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Market {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub base_unit: String,
    pub quote_unit: String,
    #[serde(default)]
    pub amount_precision: u32,
    #[serde(default)]
    pub price_precision: u32,
    #[serde(default)]
    pub total_precision: Option<u32>,
    #[serde(default)]
    pub min_amount: Decimal,
    #[serde(default)]
    pub min_price: Decimal,
    #[serde(default)]
    pub max_price: Decimal,
    #[serde(default)]
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Ticker {
    #[serde(default)]
    pub last: Decimal,
    #[serde(default)]
    pub open: Decimal,
    #[serde(default)]
    pub high: Decimal,
    #[serde(default)]
    pub low: Decimal,
    #[serde(default)]
    pub volume: Decimal,
    #[serde(default)]
    pub amount: Decimal,
    #[serde(default)]
    pub price_change_percent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookLevel {
    pub price: Decimal,
    pub amount: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderBookDepth {
    #[serde(default)]
    pub asks: Vec<OrderBookLevel>,
    #[serde(default)]
    pub bids: Vec<OrderBookLevel>,
    #[serde(default)]
    pub sequence: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Balance {
    pub currency: String,
    #[serde(default)]
    pub balance: Decimal,
    #[serde(default)]
    pub locked: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Order {
    pub id: i64,
    pub market: String,
    pub side: String,
    #[serde(default)]
    pub r#type: Option<String>,
    pub state: String,
    #[serde(default)]
    pub price: Option<Decimal>,
    /// Exchange-reported average fill price for completed market orders.
    #[serde(default)]
    pub avg_price: Option<Decimal>,
    #[serde(default)]
    pub origin_amount: Decimal,
    #[serde(default)]
    pub filled_amount: Decimal,
    #[serde(default)]
    pub trades_count: u32,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Beneficiary {
    pub id: i64,
    pub currency_id: String,
    #[serde(default)]
    pub blockchain_key: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Currency {
    pub id: String,
    #[serde(default)]
    pub precision: u32,
    #[serde(default)]
    pub blockchain_key: Option<String>,
    #[serde(default)]
    pub withdraw_fee: Option<Decimal>,
    #[serde(default)]
    pub withdraw_fee_ratio: Option<Decimal>,
    #[serde(default)]
    pub min_withdraw_amount: Option<Decimal>,
    #[serde(default)]
    pub withdrawal_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Deposit {
    pub id: i64,
    pub currency: String,
    #[serde(default)]
    pub blockchain_key: Option<String>,
    #[serde(default)]
    pub amount: Decimal,
    #[serde(default)]
    pub from_address: Option<String>,
    #[serde(default)]
    pub txid: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Withdraw {
    pub id: i64,
    pub currency_id: String,
    #[serde(default)]
    pub blockchain_key: Option<String>,
    #[serde(default)]
    pub amount: Decimal,
    #[serde(default)]
    pub fee: Option<Decimal>,
    #[serde(default)]
    pub txid: Option<String>,
    pub status: String,
    #[serde(default)]
    pub beneficiary_id: Option<i64>,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateOrderParams {
    pub market: String,
    pub side: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_price: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWithdrawParams {
    pub currency: String,
    pub blockchain_key: String,
    pub amount: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beneficiary_id: Option<i64>,
}

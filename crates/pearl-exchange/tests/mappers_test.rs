use pearl_exchange::mappers;
use serde_json::json;

#[test]
fn map_ticker_from_raw() {
    let raw = json!({
        "last": "0.123",
        "open": "0.120",
        "high": "0.125",
        "low": "0.118",
        "volume": "1000.5",
        "amount": "123.456",
        "price_change_percent": "+2.5%"
    });
    let ticker = mappers::map_ticker(&raw);
    assert_eq!(ticker.last.to_string(), "0.123");
    assert_eq!(ticker.volume.to_string(), "1000.5");
}

#[test]
fn map_ticker_wrapped_in_ticker_key() {
    let raw = json!({"ticker": {"last": "1.0"}, "at": 12345});
    let ticker = mappers::map_ticker(&raw);
    assert_eq!(ticker.last.to_string(), "1.0");
}

#[test]
fn map_depth_from_raw() {
    let raw = json!({
        "asks": [["0.125", "10.5"], ["0.126", "20.0"]],
        "bids": [["0.124", "5.0"]],
        "sequence": 42
    });
    let depth = mappers::map_depth(&raw);
    assert_eq!(depth.asks.len(), 2);
    assert_eq!(depth.asks[0].price.to_string(), "0.125");
    assert_eq!(depth.asks[0].amount.to_string(), "10.5");
    assert_eq!(depth.bids.len(), 1);
    assert_eq!(depth.sequence, Some(42));
}

#[test]
fn map_depth_numeric_levels() {
    let raw = json!({
        "asks": [[0.125, 10.5], [0.126, 20.0]],
        "bids": [[0.124, 5.0]]
    });
    let depth = mappers::map_depth(&raw);
    assert_eq!(depth.asks.len(), 2);
    assert_eq!(depth.asks[0].price.to_string(), "0.125");
    assert_eq!(depth.asks[0].amount.to_string(), "10.5");
    assert_eq!(depth.bids.len(), 1);
    assert_eq!(depth.sequence, None);
}

#[test]
fn map_market_includes_all_order_precisions() {
    let raw = json!({
        "id": "prlusdt",
        "base_unit": "prl",
        "quote_unit": "usdt",
        "amount_precision": 4,
        "price_precision": 6,
        "total_precision": 8,
        "min_amount": "0.1",
        "min_price": "0.000001",
        "max_price": "1000"
    });
    let market = mappers::map_market(&raw);
    assert_eq!(market.amount_precision, 4);
    assert_eq!(market.price_precision, 6);
    assert_eq!(market.total_precision, Some(8));
}

#[test]
fn map_balance_from_raw() {
    let raw = json!({"currency": "prl", "balance": "100.5", "locked": "10.0"});
    let bal = mappers::map_balance(&raw);
    assert_eq!(bal.currency, "prl");
    assert_eq!(bal.balance.to_string(), "100.5");
}

#[test]
fn map_deposit_from_raw() {
    let raw = json!({
        "id": 42,
        "currency": "prl",
        "blockchain_key": "pearl",
        "amount": "12.5",
        "from_address": "from-address",
        "txid": "deposit-txid",
        "status": "processing",
        "created_at": "2026-07-17T01:00:00Z",
        "completed_at": null
    });
    let deposit = mappers::map_deposit(&raw);
    assert_eq!(deposit.id, 42);
    assert_eq!(deposit.currency, "prl");
    assert_eq!(deposit.amount.to_string(), "12.5");
    assert_eq!(deposit.status, "processing");
    assert_eq!(deposit.txid.as_deref(), Some("deposit-txid"));
    assert!(deposit.completed_at.is_none());
}

#[test]
fn map_order_from_raw() {
    let raw = json!({
        "id": 12345,
        "market": "prlusdt",
        "side": "sell",
        "state": "wait",
        "origin_amount": "100",
        "filled_amount": "50"
    });
    let order = mappers::map_order(&raw);
    assert_eq!(order.id, 12345);
    assert_eq!(order.side, "sell");
    assert_eq!(order.state, "wait");
}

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
fn map_market_accepts_wrapped_payload() {
    let raw = json!({
        "market": {
            "id": "mdlusdt",
            "base_unit": "mdl",
            "quote_unit": "usdt",
            "amount_precision": 3,
            "price_precision": 6,
            "min_amount": "1"
        }
    });
    let market = mappers::map_market(&raw);
    assert_eq!(market.id, "mdlusdt");
    assert_eq!(market.amount_precision, 3);
}

#[test]
fn map_currency_accepts_string_precision_and_withdraw_constraints() {
    let raw = json!({
        "id": "prl",
        "precision": "8",
        "withdraw_fee": "0.25",
        "min_withdraw_amount": "1.5",
        "withdrawal_enabled": "true"
    });
    let currency = mappers::map_currency(&raw);
    assert_eq!(currency.id, "prl");
    assert_eq!(currency.precision, 8);
    assert_eq!(currency.withdraw_fee.unwrap().to_string(), "0.25");
    assert_eq!(currency.min_withdraw_amount.unwrap().to_string(), "1.5");
    assert_eq!(currency.withdrawal_enabled, Some(true));
}

#[test]
fn map_currency_for_network_uses_the_requested_network_constraints() {
    let raw = json!({
        "id": "usdt",
        "precision": 6,
        "networks": [
            {
                "blockchain_key": "bsc-tokens",
                "withdraw_enabled": true,
                "withdraw_fee": "1",
                "withdraw_fee_ratio": "0",
                "min_withdraw_amount": "2"
            },
            {
                "blockchain_key": "spl-key",
                "withdraw_enabled": true,
                "withdraw_fee": "1.5",
                "withdraw_fee_ratio": "0",
                "min_withdraw_amount": "3"
            }
        ]
    });

    let currency = mappers::map_currency_for_network(&raw, "spl-key").unwrap();
    assert_eq!(currency.id, "usdt");
    assert_eq!(currency.precision, 6);
    assert_eq!(currency.blockchain_key.as_deref(), Some("spl-key"));
    assert_eq!(currency.withdraw_fee.unwrap().to_string(), "1.5");
    assert_eq!(currency.withdraw_fee_ratio.unwrap().to_string(), "0");
    assert_eq!(currency.min_withdraw_amount.unwrap().to_string(), "3");
    assert_eq!(currency.withdrawal_enabled, Some(true));
    assert!(mappers::map_currency_for_network(&raw, "missing-key").is_none());
    assert!(mappers::map_currency_for_network(&raw, "SPL-KEY").is_none());

    let mut duplicate = raw.clone();
    duplicate["networks"].as_array_mut().unwrap().push(json!({
        "blockchain_key": "spl-key",
        "withdraw_enabled": true,
        "withdraw_fee": "99",
        "withdraw_fee_ratio": "0",
        "min_withdraw_amount": "99"
    }));
    assert!(mappers::map_currency_for_network(&duplicate, "spl-key").is_none());
}

#[test]
fn map_currency_does_not_wrap_oversized_precision() {
    let currency = mappers::map_currency(&json!({
        "id": "prl",
        "precision": 4294967296u64
    }));
    assert_eq!(currency.precision, u32::MAX);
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

#[test]
fn map_withdraw_distinguishes_missing_fee_from_zero_fee() {
    let without_fee = mappers::map_withdraw(&json!({
        "id": 1,
        "currency_id": "usdt",
        "amount": "10",
        "status": "succeed"
    }));
    assert!(without_fee.fee.is_none());

    let zero_fee = mappers::map_withdraw(&json!({
        "id": 2,
        "currency_id": "usdt",
        "amount": "10",
        "fee": "0",
        "status": "succeed"
    }));
    assert_eq!(zero_fee.fee.unwrap().to_string(), "0");
}

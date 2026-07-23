use pearl_system::config::{
    AppConfig, AutomationAction, AutomationAmountMode, AutomationConfig,
    AutomationPendingOperation, AutomationRule,
};

fn sell_rule(mode: AutomationAmountMode) -> AutomationRule {
    AutomationRule {
        id: "rule-1".into(),
        name: "sell".into(),
        enabled: false,
        needs_confirmation: true,
        trigger_amount: "10".into(),
        amount_mode: mode,
        max_amount: "5".into(),
        amount_precision: 8,
        action: AutomationAction::MarketSell {
            market: "prlusdt".into(),
        },
        pending_operation: None,
        last_error: None,
        stats: Default::default(),
        updated_at: String::new(),
    }
}

#[test]
fn old_config_defaults_automation_to_disabled() {
    let config = AppConfig::default_config();
    assert_eq!(config.automation, AutomationConfig::default());
}

#[test]
fn reserve_must_be_lower_than_trigger() {
    let rule = sell_rule(AutomationAmountMode::KeepReserve {
        reserve_amount: "10".into(),
    });
    assert!(rule.validate().is_err());
}

#[test]
fn requires_a_positive_per_execution_cap() {
    let mut rule = sell_rule(AutomationAmountMode::AllAvailable);
    rule.max_amount = "0".into();
    assert!(rule.validate().is_err());
}

#[test]
fn rejects_unsupported_automation_market() {
    let mut rule = sell_rule(AutomationAmountMode::AllAvailable);
    rule.action = AutomationAction::MarketSell {
        market: "otherusdt".into(),
    };
    assert!(rule.validate().is_err());
}

#[test]
fn rejects_amount_precision_above_coin_precision() {
    let mut rule = sell_rule(AutomationAmountMode::AllAvailable);
    rule.amount_precision = 9;
    assert!(rule.validate().is_err());
}

#[test]
fn legacy_rule_defaults_to_eight_decimal_places() {
    let mut value = serde_json::to_value(sell_rule(AutomationAmountMode::AllAvailable)).unwrap();
    value.as_object_mut().unwrap().remove("amount_precision");
    let restored: AutomationRule = serde_json::from_value(value).unwrap();
    assert_eq!(restored.amount_precision, 8);
}

#[test]
fn legacy_automation_data_defaults_new_history_stats_and_pending_metadata() {
    let mut rule = sell_rule(AutomationAmountMode::AllAvailable);
    rule.pending_operation = Some(AutomationPendingOperation {
        operation_type: "market_sell".into(),
        remote_id: "123".into(),
        submitted_at: "2026-07-23T00:00:00Z".into(),
        asset: Some("PRL".into()),
        amount: Some("5".into()),
        fee: None,
        quote_asset: Some("USDT".into()),
        quote_amount: None,
    });
    let mut value = serde_json::to_value(AutomationConfig {
        rules: vec![rule],
        ..Default::default()
    })
    .unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("check_history");
    let legacy_rule = object.get_mut("rules").unwrap().as_array_mut().unwrap()[0]
        .as_object_mut()
        .unwrap();
    legacy_rule.remove("stats");
    let pending = legacy_rule
        .get_mut("pending_operation")
        .unwrap()
        .as_object_mut()
        .unwrap();
    for field in ["asset", "amount", "fee", "quote_asset", "quote_amount"] {
        pending.remove(field);
    }

    let restored: AutomationConfig = serde_json::from_value(value).unwrap();
    assert!(restored.check_history.is_empty());
    assert_eq!(restored.rules[0].stats.success_count, 0);
    assert_eq!(restored.rules[0].stats.total_amount, "0");
    let pending = restored.rules[0].pending_operation.as_ref().unwrap();
    assert_eq!(pending.remote_id, "123");
    assert!(pending.amount.is_none());
    assert!(pending.quote_amount.is_none());
}

#[test]
fn rejects_unbounded_wallet_fee_rates() {
    let mut rule = sell_rule(AutomationAmountMode::AllAvailable);
    rule.action = AutomationAction::WalletTransfer {
        wallet_id: "wallet".into(),
        coin: "prl".into(),
        destination: "prl1destination".into(),
        fee_rate: 1_001.0,
    };
    assert!(rule.validate().is_err());
}

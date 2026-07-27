use chrono::Utc;
use log::{info, warn};
use pearl_exchange::mappers;
use pearl_exchange::state::ExchangeState;
use pearl_system::config::{
    AppConfig, AutomationAction, AutomationAmountMode, AutomationConfig, AutomationEvent,
    AutomationPendingOperation, AutomationRule, AutomationRuleStats,
};
use pearl_wallet::api::transaction::{
    send_for_wallet, spend_snapshot_for_wallet, transaction_status_for_coin,
};
use pearl_wallet::coin::Coin;
use pearl_wallet::wallet::key::verify_address;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::future::Future;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

const HISTORY_LIMIT: usize = 500;
const CHECK_HISTORY_LIMIT: usize = 200;
const DELETED_HISTORY_LIMIT: usize = 1_000;
const DELETED_CHECK_HISTORY_LIMIT: usize = 500;

#[derive(Debug, Clone, Deserialize)]
pub struct AutomationSettings {
    pub enabled: bool,
    pub start_on_launch: bool,
    pub keep_running_in_tray: bool,
}

#[derive(Debug, Clone, Default)]
struct OperationDetails {
    operation_type: Option<String>,
    asset: Option<String>,
    amount: Option<String>,
    fee: Option<String>,
    quote_asset: Option<String>,
    quote_amount: Option<String>,
}

#[derive(Debug)]
enum ProcessError {
    Transient(String),
    RequiresConfirmation(String),
}

impl ProcessError {
    fn message(&self) -> &str {
        match self {
            Self::Transient(message) | Self::RequiresConfirmation(message) => message,
        }
    }

    fn requires_confirmation(&self) -> bool {
        matches!(self, Self::RequiresConfirmation(_))
    }
}

impl From<String> for ProcessError {
    fn from(message: String) -> Self {
        Self::Transient(message)
    }
}

impl From<&str> for ProcessError {
    fn from(message: &str) -> Self {
        Self::Transient(message.to_string())
    }
}

impl OperationDetails {
    fn from_pending(pending: &AutomationPendingOperation) -> Self {
        Self {
            operation_type: Some(pending.operation_type.clone()),
            asset: pending.asset.clone(),
            amount: pending.amount.clone(),
            fee: pending.fee.clone(),
            quote_asset: pending.quote_asset.clone(),
            quote_amount: pending.quote_amount.clone(),
        }
    }
}

pub struct AutomationState {
    config_lock: Mutex<()>,
    shutting_down: AtomicBool,
}

impl Default for AutomationState {
    fn default() -> Self {
        Self {
            config_lock: Mutex::new(()),
            shutting_down: AtomicBool::new(false),
        }
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        info!("[Automation] scheduler started: interval=60s");
        loop {
            if let Err(error) = tick(&app).await {
                log::error!("[Automation] scheduled tick failed: {error}");
            }
            if app
                .state::<AutomationState>()
                .shutting_down
                .load(Ordering::SeqCst)
            {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

pub async fn tick(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<AutomationState>();
    if state.shutting_down.load(Ordering::SeqCst) {
        return Ok(false);
    }
    let Ok(_guard) = state.config_lock.try_lock() else {
        warn!("[Automation] scheduled tick skipped: another automation operation is running");
        return Ok(false);
    };
    tick_inner(app).await?;
    Ok(true)
}

pub fn begin_shutdown(app: &AppHandle) -> bool {
    let state = app.state::<AutomationState>();
    !state.shutting_down.swap(true, Ordering::SeqCst)
}

pub async fn wait_until_idle(app: &AppHandle) {
    let state = app.state::<AutomationState>();
    let _guard = state.config_lock.lock().await;
}

pub async fn with_config_lock<T>(
    app: &AppHandle,
    operation: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<AutomationState>();
    let _guard = state.config_lock.lock().await;
    operation()
}

pub async fn with_config_lock_async<T, F, Fut>(app: &AppHandle, operation: F) -> Result<T, String>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, String>>,
{
    let state = app.state::<AutomationState>();
    let _guard = state.config_lock.lock().await;
    operation().await
}

async fn tick_inner(app: &AppHandle) -> Result<(), String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    let enabled_rules = config
        .automation
        .rules
        .iter()
        .filter(|rule| rule.enabled && !rule.needs_confirmation)
        .count();
    let pending_rules = config
        .automation
        .rules
        .iter()
        .filter(|rule| rule.enabled && !rule.needs_confirmation && rule.pending_operation.is_some())
        .count();
    let runnable_rules = if config.automation.enabled {
        enabled_rules - pending_rules
    } else {
        0
    };
    info!(
        "[Automation] scheduled tick: global_enabled={}, enabled_rules={}, runnable_rules={}, pending_rules={}, total_rules={}",
        config.automation.enabled,
        enabled_rules,
        runnable_rules,
        pending_rules,
        config.automation.rules.len()
    );
    if !config.automation.enabled {
        log::debug!("[Automation] scheduled tick skipped: global automation is disabled");
        return Ok(());
    }
    for index in 0..config.automation.rules.len() {
        if !config.automation.rules[index].enabled
            || config.automation.rules[index].needs_confirmation
        {
            continue;
        }
        let result = {
            let automation = &mut config.automation;
            process_rule(
                app,
                &mut automation.rules[index],
                &mut automation.history,
                &mut automation.check_history,
            )
            .await
        };
        if let Err(error) = result {
            let error_message = error.message().to_string();
            let uncertain_submission = config.automation.rules[index]
                .pending_operation
                .as_ref()
                .is_some_and(|pending| pending.remote_id.trim().is_empty());
            if !error.requires_confirmation() && !uncertain_submission {
                let rule = config.automation.rules[index].clone();
                warn!(
                    "[Automation] rule={} transient check failed; will retry next tick: {}",
                    rule.id, error_message
                );
                add_event(
                    &mut config.automation.check_history,
                    &rule,
                    "skipped",
                    format!("本次检查失败，将在下次继续：{error_message}"),
                    rule.pending_operation.as_ref().and_then(|pending| {
                        (!pending.remote_id.is_empty()).then(|| pending.remote_id.clone())
                    }),
                );
                config.save().map_err(|error| error.to_string())?;
                continue;
            }
            let rule_snapshot = {
                let rule = &mut config.automation.rules[index];
                warn!(
                    "[Automation] rule={} paused after an execution error: {}",
                    rule.id, error_message
                );
                rule.enabled = false;
                rule.needs_confirmation = true;
                rule.last_error = Some(error_message.clone());
                rule.clone()
            };
            add_event(
                &mut config.automation.history,
                &rule_snapshot,
                "needs_confirmation",
                format!("执行失败或结果不确定，规则已暂停：{error_message}"),
                None,
            );
        }
        // Persist every rule independently. A slow or failing later rule must
        // not keep an earlier remote ID only in memory.
        config.save().map_err(|error| error.to_string())?;
    }
    trim_events_per_rule(&mut config.automation.history, HISTORY_LIMIT);
    trim_events_per_rule(&mut config.automation.check_history, CHECK_HISTORY_LIMIT);
    trim_deleted_rule_events(
        &mut config.automation.history,
        &config.automation.rules,
        DELETED_HISTORY_LIMIT,
    );
    trim_deleted_rule_events(
        &mut config.automation.check_history,
        &config.automation.rules,
        DELETED_CHECK_HISTORY_LIMIT,
    );
    config.automation.last_check_at = Some(now());
    config.save().map_err(|error| error.to_string())?;
    log::debug!("[Automation] scheduled tick completed");
    Ok(())
}

async fn process_rule(
    app: &AppHandle,
    rule: &mut AutomationRule,
    history: &mut Vec<AutomationEvent>,
    check_history: &mut Vec<AutomationEvent>,
) -> Result<(), ProcessError> {
    if let Some(pending) = rule.pending_operation.clone() {
        return reconcile_pending(app, rule, history, check_history, pending).await;
    }
    rule.validate()
        .map_err(ProcessError::RequiresConfirmation)?;
    match rule.action.clone() {
        AutomationAction::WalletTransfer {
            ref wallet_id,
            ref coin,
            ref destination,
            fee_rate,
        } => {
            let coin = parse_coin(coin)?;
            if !verify_address(coin, destination) {
                return Err(ProcessError::RequiresConfirmation(
                    "钱包转账目标地址无效或币种不匹配".into(),
                ));
            }
            let wallet_state = app.state::<pearl_wallet::state::WalletState>();
            let snapshot = spend_snapshot_for_wallet(&wallet_state, wallet_id, coin, fee_rate)
                .await
                .map_err(|error| error.to_string())?;
            let balance = decimal_from_atoms(snapshot.confirmed_balance_atoms);
            let fee_reserve = decimal_from_atoms(snapshot.conservative_fee_atoms);
            let Some(amount) = calculate_wallet_amount(rule, balance, fee_reserve)? else {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "余额未达到触发条件，或扣除保留余额与矿工费后可执行金额为零",
                    None,
                );
                return Ok(());
            };
            let amount = truncate_amount(amount, rule.amount_precision);
            if amount <= Decimal::ZERO {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "按规则精度截断后，钱包转账金额为零",
                    None,
                );
                return Ok(());
            }
            let pending = AutomationPendingOperation {
                operation_type: "wallet_transfer".to_string(),
                remote_id: String::new(),
                submitted_at: now(),
                asset: Some(coin.symbol().to_string()),
                amount: Some(amount.to_string()),
                fee: None,
                quote_asset: None,
                quote_amount: None,
            };
            let response = send_for_wallet(
                &wallet_state,
                wallet_id,
                coin,
                destination,
                decimal_to_atoms(amount)?,
                fee_rate,
                || {
                    stage_operation(rule, pending).map_err(|error| {
                        pearl_wallet::error::WalletError::Internal(anyhow::anyhow!(
                            "failed to persist the pre-broadcast journal: {}",
                            error.message()
                        ))
                    })
                },
            )
            .await
            .map_err(|error| error.to_string())?;
            let remote_id = response.txid;
            if remote_id.trim().is_empty() {
                return Err("钱包节点接受了广播请求，但没有返回交易 ID；提交结果未知".into());
            }
            let fee = decimal_from_f64(response.fee)?.to_string();
            let pending = rule
                .pending_operation
                .as_mut()
                .expect("operation was durably staged before submission");
            pending.remote_id = remote_id.clone();
            pending.fee = Some(fee.clone());
            add_event_with_details(
                history,
                rule,
                "submitted",
                format!("已提交 {} {} 链上转账", amount, coin.symbol()),
                Some(remote_id),
                OperationDetails {
                    operation_type: Some("wallet_transfer".to_string()),
                    asset: Some(coin.symbol().to_string()),
                    amount: Some(amount.to_string()),
                    fee: Some(fee),
                    ..Default::default()
                },
            );
        }
        AutomationAction::MarketSell { ref market } => {
            let exchange = app.state::<ExchangeState>();
            let client = exchange.client.lock().await;
            let raw_market = client
                .get_market(market)
                .await
                .map_err(|error| error.to_string())?;
            let market_info = validated_market_metadata(&raw_market, market)
                .map_err(ProcessError::RequiresConfirmation)?;
            let currency = market_info.base_unit.to_lowercase();
            let raw_balances = client
                .get_spot_balances()
                .await
                .map_err(|error| error.to_string())?;
            let balances = raw_balances
                .as_array()
                .ok_or_else(|| "SafeTrade 余额接口返回格式无效".to_string())?;
            let balance = balances
                .iter()
                .map(mappers::map_balance)
                .find(|item| item.currency.eq_ignore_ascii_case(&currency))
                .map(|item| item.balance)
                .unwrap_or(Decimal::ZERO);
            let Some(amount) = calculate_amount(rule, balance)? else {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "交易所可用余额未达到触发条件",
                    None,
                );
                return Ok(());
            };
            let amount = truncate_amount(amount, market_info.amount_precision);
            if amount < market_info.min_amount || amount <= Decimal::ZERO {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "市价卖出金额低于交易所最小数量",
                    None,
                );
                return Ok(());
            }
            let pending = AutomationPendingOperation {
                operation_type: "market_sell".to_string(),
                remote_id: String::new(),
                submitted_at: now(),
                asset: Some(currency.to_uppercase()),
                amount: Some(amount.to_string()),
                fee: None,
                quote_asset: Some(market_info.quote_unit.to_uppercase()),
                quote_amount: None,
            };
            stage_operation(rule, pending)?;
            let raw = client
                .create_order(&json!({ "market": market, "side": "sell", "amount": amount }))
                .await
                .map_err(|error| error.to_string())?;
            let order = mappers::map_order(&raw);
            if order.id <= 0 {
                return Err("SafeTrade 接受了卖单请求，但没有返回有效订单 ID；提交结果未知".into());
            }
            let remote_id = order.id.to_string();
            rule.pending_operation
                .as_mut()
                .expect("operation was durably staged before submission")
                .remote_id = remote_id.clone();
            add_event_with_details(
                history,
                rule,
                "submitted",
                format!("已提交 {} {} 市价卖单", amount, currency.to_uppercase()),
                Some(remote_id),
                OperationDetails {
                    operation_type: Some("market_sell".to_string()),
                    asset: Some(currency.to_uppercase()),
                    amount: Some(amount.to_string()),
                    quote_asset: Some(market_info.quote_unit.to_uppercase()),
                    ..Default::default()
                },
            );
        }
        AutomationAction::ExchangeWithdraw {
            ref currency,
            beneficiary_id,
            ref blockchain_key,
        } => {
            let exchange = app.state::<ExchangeState>();
            let client = exchange.client.lock().await;
            let raw_currency = client
                .get_currency(currency)
                .await
                .map_err(|error| error.to_string())?;
            let currency_info = mappers::map_currency_for_network(&raw_currency, blockchain_key)
                .ok_or_else(|| {
                    ProcessError::RequiresConfirmation(format!(
                        "SafeTrade 没有返回所选网络 {} 的币种元数据",
                        blockchain_key
                    ))
                })?;
            let (withdraw_fee, min_withdraw_amount) =
                validated_withdraw_metadata(&currency_info, currency, blockchain_key)
                    .map_err(ProcessError::RequiresConfirmation)?;
            let raw_beneficiaries = client
                .get_beneficiaries(Some(currency), Some("active"), Some(blockchain_key))
                .await
                .map_err(|error| error.to_string())?;
            let beneficiaries = raw_beneficiaries
                .as_array()
                .ok_or_else(|| "SafeTrade 白名单接口返回格式无效".to_string())?;
            let beneficiary = beneficiaries
                .iter()
                .map(mappers::map_beneficiary)
                .find(|item| item.id == beneficiary_id)
                .ok_or_else(|| {
                    ProcessError::RequiresConfirmation(
                        "选择的白名单地址已不存在、未启用或链标识不匹配".into(),
                    )
                })?;
            if beneficiary.blockchain_key.as_deref() != Some(blockchain_key) {
                return Err(ProcessError::RequiresConfirmation(
                    "白名单地址的链标识已变化".into(),
                ));
            }
            if !beneficiary.currency_id.eq_ignore_ascii_case(currency)
                || beneficiary
                    .state
                    .as_deref()
                    .is_some_and(|state| state != "active")
            {
                return Err(ProcessError::RequiresConfirmation(
                    "白名单受益人的币种或启用状态已变化".into(),
                ));
            }
            let raw_balances = client
                .get_spot_balances()
                .await
                .map_err(|error| error.to_string())?;
            let balances = raw_balances
                .as_array()
                .ok_or_else(|| "SafeTrade 余额接口返回格式无效".to_string())?;
            let balance = balances
                .iter()
                .map(mappers::map_balance)
                .find(|item| item.currency.eq_ignore_ascii_case(currency))
                .map(|item| item.balance)
                .unwrap_or(Decimal::ZERO);
            let Some(amount) = calculate_withdraw_amount(rule, balance, withdraw_fee)? else {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "交易所可提现余额未达到触发条件",
                    None,
                );
                return Ok(());
            };
            let amount = truncate_amount(amount, currency_info.precision);
            if amount <= Decimal::ZERO {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    "按规则精度截断后，提现金额为零",
                    None,
                );
                return Ok(());
            }
            if amount < min_withdraw_amount {
                add_event(
                    check_history,
                    rule,
                    "skipped",
                    format!(
                        "可提现金额低于 SafeTrade 最小提现额 {} {}",
                        min_withdraw_amount,
                        currency.to_uppercase()
                    ),
                    None,
                );
                return Ok(());
            }
            let pending = AutomationPendingOperation {
                operation_type: "exchange_withdraw".to_string(),
                remote_id: String::new(),
                submitted_at: now(),
                asset: Some(currency.to_uppercase()),
                amount: Some(amount.to_string()),
                fee: Some(withdraw_fee.to_string()),
                quote_asset: None,
                quote_amount: None,
            };
            stage_operation(rule, pending)?;
            let raw = client
                .create_withdraw(&json!({
                    "currency": currency,
                    "blockchain_key": blockchain_key,
                    "amount": amount,
                    "beneficiary_id": beneficiary_id,
                }))
                .await
                .map_err(|error| error.to_string())?;
            let withdraw = mappers::map_withdraw(&raw);
            if withdraw.id <= 0 {
                return Err("SafeTrade 接受了提现请求，但没有返回有效提现 ID；提交结果未知".into());
            }
            let remote_id = withdraw.id.to_string();
            let pending = rule
                .pending_operation
                .as_mut()
                .expect("operation was durably staged before submission");
            pending.remote_id = remote_id.clone();
            let actual_fee = withdraw.fee.unwrap_or(withdraw_fee);
            if actual_fee < Decimal::ZERO {
                return Err(ProcessError::RequiresConfirmation(
                    "SafeTrade 返回了无效的负数提现手续费".into(),
                ));
            }
            pending.fee = Some(actual_fee.to_string());
            add_event_with_details(
                history,
                rule,
                "submitted",
                format!("已提交 {} {} 提现", amount, currency.to_uppercase()),
                Some(remote_id),
                OperationDetails {
                    operation_type: Some("exchange_withdraw".to_string()),
                    asset: Some(currency.to_uppercase()),
                    amount: Some(amount.to_string()),
                    fee: Some(actual_fee.to_string()),
                    ..Default::default()
                },
            );
        }
    }
    Ok(())
}

fn stage_operation(
    rule: &mut AutomationRule,
    pending: AutomationPendingOperation,
) -> Result<(), ProcessError> {
    if rule.pending_operation.is_some() {
        return Err("规则已有待处理操作，禁止重复提交".into());
    }
    // Write-ahead marker: if the process exits after the remote side effect but
    // before receiving its ID, the next launch sees this marker and requires a
    // human decision instead of submitting again.
    let mut persisted = AppConfig::load().map_err(|error| error.to_string())?;
    let target = persisted
        .automation
        .rules
        .iter_mut()
        .find(|candidate| candidate.id == rule.id)
        .ok_or_else(|| "规则在提交前已不存在".to_string())?;
    if target.pending_operation.is_some() {
        return Err("持久化规则已有待处理操作，禁止重复提交".into());
    }
    target.pending_operation = Some(pending.clone());
    persisted.save().map_err(|error| error.to_string())?;
    rule.pending_operation = Some(pending);
    Ok(())
}

async fn reconcile_pending(
    app: &AppHandle,
    rule: &mut AutomationRule,
    history: &mut Vec<AutomationEvent>,
    check_history: &mut Vec<AutomationEvent>,
    pending: AutomationPendingOperation,
) -> Result<(), ProcessError> {
    if pending.remote_id.trim().is_empty() {
        return Err(ProcessError::RequiresConfirmation(
            "上次写操作已开始，但未取得远端 ID；请核实区块链或交易所结果后人工处理".into(),
        ));
    }
    let stale = pending_is_stale(&pending).map_err(ProcessError::RequiresConfirmation)?;
    let completion = match pending.operation_type.as_str() {
        "wallet_transfer" => {
            let AutomationAction::WalletTransfer { coin, .. } = &rule.action else {
                return Err(ProcessError::RequiresConfirmation(
                    "规则类型与待处理操作不匹配".into(),
                ));
            };
            let wallet_state = app.state::<pearl_wallet::state::WalletState>();
            let confirmed = transaction_status_for_coin(
                &wallet_state,
                pending.remote_id.clone(),
                parse_coin(coin).map_err(ProcessError::RequiresConfirmation)?,
            )
            .await
            .map_err(|error| pending_read_error(&pending, stale, error.to_string()))?
            .confirmations
                > 0;
            confirmed.then(|| OperationDetails::from_pending(&pending))
        }
        "market_sell" => {
            let id = pending
                .remote_id
                .parse::<i64>()
                .map_err(|_| ProcessError::RequiresConfirmation("订单 ID 无效".into()))?;
            let exchange = app.state::<ExchangeState>();
            let client = exchange.client.lock().await;
            let raw = client
                .get_order(id)
                .await
                .map_err(|error| pending_read_error(&pending, stale, error.to_string()))?;
            let order = mappers::map_order(&raw);
            if order.id != id || order.state.trim().is_empty() {
                return Err(pending_read_error(
                    &pending,
                    stale,
                    "SafeTrade 订单详情返回格式无效或订单 ID 不匹配".into(),
                ));
            }
            if order_is_terminal_success(&order.state, &pending.remote_id)
                .map_err(ProcessError::RequiresConfirmation)?
            {
                if order.filled_amount <= Decimal::ZERO {
                    return Err(ProcessError::RequiresConfirmation(format!(
                        "卖出订单 {} 已结束，但交易所返回的实际成交数量无效",
                        pending.remote_id
                    )));
                }
                let mut details = OperationDetails::from_pending(&pending);
                details.amount = Some(order.filled_amount.to_string());
                details.quote_amount =
                    actual_filled_quote_amount(&raw, &order).map(|amount| amount.to_string());
                Some(details)
            } else {
                None
            }
        }
        "exchange_withdraw" => {
            let id = pending
                .remote_id
                .parse::<i64>()
                .map_err(|_| ProcessError::RequiresConfirmation("提现 ID 无效".into()))?;
            let AutomationAction::ExchangeWithdraw { currency, .. } = &rule.action else {
                return Err(ProcessError::RequiresConfirmation(
                    "规则类型与待处理提现不匹配".into(),
                ));
            };
            let currency = currency.clone();
            let exchange = app.state::<ExchangeState>();
            let client = exchange.client.lock().await;
            let mut withdraw = None;
            for page in 1..=10 {
                let raw = client
                    .list_withdraws(Some(&currency), None, Some(100), Some(page))
                    .await
                    .map_err(|error| pending_read_error(&pending, stale, error.to_string()))?;
                let items = raw.as_array().ok_or_else(|| {
                    pending_read_error(&pending, stale, "SafeTrade 提现记录接口返回格式无效".into())
                })?;
                withdraw = items
                    .iter()
                    .map(mappers::map_withdraw)
                    .find(|item| item.id == id);
                if withdraw.is_some() || items.len() < 100 {
                    break;
                }
            }
            log::debug!(
                "[Automation] rule={} withdraw_id={} remote_status={}",
                rule.id,
                pending.remote_id,
                withdraw
                    .as_ref()
                    .map(|item| item.status.as_str())
                    .unwrap_or("not_found")
            );
            if withdraw
                .as_ref()
                .is_some_and(|item| item.status.trim().is_empty())
            {
                return Err(pending_read_error(
                    &pending,
                    stale,
                    "SafeTrade 提现记录缺少状态".into(),
                ));
            }
            match withdraw {
                Some(withdraw)
                    if withdraw_is_terminal_success(&withdraw.status, &pending.remote_id)
                        .map_err(ProcessError::RequiresConfirmation)? =>
                {
                    if withdraw.amount <= Decimal::ZERO
                        || withdraw.fee.is_some_and(|fee| fee < Decimal::ZERO)
                    {
                        return Err(ProcessError::RequiresConfirmation(format!(
                            "提现 {} 已完成，但交易所返回的金额或手续费无效",
                            pending.remote_id
                        )));
                    }
                    let mut details = OperationDetails::from_pending(&pending);
                    details.amount = Some(withdraw.amount.to_string());
                    if let Some(fee) = withdraw.fee {
                        details.fee = Some(fee.to_string());
                    }
                    Some(details)
                }
                _ => None,
            }
        }
        _ => {
            return Err(ProcessError::RequiresConfirmation(
                "未知的待处理操作类型".into(),
            ))
        }
    };
    if completion.is_none() && stale {
        return Err(ProcessError::RequiresConfirmation(format!(
            "远端操作 {} 超过等待时限仍未终结；规则已暂停，请人工核实",
            pending.remote_id
        )));
    }
    if let Some(details) = completion {
        record_success(rule, &details).map_err(ProcessError::RequiresConfirmation)?;
        rule.pending_operation = None;
        add_event_with_details(
            history,
            rule,
            "confirmed",
            "远端操作已完成",
            Some(pending.remote_id),
            details,
        );
    } else {
        add_event(
            check_history,
            rule,
            "pending",
            "等待远端操作终结，暂不重复提交",
            Some(pending.remote_id),
        );
    }
    Ok(())
}

fn pending_is_stale(pending: &AutomationPendingOperation) -> Result<bool, String> {
    let timeout_hours = match pending.operation_type.as_str() {
        "market_sell" => 1,
        "wallet_transfer" => 48,
        "exchange_withdraw" => 72,
        _ => 1,
    };
    let submitted = chrono::DateTime::parse_from_rfc3339(&pending.submitted_at)
        .map_err(|_| "待处理操作的提交时间无效；无法安全判断超时，请人工核实".to_string())?;
    Ok(
        Utc::now().signed_duration_since(submitted.with_timezone(&Utc))
            > chrono::Duration::hours(timeout_hours),
    )
}

fn pending_read_error(
    pending: &AutomationPendingOperation,
    stale: bool,
    error: String,
) -> ProcessError {
    if stale {
        ProcessError::RequiresConfirmation(format!(
            "远端操作 {} 已超过等待时限，且本次状态查询失败：{}；请人工核实",
            pending.remote_id, error
        ))
    } else {
        ProcessError::Transient(error)
    }
}

fn order_is_terminal_success(state: &str, remote_id: &str) -> Result<bool, String> {
    match state.to_ascii_lowercase().as_str() {
        "done" => Ok(true),
        "cancel" | "canceled" | "rejected" => Err(format!(
            "卖出订单 {remote_id} 已以 {state} 状态结束；为避免自动重试，规则已暂停"
        )),
        _ => Ok(false),
    }
}

fn withdraw_is_terminal_success(status: &str, remote_id: &str) -> Result<bool, String> {
    match status.to_ascii_lowercase().as_str() {
        "completed" | "complete" | "done" | "success" | "succeed" | "succeeded" => Ok(true),
        "failed" | "rejected" | "canceled" | "cancelled" | "errored" | "skipped" => Err(format!(
            "提现 {remote_id} 已以 {status} 状态结束；为避免自动重试，规则已暂停"
        )),
        _ => Ok(false),
    }
}

fn actual_filled_quote_amount(
    raw: &serde_json::Value,
    order: &pearl_exchange::types::Order,
) -> Option<Decimal> {
    let target = raw.get("order").unwrap_or(raw);
    for key in [
        "filled_total",
        "executed_total",
        "filled_quote_amount",
        "executed_quote_amount",
    ] {
        if let Some(value) = target.get(key).and_then(json_decimal) {
            return Some(value);
        }
    }
    order.avg_price.map(|price| price * order.filled_amount)
}

fn validated_market_metadata(
    raw: &serde_json::Value,
    requested_market: &str,
) -> Result<pearl_exchange::types::Market, String> {
    let target = raw.get("market").unwrap_or(raw);
    if target.get("amount_precision").is_none() || target.get("min_amount").is_none() {
        return Err("SafeTrade 交易对元数据缺少数量精度或最小成交数量".into());
    }
    let market = mappers::map_market(target);
    let expected_base = requested_market
        .strip_suffix("usdt")
        .ok_or_else(|| "不支持的 SafeTrade 交易对".to_string())?;
    if !market.id.eq_ignore_ascii_case(requested_market)
        || !market.base_unit.eq_ignore_ascii_case(expected_base)
        || !market.quote_unit.eq_ignore_ascii_case("usdt")
        || market.amount_precision > 8
        || market.min_amount <= Decimal::ZERO
    {
        return Err("SafeTrade 返回的交易对元数据无效或与规则不匹配".into());
    }
    if market
        .state
        .as_deref()
        .is_some_and(|state| !matches!(state.to_ascii_lowercase().as_str(), "enabled" | "active"))
    {
        return Err(format!(
            "SafeTrade 交易对 {} 当前不可交易",
            requested_market.to_uppercase()
        ));
    }
    Ok(market)
}

fn validated_withdraw_metadata(
    currency: &pearl_exchange::types::Currency,
    requested_currency: &str,
    requested_blockchain_key: &str,
) -> Result<(Decimal, Decimal), String> {
    if !currency.id.eq_ignore_ascii_case(requested_currency)
        || currency.precision > 8
        || requested_blockchain_key.is_empty()
        || currency.blockchain_key.as_deref() != Some(requested_blockchain_key)
    {
        return Err("SafeTrade 返回的币种提现元数据无效".into());
    }
    if currency.withdrawal_enabled != Some(true) {
        return Err(format!(
            "SafeTrade 当前未启用 {} 在网络 {} 上的提现",
            requested_currency.to_uppercase(),
            requested_blockchain_key
        ));
    }
    match currency.withdraw_fee_ratio {
        Some(ratio) if ratio == Decimal::ZERO => {}
        Some(_) => return Err("SafeTrade 所选网络使用比例提现手续费，当前自动提现不支持".into()),
        None => return Err("SafeTrade 所选网络没有返回提现手续费率".into()),
    }
    let fee = currency
        .withdraw_fee
        .ok_or_else(|| "SafeTrade 所选网络没有返回提现手续费".to_string())?;
    let minimum = currency
        .min_withdraw_amount
        .ok_or_else(|| "SafeTrade 所选网络没有返回最小提现额".to_string())?;
    if fee < Decimal::ZERO || minimum <= Decimal::ZERO {
        return Err("SafeTrade 币种元数据中的提现手续费或最小提现额无效".into());
    }
    Ok((fee, minimum))
}

fn json_decimal(value: &serde_json::Value) -> Option<Decimal> {
    if let Some(value) = value.as_str() {
        Decimal::from_str(value).ok()
    } else if value.is_number() {
        Decimal::from_str(&value.to_string()).ok()
    } else {
        None
    }
}

fn add_decimal(total: &mut String, value: Option<&str>) -> Result<(), String> {
    let Some(value) = value else {
        return Ok(());
    };
    let current = Decimal::from_str(total)
        .map_err(|_| "已有执行统计金额损坏，拒绝覆盖原累计值".to_string())?;
    let increment = Decimal::from_str(value).map_err(|_| "执行统计金额无效".to_string())?;
    *total = (current + increment).normalize().to_string();
    Ok(())
}

fn record_success(rule: &mut AutomationRule, details: &OperationDetails) -> Result<(), String> {
    // Build the new snapshot separately so malformed remote data cannot leave a
    // partially incremented counter in the persisted configuration.
    let mut stats = rule.stats.clone();
    stats.success_count = stats.success_count.saturating_add(1);
    if details.asset.is_some() {
        stats.asset = details.asset.clone();
    }
    if details.quote_asset.is_some() {
        stats.quote_asset = details.quote_asset.clone();
    }
    add_decimal(&mut stats.total_amount, details.amount.as_deref())?;
    add_decimal(&mut stats.total_fee, details.fee.as_deref())?;
    if details.quote_amount.is_some() {
        add_decimal(
            &mut stats.total_quote_amount,
            details.quote_amount.as_deref(),
        )?;
        stats.quote_amount_count = stats.quote_amount_count.saturating_add(1);
    }
    stats.last_success_at = Some(now());
    rule.stats = stats;
    Ok(())
}

fn calculate_amount(rule: &AutomationRule, balance: Decimal) -> Result<Option<Decimal>, String> {
    let trigger = Decimal::from_str(&rule.trigger_amount).map_err(|_| "触发阈值无效")?;
    let cap = Decimal::from_str(&rule.max_amount).map_err(|_| "单次最大执行额无效")?;
    if balance < trigger {
        return Ok(None);
    }
    let candidate = match &rule.amount_mode {
        AutomationAmountMode::AllAvailable => balance,
        AutomationAmountMode::KeepReserve { reserve_amount } => {
            balance - Decimal::from_str(reserve_amount).map_err(|_| "保留余额无效")?
        }
    };
    let amount = candidate.min(cap);
    Ok((amount > Decimal::ZERO).then_some(amount))
}

fn calculate_wallet_amount(
    rule: &AutomationRule,
    balance: Decimal,
    fee_reserve: Decimal,
) -> Result<Option<Decimal>, String> {
    let trigger = Decimal::from_str(&rule.trigger_amount).map_err(|_| "触发阈值无效")?;
    let cap = Decimal::from_str(&rule.max_amount).map_err(|_| "单次最大执行额无效")?;
    if balance < trigger {
        return Ok(None);
    }
    let reserve = match &rule.amount_mode {
        AutomationAmountMode::AllAvailable => Decimal::ZERO,
        AutomationAmountMode::KeepReserve { reserve_amount } => {
            Decimal::from_str(reserve_amount).map_err(|_| "保留余额无效")?
        }
    };
    let amount = (balance - reserve - fee_reserve).min(cap);
    Ok((amount > Decimal::ZERO).then_some(amount))
}

fn calculate_withdraw_amount(
    rule: &AutomationRule,
    balance: Decimal,
    withdraw_fee: Decimal,
) -> Result<Option<Decimal>, String> {
    let trigger = Decimal::from_str(&rule.trigger_amount).map_err(|_| "触发阈值无效")?;
    let cap = Decimal::from_str(&rule.max_amount).map_err(|_| "单次最大执行额无效")?;
    if balance < trigger {
        return Ok(None);
    }
    let reserve = match &rule.amount_mode {
        AutomationAmountMode::AllAvailable => Decimal::ZERO,
        AutomationAmountMode::KeepReserve { reserve_amount } => {
            Decimal::from_str(reserve_amount).map_err(|_| "保留余额无效")?
        }
    };
    let amount = (balance - reserve - withdraw_fee).min(cap);
    Ok((amount > Decimal::ZERO).then_some(amount))
}

fn truncate_amount(amount: Decimal, precision: u32) -> Decimal {
    amount.round_dp_with_strategy(precision.min(8), RoundingStrategy::ToZero)
}

fn decimal_from_f64(value: f64) -> Result<Decimal, String> {
    Decimal::from_str(&format!("{value:.8}")).map_err(|_| "余额格式无效".to_string())
}

fn decimal_from_atoms(atoms: u64) -> Decimal {
    Decimal::from(atoms) / Decimal::from(100_000_000u64)
}

fn decimal_to_atoms(amount: Decimal) -> Result<u64, String> {
    (amount * Decimal::from(100_000_000u64))
        .to_u64()
        .ok_or_else(|| "钱包转账金额超出支持范围".to_string())
}

fn parse_coin(value: &str) -> Result<Coin, String> {
    match value {
        "prl" => Ok(Coin::Prl),
        "mdl" => Ok(Coin::Mdl),
        _ => Err("不支持的钱包币种".to_string()),
    }
}

fn add_event(
    history: &mut Vec<AutomationEvent>,
    rule: &AutomationRule,
    level: &str,
    message: impl Into<String>,
    remote_id: Option<String>,
) {
    add_event_with_details(
        history,
        rule,
        level,
        message,
        remote_id,
        OperationDetails::default(),
    );
}

fn add_event_with_details(
    history: &mut Vec<AutomationEvent>,
    rule: &AutomationRule,
    level: &str,
    message: impl Into<String>,
    remote_id: Option<String>,
    details: OperationDetails,
) {
    let message = message.into();
    if matches!(level, "skipped" | "pending") {
        log::debug!(
            "[Automation] rule={} event={} remote_id={} message={}",
            rule.id,
            level,
            remote_id.as_deref().unwrap_or("-"),
            message
        );
    } else {
        info!(
            "[Automation] rule={} event={} remote_id={} message={}",
            rule.id,
            level,
            remote_id.as_deref().unwrap_or("-"),
            message
        );
    }
    history.push(AutomationEvent {
        id: format!(
            "{}-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or_default(),
            rule.id
        ),
        rule_id: rule.id.clone(),
        level: level.to_string(),
        message,
        created_at: now(),
        remote_id,
        operation_type: details.operation_type,
        asset: details.asset,
        amount: details.amount,
        fee: details.fee,
        quote_asset: details.quote_asset,
        quote_amount: details.quote_amount,
    });
}

fn trim_events_per_rule(history: &mut Vec<AutomationEvent>, limit: usize) {
    let mut counts = HashMap::<String, usize>::new();
    let mut retained = Vec::with_capacity(history.len());
    for event in history.iter().rev() {
        let count = counts.entry(event.rule_id.clone()).or_default();
        if *count < limit {
            retained.push(event.clone());
            *count += 1;
        }
    }
    retained.reverse();
    *history = retained;
}

fn trim_deleted_rule_events(
    history: &mut Vec<AutomationEvent>,
    active_rules: &[AutomationRule],
    limit: usize,
) {
    let active_ids = active_rules
        .iter()
        .map(|rule| rule.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut deleted_count = 0usize;
    let mut retained = Vec::with_capacity(history.len());
    for event in history.iter().rev() {
        if active_ids.contains(event.rule_id.as_str()) || deleted_count < limit {
            if !active_ids.contains(event.rule_id.as_str()) {
                deleted_count += 1;
            }
            retained.push(event.clone());
        }
    }
    retained.reverse();
    *history = retained;
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub fn config() -> Result<AutomationConfig, String> {
    AppConfig::load()
        .map(|config| config.automation)
        .map_err(|error| error.to_string())
}

pub fn update_settings(settings: AutomationSettings) -> Result<AutomationConfig, String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    config.automation.enabled = settings.enabled;
    config.automation.start_on_launch = settings.start_on_launch;
    config.automation.keep_running_in_tray = settings.keep_running_in_tray;
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

pub fn create_rule(mut rule: AutomationRule) -> Result<AutomationConfig, String> {
    rule.validate()?;
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    if config
        .automation
        .rules
        .iter()
        .any(|item| item.id == rule.id)
    {
        return Err("规则 ID 已存在".to_string());
    }
    rule.enabled = false;
    rule.needs_confirmation = true;
    rule.pending_operation = None;
    rule.last_error = None;
    rule.stats = AutomationRuleStats::default();
    rule.updated_at = now();
    config.automation.rules.push(rule);
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

pub fn update_rule(mut updated: AutomationRule) -> Result<AutomationConfig, String> {
    updated.validate()?;
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    let current = config
        .automation
        .rules
        .iter()
        .find(|rule| rule.id == updated.id)
        .ok_or_else(|| "规则不存在".to_string())?;
    if current.pending_operation.is_some() {
        return Err("规则仍有待确认的远端操作，无法修改；请先等待完成或人工确认".to_string());
    }
    let reset_stats = stats_scope_changed(&current.action, &updated.action);
    let current_stats = current.stats.clone();
    updated.enabled = false;
    updated.needs_confirmation = true;
    updated.pending_operation = None;
    updated.last_error = None;
    updated.stats = if reset_stats {
        AutomationRuleStats::default()
    } else {
        current_stats
    };
    updated.updated_at = now();
    let target = config
        .automation
        .rules
        .iter_mut()
        .find(|rule| rule.id == updated.id)
        .expect("rule existence was checked");
    *target = updated;
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

fn stats_scope_changed(current: &AutomationAction, updated: &AutomationAction) -> bool {
    match (current, updated) {
        (
            AutomationAction::WalletTransfer {
                wallet_id: current_wallet,
                coin: current_coin,
                ..
            },
            AutomationAction::WalletTransfer {
                wallet_id: updated_wallet,
                coin: updated_coin,
                ..
            },
        ) => current_wallet != updated_wallet || current_coin != updated_coin,
        (
            AutomationAction::MarketSell {
                market: current_market,
            },
            AutomationAction::MarketSell {
                market: updated_market,
            },
        ) => current_market != updated_market,
        (
            AutomationAction::ExchangeWithdraw {
                currency: current_currency,
                beneficiary_id: current_beneficiary,
                blockchain_key: current_blockchain,
            },
            AutomationAction::ExchangeWithdraw {
                currency: updated_currency,
                beneficiary_id: updated_beneficiary,
                blockchain_key: updated_blockchain,
            },
        ) => {
            current_currency != updated_currency
                || current_beneficiary != updated_beneficiary
                || current_blockchain != updated_blockchain
        }
        _ => true,
    }
}

pub fn delete_rule(rule_id: &str) -> Result<AutomationConfig, String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    let rule = config
        .automation
        .rules
        .iter()
        .find(|rule| rule.id == rule_id)
        .ok_or_else(|| "规则不存在".to_string())?;
    if rule.pending_operation.is_some() {
        return Err("规则仍有待确认的远端操作，无法删除；请先等待完成或人工确认".to_string());
    }
    let deleted = rule.clone();
    add_event(
        &mut config.automation.history,
        &deleted,
        "deleted",
        format!(
            "规则「{}」已删除；既有资金执行记录保留在审计归档",
            deleted.name
        ),
        None,
    );
    config.automation.rules.retain(|rule| rule.id != rule_id);
    trim_deleted_rule_events(
        &mut config.automation.history,
        &config.automation.rules,
        DELETED_HISTORY_LIMIT,
    );
    trim_deleted_rule_events(
        &mut config.automation.check_history,
        &config.automation.rules,
        DELETED_CHECK_HISTORY_LIMIT,
    );
    info!("[Automation] rule={rule_id} deleted");
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

pub fn confirm_rule(rule_id: &str, enabled: bool) -> Result<AutomationConfig, String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    confirm_rule_in_config(&mut config.automation, rule_id, enabled)?;
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

fn confirm_rule_in_config(
    automation: &mut AutomationConfig,
    rule_id: &str,
    enabled: bool,
) -> Result<(), String> {
    let rule = automation
        .rules
        .iter_mut()
        .find(|rule| rule.id == rule_id)
        .ok_or_else(|| "规则不存在".to_string())?;
    rule.validate()?;
    if enabled
        && rule
            .pending_operation
            .as_ref()
            .is_some_and(|pending| pending.remote_id.trim().is_empty())
    {
        return Err("该规则存在没有远端 ID 的不确定操作；请先在详情页确认远端是否成功".into());
    }
    rule.enabled = enabled;
    rule.needs_confirmation = !enabled;
    rule.last_error = None;
    rule.updated_at = now();
    Ok(())
}

pub fn resolve_pending(rule_id: &str, completed: bool) -> Result<AutomationConfig, String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    resolve_pending_in_config(&mut config.automation, rule_id, completed)?;
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

fn resolve_pending_in_config(
    automation: &mut AutomationConfig,
    rule_id: &str,
    completed: bool,
) -> Result<(), String> {
    let index = automation
        .rules
        .iter()
        .position(|rule| rule.id == rule_id)
        .ok_or_else(|| "规则不存在".to_string())?;
    let pending = automation.rules[index]
        .pending_operation
        .clone()
        .ok_or_else(|| "规则没有待人工处理的操作".to_string())?;
    if !automation.rules[index].needs_confirmation {
        return Err("只能处理已暂停且需要人工确认的操作".into());
    }

    let remote_id = (!pending.remote_id.trim().is_empty()).then(|| pending.remote_id.clone());
    let details = OperationDetails::from_pending(&pending);
    {
        let rule = &mut automation.rules[index];
        rule.pending_operation = None;
        rule.enabled = false;
        rule.needs_confirmation = true;
        rule.last_error = None;
        rule.updated_at = now();
    }
    let rule = automation.rules[index].clone();
    if completed {
        add_event_with_details(
            &mut automation.history,
            &rule,
            "confirmed",
            "用户已在远端核实操作成功；由于缺少完整远端成交数据，本次未计入自动统计",
            remote_id,
            details,
        );
    } else {
        add_event_with_details(
            &mut automation.history,
            &rule,
            "needs_confirmation",
            "用户已核实远端操作未成功；待再次确认启用后才可创建新操作",
            remote_id,
            details,
        );
    }
    trim_events_per_rule(&mut automation.history, HISTORY_LIMIT);
    Ok(())
}

pub fn pause_all() -> Result<AutomationConfig, String> {
    let mut config = AppConfig::load().map_err(|error| error.to_string())?;
    config.automation.enabled = false;
    for rule in &mut config.automation.rules {
        rule.enabled = false;
        rule.needs_confirmation = true;
    }
    config.save().map_err(|error| error.to_string())?;
    Ok(config.automation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pearl_system::config::{AutomationAction, AutomationAmountMode};

    fn rule(mode: AutomationAmountMode) -> AutomationRule {
        AutomationRule {
            id: "r".to_string(),
            name: "r".to_string(),
            enabled: true,
            needs_confirmation: false,
            trigger_amount: "10".to_string(),
            amount_mode: mode,
            max_amount: "7".to_string(),
            amount_precision: 8,
            action: AutomationAction::MarketSell {
                market: "prlusdt".to_string(),
            },
            pending_operation: None,
            last_error: None,
            stats: Default::default(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn amount_obeys_threshold_reserve_and_cap() {
        assert_eq!(
            calculate_amount(&rule(AutomationAmountMode::AllAvailable), Decimal::from(12)).unwrap(),
            Some(Decimal::from(7))
        );
        assert_eq!(
            calculate_amount(
                &rule(AutomationAmountMode::KeepReserve {
                    reserve_amount: "8".to_string()
                }),
                Decimal::from(12)
            )
            .unwrap(),
            Some(Decimal::from(4))
        );
        assert_eq!(
            calculate_amount(&rule(AutomationAmountMode::AllAvailable), Decimal::from(9)).unwrap(),
            None
        );
    }

    #[test]
    fn failed_or_cancelled_remote_operations_require_manual_confirmation() {
        assert!(order_is_terminal_success("done", "1").unwrap());
        assert!(!order_is_terminal_success("wait", "1").unwrap());
        assert!(order_is_terminal_success("rejected", "1").is_err());
        assert!(order_is_terminal_success("canceled", "1").is_err());

        assert!(withdraw_is_terminal_success("completed", "2").unwrap());
        assert!(withdraw_is_terminal_success("succeed", "2").unwrap());
        assert!(withdraw_is_terminal_success("succeeded", "2").unwrap());
        assert!(withdraw_is_terminal_success("success", "2").unwrap());
        assert!(!withdraw_is_terminal_success("accepted", "2").unwrap());
        assert!(!withdraw_is_terminal_success("confirming", "2").unwrap());
        assert!(!withdraw_is_terminal_success("processing", "2").unwrap());
        assert!(withdraw_is_terminal_success("failed", "2").is_err());
        assert!(withdraw_is_terminal_success("rejected", "2").is_err());
        assert!(withdraw_is_terminal_success("skipped", "2").is_err());
    }

    #[test]
    fn wallet_amount_reserves_the_miner_fee_and_requested_balance() {
        assert_eq!(
            calculate_wallet_amount(
                &rule(AutomationAmountMode::AllAvailable),
                Decimal::from(12),
                Decimal::new(2, 1),
            )
            .unwrap(),
            Some(Decimal::from(7))
        );
        assert_eq!(
            calculate_wallet_amount(
                &rule(AutomationAmountMode::KeepReserve {
                    reserve_amount: "8".to_string(),
                }),
                Decimal::from(12),
                Decimal::new(2, 1),
            )
            .unwrap(),
            Some(Decimal::new(38, 1))
        );
    }

    #[test]
    fn withdraw_amount_reserves_exchange_fee_and_requested_balance() {
        assert_eq!(
            calculate_withdraw_amount(
                &rule(AutomationAmountMode::AllAvailable),
                Decimal::from(12),
                Decimal::ONE,
            )
            .unwrap(),
            Some(Decimal::from(7))
        );
        assert_eq!(
            calculate_withdraw_amount(
                &rule(AutomationAmountMode::KeepReserve {
                    reserve_amount: "8".to_string(),
                }),
                Decimal::from(12),
                Decimal::ONE,
            )
            .unwrap(),
            Some(Decimal::from(3))
        );
    }

    #[test]
    fn submitted_amounts_are_truncated_to_rule_precision() {
        assert_eq!(
            truncate_amount(Decimal::new(123456789, 8), 4),
            Decimal::new(12345, 4)
        );
        assert_eq!(truncate_amount(Decimal::new(199999999, 8), 0), Decimal::ONE);
    }

    #[test]
    fn filled_quote_amount_uses_only_exchange_reported_execution_data() {
        let mut order = pearl_exchange::types::Order {
            filled_amount: Decimal::from(4),
            avg_price: Some(Decimal::new(25, 1)),
            ..Default::default()
        };
        let explicit = serde_json::json!({
            "order": {
                "filled_total": "12.75",
                "total": "9999"
            }
        });
        assert_eq!(
            actual_filled_quote_amount(&explicit, &order),
            Some(Decimal::new(1275, 2))
        );

        assert_eq!(
            actual_filled_quote_amount(&serde_json::json!({"order": {}}), &order),
            Some(Decimal::from(10))
        );

        order.avg_price = None;
        assert_eq!(
            actual_filled_quote_amount(&serde_json::json!({"order": {"total": "9999"}}), &order),
            None
        );
    }

    #[test]
    fn success_statistics_accumulate_exact_amounts_and_known_quote_totals() {
        let mut rule = rule(AutomationAmountMode::AllAvailable);
        record_success(
            &mut rule,
            &OperationDetails {
                asset: Some("PRL".into()),
                amount: Some("2.25".into()),
                quote_asset: Some("USDT".into()),
                quote_amount: Some("1.125".into()),
                ..Default::default()
            },
        )
        .unwrap();
        record_success(
            &mut rule,
            &OperationDetails {
                asset: Some("PRL".into()),
                amount: Some("3.75".into()),
                quote_asset: Some("USDT".into()),
                quote_amount: None,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(rule.stats.success_count, 2);
        assert_eq!(rule.stats.total_amount, "6");
        assert_eq!(rule.stats.total_quote_amount, "1.125");
        assert_eq!(rule.stats.quote_amount_count, 1);
    }

    #[test]
    fn invalid_statistics_data_does_not_partially_change_the_snapshot() {
        let mut rule = rule(AutomationAmountMode::AllAvailable);
        let before = rule.stats.clone();
        let result = record_success(
            &mut rule,
            &OperationDetails {
                amount: Some("not-a-number".into()),
                ..Default::default()
            },
        );
        assert!(result.is_err());
        assert_eq!(rule.stats, before);
    }

    #[test]
    fn statistics_reset_scope_matches_the_rule_funding_source() {
        let sell = AutomationAction::MarketSell {
            market: "prlusdt".into(),
        };
        assert!(!stats_scope_changed(&sell, &sell));
        assert!(stats_scope_changed(
            &sell,
            &AutomationAction::MarketSell {
                market: "mdlusdt".into()
            }
        ));

        let wallet = AutomationAction::WalletTransfer {
            wallet_id: "wallet-1".into(),
            coin: "prl".into(),
            destination: "prl1old".into(),
            fee_rate: 2.0,
        };
        assert!(!stats_scope_changed(
            &wallet,
            &AutomationAction::WalletTransfer {
                wallet_id: "wallet-1".into(),
                coin: "prl".into(),
                destination: "prl1new".into(),
                fee_rate: 4.0,
            }
        ));
        assert!(stats_scope_changed(
            &wallet,
            &AutomationAction::WalletTransfer {
                wallet_id: "wallet-2".into(),
                coin: "prl".into(),
                destination: "prl1old".into(),
                fee_rate: 2.0,
            }
        ));

        let withdraw = AutomationAction::ExchangeWithdraw {
            currency: "usdt".into(),
            beneficiary_id: 7,
            blockchain_key: "eth-mainnet".into(),
        };
        assert!(stats_scope_changed(
            &withdraw,
            &AutomationAction::ExchangeWithdraw {
                currency: "usdt".into(),
                beneficiary_id: 7,
                blockchain_key: "trx-mainnet".into(),
            }
        ));
    }

    #[test]
    fn stale_pending_operations_escalate_instead_of_waiting_forever() {
        let stale = AutomationPendingOperation {
            operation_type: "market_sell".into(),
            remote_id: "123".into(),
            submitted_at: "2000-01-01T00:00:00Z".into(),
            asset: None,
            amount: None,
            fee: None,
            quote_asset: None,
            quote_amount: None,
        };
        assert!(pending_is_stale(&stale).unwrap());

        let mut fresh = stale;
        fresh.submitted_at = now();
        assert!(!pending_is_stale(&fresh).unwrap());
    }

    #[test]
    fn malformed_pending_timestamp_requires_manual_review() {
        let pending = AutomationPendingOperation {
            operation_type: "wallet_transfer".into(),
            remote_id: "txid".into(),
            submitted_at: "not-a-timestamp".into(),
            asset: None,
            amount: None,
            fee: None,
            quote_asset: None,
            quote_amount: None,
        };
        assert!(pending_is_stale(&pending).is_err());
    }

    #[test]
    fn known_remote_id_query_errors_preserve_retry_until_timeout() {
        let pending = AutomationPendingOperation {
            operation_type: "market_sell".into(),
            remote_id: "123".into(),
            submitted_at: now(),
            asset: None,
            amount: None,
            fee: None,
            quote_asset: None,
            quote_amount: None,
        };
        assert!(matches!(
            pending_read_error(&pending, false, "network unavailable".into()),
            ProcessError::Transient(_)
        ));
        assert!(matches!(
            pending_read_error(&pending, true, "network unavailable".into()),
            ProcessError::RequiresConfirmation(_)
        ));
    }

    fn uncertain_pending() -> AutomationPendingOperation {
        AutomationPendingOperation {
            operation_type: "market_sell".into(),
            remote_id: String::new(),
            submitted_at: now(),
            asset: Some("PRL".into()),
            amount: Some("1.5".into()),
            fee: None,
            quote_asset: Some("USDT".into()),
            quote_amount: None,
        }
    }

    #[test]
    fn empty_remote_id_cannot_be_enabled_without_resolution() {
        let mut automation = AutomationConfig::default();
        let mut pending_rule = rule(AutomationAmountMode::AllAvailable);
        pending_rule.enabled = false;
        pending_rule.needs_confirmation = true;
        pending_rule.pending_operation = Some(uncertain_pending());
        automation.rules.push(pending_rule);

        assert!(confirm_rule_in_config(&mut automation, "r", true).is_err());
        assert!(!automation.rules[0].enabled);
        assert!(automation.rules[0].pending_operation.is_some());
    }

    #[test]
    fn manual_pending_resolution_clears_the_block_without_fabricating_stats() {
        for completed in [true, false] {
            let mut automation = AutomationConfig::default();
            let mut pending_rule = rule(AutomationAmountMode::AllAvailable);
            pending_rule.enabled = false;
            pending_rule.needs_confirmation = true;
            pending_rule.pending_operation = Some(uncertain_pending());
            automation.rules.push(pending_rule);

            resolve_pending_in_config(&mut automation, "r", completed).unwrap();
            let resolved = &automation.rules[0];
            assert!(resolved.pending_operation.is_none());
            assert!(!resolved.enabled);
            assert!(resolved.needs_confirmation);
            assert_eq!(resolved.stats.success_count, 0);
            assert_eq!(automation.history.len(), 1);
            assert_eq!(
                automation.history[0].level,
                if completed {
                    "confirmed"
                } else {
                    "needs_confirmation"
                }
            );
        }
    }

    #[test]
    fn market_metadata_must_be_complete_and_match_the_rule() {
        let valid = serde_json::json!({
            "market": {
                "id": "prlusdt",
                "base_unit": "prl",
                "quote_unit": "usdt",
                "amount_precision": 4,
                "price_precision": 8,
                "min_amount": "0.1",
                "min_price": "0",
                "max_price": "0",
                "state": "enabled"
            }
        });
        assert_eq!(
            validated_market_metadata(&valid, "prlusdt")
                .unwrap()
                .amount_precision,
            4
        );

        let mut missing_precision = valid.clone();
        missing_precision["market"]
            .as_object_mut()
            .unwrap()
            .remove("amount_precision");
        assert!(validated_market_metadata(&missing_precision, "prlusdt").is_err());

        let mut wrong_market = valid;
        wrong_market["market"]["id"] = serde_json::json!("mdlusdt");
        assert!(validated_market_metadata(&wrong_market, "prlusdt").is_err());
    }

    #[test]
    fn withdrawal_metadata_requires_fee_minimum_and_enabled_currency() {
        let mut currency = pearl_exchange::types::Currency {
            id: "usdt".into(),
            precision: 6,
            blockchain_key: Some("spl-key".into()),
            withdraw_fee: Some(Decimal::ONE),
            withdraw_fee_ratio: Some(Decimal::ZERO),
            min_withdraw_amount: Some(Decimal::from(10)),
            withdrawal_enabled: Some(true),
        };
        assert_eq!(
            validated_withdraw_metadata(&currency, "usdt", "spl-key").unwrap(),
            (Decimal::ONE, Decimal::from(10))
        );

        currency.withdraw_fee = None;
        assert!(validated_withdraw_metadata(&currency, "usdt", "spl-key").is_err());
        currency.withdraw_fee = Some(Decimal::ONE);
        currency.min_withdraw_amount = None;
        assert!(validated_withdraw_metadata(&currency, "usdt", "spl-key").is_err());
        currency.min_withdraw_amount = Some(Decimal::from(10));
        currency.withdrawal_enabled = Some(false);
        assert!(validated_withdraw_metadata(&currency, "usdt", "spl-key").is_err());
        currency.withdrawal_enabled = Some(true);
        currency.blockchain_key = Some("bsc-tokens".into());
        assert!(validated_withdraw_metadata(&currency, "usdt", "spl-key").is_err());
        currency.blockchain_key = Some("spl-key".into());
        currency.withdraw_fee_ratio = Some(Decimal::new(1, 2));
        assert!(validated_withdraw_metadata(&currency, "usdt", "spl-key").is_err());
    }

    #[test]
    fn event_retention_limit_is_applied_per_rule() {
        let mut events = Vec::new();
        for index in 0..4 {
            for rule_id in ["a", "b"] {
                events.push(AutomationEvent {
                    id: format!("{rule_id}-{index}"),
                    rule_id: rule_id.into(),
                    level: "skipped".into(),
                    message: String::new(),
                    created_at: now(),
                    remote_id: None,
                    operation_type: None,
                    asset: None,
                    amount: None,
                    fee: None,
                    quote_asset: None,
                    quote_amount: None,
                });
            }
        }
        trim_events_per_rule(&mut events, 2);
        assert_eq!(events.len(), 4);
        assert_eq!(
            events.iter().filter(|event| event.rule_id == "a").count(),
            2
        );
        assert_eq!(
            events.iter().filter(|event| event.rule_id == "b").count(),
            2
        );
    }

    #[test]
    fn deleted_rule_audit_history_has_a_global_bound() {
        let mut events = (0..5)
            .map(|index| AutomationEvent {
                id: format!("deleted-{index}"),
                rule_id: "deleted".into(),
                level: "confirmed".into(),
                message: String::new(),
                created_at: now(),
                remote_id: None,
                operation_type: None,
                asset: None,
                amount: None,
                fee: None,
                quote_asset: None,
                quote_amount: None,
            })
            .collect::<Vec<_>>();
        let mut active = rule(AutomationAmountMode::AllAvailable);
        active.id = "active".into();
        events.push(AutomationEvent {
            id: "active-event".into(),
            rule_id: active.id.clone(),
            level: "confirmed".into(),
            message: String::new(),
            created_at: now(),
            remote_id: None,
            operation_type: None,
            asset: None,
            amount: None,
            fee: None,
            quote_asset: None,
            quote_amount: None,
        });

        trim_deleted_rule_events(&mut events, &[active], 2);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].id, "deleted-3");
        assert_eq!(events[1].id, "deleted-4");
        assert_eq!(events[2].id, "active-event");
    }
}

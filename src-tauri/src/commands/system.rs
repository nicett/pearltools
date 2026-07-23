use crate::automation;
use pearl_exchange::client::SafeTradeClient;
use pearl_exchange::state::ExchangeState;
use pearl_system::config::AppConfig;
use pearl_system::error::SystemError;
use pearl_system::secrets::{SecretStore, SAFETRADE_API_KEY, SAFETRADE_API_SECRET};
use std::sync::Mutex;
use tauri::{AppHandle, State};

fn restore_secret(
    store: &SecretStore,
    key: &str,
    previous: Option<&str>,
) -> Result<(), SystemError> {
    match previous {
        Some(value) => store.set(key, value),
        None => store.delete(key),
    }
}

fn rollback_safetrade_secrets(
    store: &SecretStore,
    restore_key: bool,
    previous_key: Option<&str>,
    restore_api_secret: bool,
    previous_secret: Option<&str>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    if restore_key {
        if let Err(error) = restore_secret(store, SAFETRADE_API_KEY, previous_key) {
            errors.push(error.to_string());
        }
    }
    if restore_api_secret {
        if let Err(error) = restore_secret(store, SAFETRADE_API_SECRET, previous_secret) {
            errors.push(error.to_string());
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[tauri::command]
pub fn config_load() -> Result<AppConfig, SystemError> {
    AppConfig::load()
}

#[tauri::command]
pub async fn config_save(app: AppHandle, mut config: AppConfig) -> Result<AppConfig, SystemError> {
    automation::with_config_lock(&app, || {
        let current = AppConfig::load().map_err(|error| error.to_string())?;
        // Never let a stale Settings-page snapshot overwrite automation's
        // durable pending-operation journal.
        config = preserve_automation(config, &current);
        config.save().map_err(|error| error.to_string())?;
        Ok(config)
    })
    .await
    .map_err(SystemError::Config)
}

#[tauri::command]
pub async fn settings_apply(
    app: AppHandle,
    exchange: State<'_, ExchangeState>,
    secrets: State<'_, Mutex<SecretStore>>,
    mut config: AppConfig,
    safetrade_api_key: Option<String>,
    safetrade_api_secret: Option<String>,
) -> Result<AppConfig, SystemError> {
    automation::with_config_lock_async(&app, || async move {
        let current = AppConfig::load().map_err(|error| error.to_string())?;
        config = preserve_automation(config, &current);

        let (previous_key, previous_secret, effective_key, effective_secret) = {
            let store = secrets
                .lock()
                .map_err(|_| "secret store lock poisoned".to_string())?;
            let previous_key = store
                .get(SAFETRADE_API_KEY)
                .map_err(|error| error.to_string())?;
            let previous_secret = store
                .get(SAFETRADE_API_SECRET)
                .map_err(|error| error.to_string())?;

            if let Some(value) = safetrade_api_key.as_deref() {
                store
                    .set(SAFETRADE_API_KEY, value)
                    .map_err(|error| error.to_string())?;
            }
            if let Some(value) = safetrade_api_secret.as_deref() {
                if let Err(error) = store.set(SAFETRADE_API_SECRET, value) {
                    if let Err(rollback_error) = rollback_safetrade_secrets(
                        &store,
                        safetrade_api_key.is_some(),
                        previous_key.as_deref(),
                        false,
                        previous_secret.as_deref(),
                    ) {
                        return Err(format!(
                            "{}; API key rollback also failed: {}",
                            error, rollback_error
                        ));
                    }
                    return Err(error.to_string());
                }
            }

            (
                previous_key.clone(),
                previous_secret.clone(),
                safetrade_api_key.clone().or(previous_key),
                safetrade_api_secret.clone().or(previous_secret),
            )
        };

        if let Err(error) = config.save() {
            let store = secrets
                .lock()
                .map_err(|_| "secret store lock poisoned during rollback".to_string())?;
            if let Err(rollback_error) = rollback_safetrade_secrets(
                &store,
                safetrade_api_key.is_some(),
                previous_key.as_deref(),
                safetrade_api_secret.is_some(),
                previous_secret.as_deref(),
            ) {
                return Err(format!(
                    "{}; SafeTrade credential rollback also failed: {}",
                    error, rollback_error
                ));
            }
            return Err(error.to_string());
        }

        let replacement = SafeTradeClient::new(
            effective_key.as_deref(),
            effective_secret.as_deref(),
            &config.exchange.safetrade.rest_url,
        );
        *exchange.client.lock().await = replacement;
        log::info!("[Exchange] settings and REST client applied atomically");
        Ok(config)
    })
    .await
    .map_err(SystemError::Config)
}

fn preserve_automation(mut incoming: AppConfig, current: &AppConfig) -> AppConfig {
    incoming.automation = current.automation.clone();
    incoming
}

#[tauri::command]
pub async fn config_reset(app: AppHandle) -> Result<AppConfig, SystemError> {
    automation::with_config_lock(&app, || {
        let current = AppConfig::load().map_err(|error| error.to_string())?;
        let mut reset = AppConfig::default_config();
        reset.automation = current.automation;
        reset.automation.enabled = false;
        for rule in &mut reset.automation.rules {
            rule.enabled = false;
            rule.needs_confirmation = true;
        }
        reset.save().map_err(|error| error.to_string())?;
        Ok(reset)
    })
    .await
    .map_err(SystemError::Config)
}

#[tauri::command]
pub fn config_path() -> Result<String, SystemError> {
    let path = AppConfig::config_path()?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn config_exists() -> Result<bool, SystemError> {
    let path = AppConfig::config_path()?;
    Ok(path.exists())
}

#[tauri::command]
pub fn secret_set(
    store: State<'_, Mutex<SecretStore>>,
    key: String,
    value: String,
) -> Result<(), SystemError> {
    store.lock().unwrap().set(&key, &value)
}

#[tauri::command]
pub fn secret_get(
    store: State<'_, Mutex<SecretStore>>,
    key: String,
) -> Result<Option<String>, SystemError> {
    store.lock().unwrap().get(&key)
}

#[tauri::command]
pub fn secret_delete(store: State<'_, Mutex<SecretStore>>, key: String) -> Result<(), SystemError> {
    store.lock().unwrap().delete(&key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pearl_system::config::{AutomationAction, AutomationAmountMode, AutomationRule};

    #[test]
    fn stale_settings_snapshot_cannot_overwrite_automation_state() {
        let stale = AppConfig::default_config();
        let mut current = AppConfig::default_config();
        current.automation.enabled = true;
        current.automation.rules.push(AutomationRule {
            id: "rule-1".into(),
            name: "rule".into(),
            enabled: true,
            needs_confirmation: false,
            trigger_amount: "1".into(),
            amount_mode: AutomationAmountMode::AllAvailable,
            max_amount: "1".into(),
            amount_precision: 8,
            action: AutomationAction::MarketSell {
                market: "prlusdt".into(),
            },
            pending_operation: None,
            last_error: None,
            stats: Default::default(),
            updated_at: String::new(),
        });

        let merged = preserve_automation(stale, &current);
        assert!(merged.automation.enabled);
        assert_eq!(merged.automation.rules.len(), 1);
    }
}

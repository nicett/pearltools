use crate::automation;
use pearl_system::config::{AutomationConfig, AutomationRule};
use tauri::AppHandle;

#[tauri::command]
pub fn automation_get() -> Result<AutomationConfig, String> {
    automation::config()
}

#[tauri::command]
pub async fn automation_update_settings(
    app: AppHandle,
    settings: automation::AutomationSettings,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::update_settings(settings)).await
}

#[tauri::command]
pub async fn automation_create_rule(
    app: AppHandle,
    rule: AutomationRule,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::create_rule(rule)).await
}

#[tauri::command]
pub async fn automation_update_rule(
    app: AppHandle,
    rule: AutomationRule,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::update_rule(rule)).await
}

#[tauri::command]
pub async fn automation_delete_rule(
    app: AppHandle,
    rule_id: String,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::delete_rule(&rule_id)).await
}

#[tauri::command]
pub async fn automation_rule_confirm(
    app: AppHandle,
    rule_id: String,
    enabled: bool,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::confirm_rule(&rule_id, enabled)).await
}

#[tauri::command]
pub async fn automation_resolve_pending(
    app: AppHandle,
    rule_id: String,
    completed: bool,
) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, || automation::resolve_pending(&rule_id, completed)).await
}

#[tauri::command]
pub async fn automation_pause_all(app: AppHandle) -> Result<AutomationConfig, String> {
    automation::with_config_lock(&app, automation::pause_all).await
}

#[tauri::command]
pub async fn automation_run_now(app: AppHandle) -> Result<bool, String> {
    automation::tick(&app).await
}

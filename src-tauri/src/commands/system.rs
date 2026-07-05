use pearl_system::config::AppConfig;
use pearl_system::error::SystemError;
use pearl_system::secrets::SecretStore;
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
pub fn config_load() -> Result<AppConfig, SystemError> {
    AppConfig::load()
}

#[tauri::command]
pub fn config_save(config: AppConfig) -> Result<(), SystemError> {
    config.save()
}

#[tauri::command]
pub fn config_reset() -> Result<AppConfig, SystemError> {
    let cfg = AppConfig::default_config();
    cfg.save()?;
    Ok(cfg)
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
pub fn secret_delete(
    store: State<'_, Mutex<SecretStore>>,
    key: String,
) -> Result<(), SystemError> {
    store.lock().unwrap().delete(&key)
}
mod automation;
mod commands;

use log::info;
use pearl_exchange::client::SafeTradeClient;
use pearl_exchange::state::ExchangeState;
use pearl_mining::client::PearlFortuneClient;
use pearl_mining::state::MiningState;
use pearl_system::config::AppConfig;
use pearl_system::secrets::{SecretStore, SAFETRADE_API_KEY, SAFETRADE_API_SECRET};
use pearl_wallet::state::WalletState;
use std::sync::Mutex as StdMutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};
use tokio::sync::Mutex as TokioMutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(10))
                .max_file_size(5_000_000) // 5MB
                .build(),
        )
        .manage(StdMutex::new(SecretStore::new()))
        .manage(automation::AutomationState::default())
        .setup(|app| {
            info!("PearlTools 启动中...");

            let mut config = AppConfig::load().unwrap_or_else(|error| {
                log::error!("配置加载失败，自动化将保持停用：{error}");
                AppConfig::default_config()
            });
            if config.automation.enabled && !config.automation.start_on_launch {
                config.automation.enabled = false;
                config.save().map_err(|error| {
                    std::io::Error::other(format!("无法安全关闭启动自动化：{error}"))
                })?;
            }
            let safetrade_cfg = config.exchange.safetrade.clone();
            let mining_cfg = config.mining.clone();
            let wallet_state = WalletState::from_config(config);
            app.manage(wallet_state);
            info!("钱包模块初始化完成");

            // 交易所状态：从配置读取 SafeTrade 凭据，凭据缺失时为 None（仅公开接口可用）。
            let secrets = SecretStore::new();
            let api_key = secrets.get(SAFETRADE_API_KEY).ok().flatten();
            let api_secret = secrets.get(SAFETRADE_API_SECRET).ok().flatten();
            let has_credentials = api_key.is_some() && api_secret.is_some();
            let client = SafeTradeClient::new(
                api_key.as_deref(),
                api_secret.as_deref(),
                &safetrade_cfg.rest_url,
            );
            let exchange_state = ExchangeState {
                client: TokioMutex::new(client),
                default_market: safetrade_cfg.default_market.clone(),
                ws_public: std::sync::Arc::new(TokioMutex::new(None)),
                ws_private: std::sync::Arc::new(TokioMutex::new(None)),
            };
            app.manage(exchange_state);
            info!(
                "交易所模块初始化完成 (market={}, credentials={})",
                safetrade_cfg.default_market, has_credentials
            );

            // 矿池状态：从配置读取首个 enabled 的池，创建 PearlFortuneClient。
            let pool = mining_cfg
                .pools
                .iter()
                .find(|p| p.enabled)
                .or_else(|| mining_cfg.pools.first());
            if let Some(pool) = pool {
                let client = PearlFortuneClient::new(&pool.base_url);
                let mining_state = MiningState {
                    client: TokioMutex::new(client),
                    base_url: pool.base_url.clone(),
                    poll_interval_sec: pool.poll_interval_sec,
                    polling_task: std::sync::Arc::new(TokioMutex::new(None)),
                };
                app.manage(mining_state);
                info!(
                    "矿池模块初始化完成 (pool={}, interval={}s)",
                    pool.label, pool.poll_interval_sec
                );
            }

            info!("所有模块初始化完成");
            setup_tray(app)?;
            automation::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let should_hide = AppConfig::load()
                    .map(|config| {
                        config.automation.enabled && config.automation.keep_running_in_tray
                    })
                    .unwrap_or(false);
                if should_hide {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    graceful_exit(window.app_handle().clone());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // system commands
            commands::system::config_load,
            commands::system::config_save,
            commands::system::settings_apply,
            commands::system::config_reset,
            commands::system::config_path,
            commands::system::config_exists,
            commands::system::secret_set,
            commands::system::secret_get,
            commands::system::secret_delete,
            // automation commands
            commands::automation::automation_get,
            commands::automation::automation_update_settings,
            commands::automation::automation_create_rule,
            commands::automation::automation_update_rule,
            commands::automation::automation_delete_rule,
            commands::automation::automation_rule_confirm,
            commands::automation::automation_resolve_pending,
            commands::automation::automation_pause_all,
            commands::automation::automation_run_now,
            // wallet commands
            commands::wallet::wallet_list,
            commands::wallet::wallet_list_all,
            commands::wallet::wallet_create,
            commands::wallet::wallet_import,
            commands::wallet::wallet_rescan,
            commands::wallet::wallet_import_key,
            commands::wallet::wallet_switch,
            commands::wallet::wallet_delete,
            commands::wallet::wallet_info,
            commands::wallet::wallet_export,
            commands::wallet::address_list,
            commands::wallet::address_new,
            commands::wallet::address_validate,
            commands::wallet::balance_get,
            commands::wallet::transactions_get,
            commands::wallet::transaction_status,
            commands::wallet::utxos_get,
            commands::wallet::fee_estimate,
            commands::wallet::send_preview,
            commands::wallet::send,
            commands::wallet::broadcast,
            commands::wallet::source_get,
            commands::wallet::source_switch,
            commands::wallet::coin_switch,
            // exchange commands
            commands::exchange::exchange_ticker,
            commands::exchange::exchange_depth,
            commands::exchange::exchange_kline,
            commands::exchange::exchange_trades,
            commands::exchange::exchange_trading_fees,
            commands::exchange::exchange_market,
            commands::exchange::exchange_currency,
            commands::exchange::exchange_balances_spot,
            commands::exchange::exchange_beneficiaries,
            commands::exchange::exchange_deposits_list,
            commands::exchange::exchange_deposit_get,
            commands::exchange::exchange_place_order,
            commands::exchange::exchange_get_order,
            commands::exchange::exchange_cancel_order,
            commands::exchange::exchange_orders_list,
            commands::exchange::exchange_withdraw_create,
            commands::exchange::exchange_withdraws_list,
            commands::exchange::exchange_connect,
            commands::exchange::exchange_disconnect,
            commands::exchange::exchange_ws_start,
            commands::exchange::exchange_ws_stop,
            // mining commands
            commands::mining::pool_connections,
            commands::mining::pool_shares,
            commands::mining::pool_ledger,
            commands::mining::pool_miner_overview,
            commands::mining::pool_summary,
            commands::mining::pool_market_price,
            commands::mining::pool_blocks,
            commands::mining::pool_start_polling,
            commands::mining::pool_stop_polling,
        ])
        .run(tauri::generate_context!())
        .expect("error while running pearltools");
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn graceful_exit(app: tauri::AppHandle) {
    if !automation::begin_shutdown(&app) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        automation::wait_until_idle(&app).await;
        app.exit(0);
    });
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示 PearlTools", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "暂停全部自动化", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 PearlTools", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &quit])?;
    let mut builder = TrayIconBuilder::with_id("automation")
        .menu(&menu)
        .tooltip("PearlTools")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "pause" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = automation::with_config_lock(&app, automation::pause_all).await;
                });
            }
            "quit" => graceful_exit(app.clone()),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

use log::info;
use pearl_wallet::api;
use pearl_wallet::coin::Coin;
use pearl_wallet::error::WalletError;
use pearl_wallet::state::WalletState;
use tauri::State;

// 钱包管理

#[tauri::command]
pub async fn wallet_list(
    state: State<'_, WalletState>,
) -> Result<api::wallet::WalletListResponse, WalletError> {
    api::wallet::list_wallets(&state).await
}

#[tauri::command]
pub async fn wallet_list_all() -> Result<api::wallet::WalletListResponse, WalletError> {
    api::wallet::list_all_wallets().await
}

#[tauri::command]
pub async fn wallet_create(
    state: State<'_, WalletState>,
    name: Option<String>,
    passphrase: Option<String>,
    coin: Option<String>,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    let coin = match coin.as_deref() {
        Some("mdl") => Coin::Mdl,
        _ => Coin::Prl,
    };
    api::wallet::create_wallet(
        &state,
        api::wallet::CreateWalletRequest {
            name,
            passphrase,
            coin,
        },
    )
    .await
}

#[tauri::command]
pub async fn wallet_import(
    state: State<'_, WalletState>,
    mnemonic: String,
    name: Option<String>,
    passphrase: Option<String>,
    coin: Option<String>,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    let coin = match coin.as_deref() {
        Some("mdl") => Coin::Mdl,
        _ => Coin::Prl,
    };
    api::wallet::import_wallet(
        &state,
        api::wallet::ImportWalletRequest {
            mnemonic,
            name,
            passphrase,
            coin,
        },
    )
    .await
}

#[tauri::command]
pub async fn wallet_rescan(
    state: State<'_, WalletState>,
    wallet_id: String,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    api::wallet::rescan_wallet(&state, wallet_id).await
}

#[tauri::command]
pub async fn wallet_import_key(
    state: State<'_, WalletState>,
    private_key: String,
    name: Option<String>,
    coin: Option<String>,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    let coin = match coin.as_deref() {
        Some("mdl") => Coin::Mdl,
        _ => Coin::Prl,
    };
    api::wallet::import_private_key(
        &state,
        api::wallet::ImportPrivateKeyRequest {
            private_key,
            name,
            coin,
        },
    )
    .await
}

#[tauri::command]
pub async fn wallet_switch(
    state: State<'_, WalletState>,
    wallet_id: String,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    api::wallet::switch_wallet(&state, api::wallet::SwitchWalletRequest { wallet_id }).await
}

#[tauri::command]
pub async fn wallet_delete(
    state: State<'_, WalletState>,
    wallet_id: String,
) -> Result<api::wallet::DeleteWalletResponse, WalletError> {
    api::wallet::delete_wallet(&state, api::wallet::DeleteWalletRequest { wallet_id }).await
}

#[tauri::command]
pub async fn wallet_info(
    state: State<'_, WalletState>,
) -> Result<api::wallet::WalletInfoResponse, WalletError> {
    api::wallet::wallet_info(&state).await
}

#[tauri::command]
pub async fn wallet_export(
    state: State<'_, WalletState>,
    wallet_id: String,
) -> Result<api::wallet::ExportWalletResponse, WalletError> {
    api::wallet::export_wallet(&state, wallet_id).await
}

#[tauri::command]
pub async fn balance_get(
    state: State<'_, WalletState>,
) -> Result<api::wallet::BalanceResponse, WalletError> {
    api::wallet::get_balance(&state).await
}

// 地址

#[tauri::command]
pub async fn address_list(
    state: State<'_, WalletState>,
) -> Result<api::address::AddressListResponse, WalletError> {
    api::address::list_addresses(&state).await
}

#[tauri::command]
pub async fn address_new(
    state: State<'_, WalletState>,
    count: Option<u32>,
) -> Result<api::address::AddressResponse, WalletError> {
    api::address::new_address(&state, api::address::NewAddressRequest { count }).await
}

#[tauri::command]
pub fn address_validate(
    state: State<'_, WalletState>,
    address: String,
) -> api::address::ValidateAddressResponse {
    api::address::validate_address(&state, api::address::ValidateAddressQuery { address })
}

// 交易

#[tauri::command]
pub async fn transactions_get(
    state: State<'_, WalletState>,
    count: Option<u32>,
    skip: Option<u32>,
    coin: Option<String>,
) -> Result<api::transaction::TransactionListResponse, WalletError> {
    // coin = None 或未识别 → 用当前 active_coin（保持原行为）
    // coin = Some("prl"|"mdl") → 查指定链（不切换全局状态，用于双链 reconcile）
    match coin.as_deref() {
        Some("mdl") => {
            api::transaction::list_transactions_for_coin(
                &state,
                api::transaction::TransactionQuery { count, skip },
                Coin::Mdl,
            )
            .await
        }
        Some("prl") => {
            api::transaction::list_transactions_for_coin(
                &state,
                api::transaction::TransactionQuery { count, skip },
                Coin::Prl,
            )
            .await
        }
        _ => {
            api::transaction::list_transactions(
                &state,
                api::transaction::TransactionQuery { count, skip },
            )
            .await
        }
    }
}

#[tauri::command]
pub async fn transaction_status(
    state: State<'_, WalletState>,
    txid: String,
    coin: String,
) -> Result<api::transaction::TransactionStatusResponse, WalletError> {
    let coin = match coin.as_str() {
        "prl" => Coin::Prl,
        "mdl" => Coin::Mdl,
        _ => return Err(WalletError::Rpc(format!("Unsupported coin: {coin}"))),
    };
    api::transaction::transaction_status_for_coin(&state, txid, coin).await
}

#[tauri::command]
pub async fn utxos_get(
    state: State<'_, WalletState>,
) -> Result<api::transaction::UtxoListResponse, WalletError> {
    api::transaction::list_utxos(&state).await
}

#[tauri::command]
pub async fn fee_estimate(
    state: State<'_, WalletState>,
) -> Result<api::transaction::FeeEstimateResponse, WalletError> {
    api::transaction::estimate_fee(&state).await
}

#[tauri::command]
pub async fn send_preview(
    state: State<'_, WalletState>,
    to_address: String,
    amount: f64,
    from_index: Option<u32>,
    fee_rate: Option<f64>,
) -> Result<api::transaction::TransactionPreview, WalletError> {
    api::transaction::preview_send(
        &state,
        api::transaction::SendRequest {
            to_address,
            amount,
            from_index,
            fee_rate,
        },
    )
    .await
}

#[tauri::command]
pub async fn send(
    state: State<'_, WalletState>,
    to_address: String,
    amount: f64,
    from_index: Option<u32>,
    fee_rate: Option<f64>,
) -> Result<api::transaction::SendResponse, WalletError> {
    info!("[Wallet] 转账: to={to_address}, amount={amount}, from_index={from_index:?}");
    let result = api::transaction::send(
        &state,
        api::transaction::SendRequest {
            to_address,
            amount,
            from_index,
            fee_rate,
        },
    )
    .await;
    match &result {
        Ok(resp) => info!("[Wallet] 转账成功: txid={}", resp.txid),
        Err(e) => info!("[Wallet] 转账失败: {e}"),
    }
    result
}

#[tauri::command]
pub async fn broadcast(
    state: State<'_, WalletState>,
    tx_hex: String,
) -> Result<api::transaction::BroadcastResponse, WalletError> {
    api::transaction::broadcast(&state, api::transaction::BroadcastRequest { tx_hex }).await
}

// 数据源

#[tauri::command]
pub async fn source_get(
    state: State<'_, WalletState>,
) -> Result<api::source::SourceResponse, WalletError> {
    api::source::get_source(&state).await
}

#[tauri::command]
pub async fn source_switch(
    state: State<'_, WalletState>,
    source_type: String,
) -> Result<api::source::SourceResponse, WalletError> {
    api::source::switch_source(&state, api::source::SwitchSourceRequest { source_type }).await
}

#[tauri::command]
pub async fn coin_switch(
    state: State<'_, WalletState>,
    coin: String,
) -> Result<String, WalletError> {
    let c = match coin.as_str() {
        "mdl" => Coin::Mdl,
        _ => Coin::Prl,
    };
    state
        .switch_coin(c)
        .map_err(|e| WalletError::Internal(anyhow::anyhow!("{}", e)))?;
    Ok(c.symbol().to_lowercase())
}

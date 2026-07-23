use serde::{Deserialize, Serialize};

use crate::coin::Coin;
use crate::datasource::{BlockbookClient, DataSource};
use crate::error::WalletError;
use crate::state::WalletState;
use crate::wallet::key::{
    derive_address, derive_change_address, generate_mnemonic, private_key_to_address,
    wif_to_private_key,
};
use crate::wallet::storage::{
    load_wallets, save_wallets, wallet_write_lock, Secret, WalletFile, WalletStore,
};

#[derive(Deserialize)]
pub struct CreateWalletRequest {
    pub name: Option<String>,
    pub passphrase: Option<String>,
    pub coin: Coin,
}

#[derive(Deserialize)]
pub struct ImportWalletRequest {
    pub mnemonic: String,
    pub name: Option<String>,
    pub passphrase: Option<String>,
    pub coin: Coin,
}

#[derive(Deserialize)]
pub struct ImportPrivateKeyRequest {
    pub private_key: String,
    pub name: Option<String>,
    pub coin: Coin,
}

#[derive(Serialize)]
pub struct WalletInfoResponse {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub coin: Coin,
    pub address_count: u32,
    pub first_address: String,
    pub created_at: String,
    pub is_active: bool,
    pub mnemonic: Option<String>,
    /// False means import succeeded but online address discovery should be retried.
    pub discovery_complete: bool,
}

#[derive(Serialize)]
pub struct WalletListResponse {
    pub wallets: Vec<WalletInfoResponse>,
    pub active_wallet_id: Option<String>,
}

#[derive(Serialize)]
pub struct BalanceResponse {
    /// 已确认余额（satoshis）。1 PRL = 100,000,000 sats。
    pub confirmed: u64,
    /// 未确认余额（satoshis）。
    pub unconfirmed: u64,
    pub synced: bool,
}

fn reject_unsupported_passphrase(passphrase: Option<&str>) -> Result<(), WalletError> {
    if passphrase.is_some_and(|value| !value.is_empty()) {
        return Err(WalletError::InvalidMnemonic(
            "当前版本尚未支持 BIP-39 密码短语，请留空后重试".to_string(),
        ));
    }
    Ok(())
}

fn get_wallet_address(wallet: &WalletFile) -> String {
    let coin = wallet.coin;
    match &wallet.secret {
        Secret::Wif(wif) => {
            if let Ok(privkey) = wif_to_private_key(wif) {
                if let Ok(address) = private_key_to_address(&privkey, coin) {
                    return address;
                }
            }
        }
        Secret::Mnemonic(m) => {
            if let Ok(address) = derive_address(m, coin, 0) {
                return address;
            }
        }
    }
    "error".to_string()
}

fn wallet_kind(wallet: &WalletFile) -> &'static str {
    match &wallet.secret {
        Secret::Mnemonic(_) => "mnemonic",
        Secret::Wif(_) => "wif",
    }
}

fn address_exists(store: &WalletStore, address: &str) -> bool {
    store.wallets.iter().any(|w| {
        let w_addr = get_wallet_address(w);
        w_addr == address
    })
}

const RECOVERY_GAP_LIMIT: u32 = 20;
const RECOVERY_MAX_ADDRESSES: u32 = 1_000;

async fn discover_chain(
    source: &DataSource,
    mnemonic: &str,
    coin: Coin,
    change: bool,
) -> (u32, bool) {
    let mut consecutive_unused = 0;
    let mut last_used = None;
    for index in 0..RECOVERY_MAX_ADDRESSES {
        let address = if change {
            derive_change_address(mnemonic, coin, index)
        } else {
            derive_address(mnemonic, coin, index)
        };
        let Ok(address) = address else {
            return (last_used.map_or(0, |used| used + 1), false);
        };
        let info = match source.get_address_info(&address).await {
            Ok(info) => info,
            Err(_) => return (last_used.map_or(0, |used| used + 1), false),
        };
        if info.tx_count > 0 {
            last_used = Some(index);
            consecutive_unused = 0;
        } else {
            consecutive_unused += 1;
            if consecutive_unused >= RECOVERY_GAP_LIMIT {
                return (last_used.map_or(0, |used| used + 1), true);
            }
        }
    }
    (last_used.map_or(0, |used| used + 1), false)
}

async fn discover_mnemonic_addresses(
    state: &WalletState,
    mnemonic: &str,
    coin: Coin,
) -> (u32, u32, bool) {
    if tokio::runtime::Handle::try_current().is_err() {
        return (1, 0, false);
    }
    let base_url = {
        let config = state.config.lock().unwrap();
        match coin {
            Coin::Prl => config.blockbook.mainnet_url.clone(),
            Coin::Mdl => config.mdl.blockbook.mainnet_url.clone(),
        }
    };
    if base_url.trim().is_empty() {
        return (1, 0, false);
    }

    let source = DataSource::Blockbook(BlockbookClient::new(&base_url));
    let (external, internal) = tokio::join!(
        discover_chain(&source, mnemonic, coin, false),
        discover_chain(&source, mnemonic, coin, true),
    );
    (external.0.max(1), internal.0, external.1 && internal.1)
}

fn get_active_wallet(store: &WalletStore) -> Option<&WalletFile> {
    store
        .active_wallet_id
        .as_ref()
        .and_then(|id| store.wallets.iter().find(|w| &w.id == id))
}

/// 按当前全局币种定位要使用的钱包：
/// 先过滤出 `coin == state.active_coin` 的钱包，再在其中找 `active_wallet_id`
/// 匹配的；若匹配不上（例如用户在 PRL 模式激活了 PRL 钱包后切到 MDL，
/// active_wallet_id 仍指向 PRL）就退回到该币种的第一个钱包。
///
/// 关键不变式：`store.active_wallet_id` 是持久状态，coin_switch 不改它；
/// 当前币种下若一个钱包都没有，返 None 由调用方提示用户创建/导入。
pub(crate) fn select_wallet_for_coin<'a>(
    state: &WalletState,
    store: &'a WalletStore,
) -> Option<&'a WalletFile> {
    let active_coin = *state.active_coin.lock().unwrap();
    let matching: Vec<&WalletFile> = store
        .wallets
        .iter()
        .filter(|w| w.coin == active_coin)
        .collect();
    if matching.is_empty() {
        return None;
    }
    if let Some(id) = store.active_wallet_id.as_ref() {
        if let Some(w) = matching.iter().find(|w| &w.id == id) {
            return Some(*w);
        }
    }
    Some(matching[0])
}

pub async fn list_wallets(state: &WalletState) -> Result<WalletListResponse, WalletError> {
    let active_coin = *state.active_coin.lock().unwrap();
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;

    let wallets: Vec<WalletInfoResponse> = store
        .wallets
        .iter()
        .filter(|w| w.coin == active_coin)
        .map(|w| {
            let first_address = get_wallet_address(w);
            WalletInfoResponse {
                id: w.id.clone(),
                name: w.name.clone(),
                kind: wallet_kind(w).to_string(),
                coin: w.coin,
                address_count: w.address_count,
                first_address,
                created_at: w.created_at.clone(),
                is_active: store.active_wallet_id.as_ref() == Some(&w.id),
                mnemonic: None,
                discovery_complete: w.discovery_complete,
            }
        })
        .collect();

    let active_id = store.active_wallet_id.as_ref().and_then(|id| {
        store
            .wallets
            .iter()
            .find(|w| &w.id == id)
            .filter(|w| w.coin == active_coin)
            .map(|w| w.id.clone())
    });

    Ok(WalletListResponse {
        wallets,
        active_wallet_id: active_id,
    })
}

/// Lists every wallet without depending on the front-end's active coin. This
/// is used by automation rule configuration, which must not switch the UI.
pub async fn list_all_wallets() -> Result<WalletListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {e}")))?;
    let wallets = store
        .wallets
        .iter()
        .map(|wallet| WalletInfoResponse {
            id: wallet.id.clone(),
            name: wallet.name.clone(),
            kind: wallet_kind(wallet).to_string(),
            coin: wallet.coin,
            address_count: wallet.address_count,
            first_address: get_wallet_address(wallet),
            created_at: wallet.created_at.clone(),
            is_active: store.active_wallet_id.as_ref() == Some(&wallet.id),
            mnemonic: None,
            discovery_complete: wallet.discovery_complete,
        })
        .collect();
    Ok(WalletListResponse {
        wallets,
        active_wallet_id: store.active_wallet_id,
    })
}

pub async fn create_wallet(
    _state: &WalletState,
    req: CreateWalletRequest,
) -> Result<WalletInfoResponse, WalletError> {
    reject_unsupported_passphrase(req.passphrase.as_deref())?;
    let _write_guard = wallet_write_lock();
    let path = crate::wallet::storage::wallet_path();
    let mut store = if path.exists() {
        load_wallets(None).map_err(|e| anyhow::anyhow!("Failed to load wallets: {}", e))?
    } else {
        WalletStore::default()
    };

    let mnemonic = generate_mnemonic();
    let name = req
        .name
        .unwrap_or_else(|| format!("Wallet {}", store.wallets.len() + 1));
    let wallet = WalletFile::from_mnemonic(mnemonic.clone(), req.coin, name);

    let first_address = derive_address(&mnemonic, req.coin, 0)
        .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;

    let is_first = store.wallets.is_empty();
    let wallet_id = wallet.id.clone();
    let wallet_name = wallet.name.clone();
    let wallet_created_at = wallet.created_at.clone();
    let wallet_active = is_first || store.active_wallet_id.is_none();

    store.wallets.push(wallet);

    if wallet_active {
        store.active_wallet_id = Some(wallet_id.clone());
    }

    let active_id = store.active_wallet_id.clone();
    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    Ok(WalletInfoResponse {
        id: wallet_id.clone(),
        name: wallet_name,
        kind: "mnemonic".to_string(),
        coin: req.coin,
        address_count: 1,
        first_address,
        created_at: wallet_created_at,
        is_active: active_id.as_ref() == Some(&wallet_id),
        mnemonic: Some(mnemonic),
        discovery_complete: true,
    })
}

pub async fn import_wallet(
    state: &WalletState,
    req: ImportWalletRequest,
) -> Result<WalletInfoResponse, WalletError> {
    reject_unsupported_passphrase(req.passphrase.as_deref())?;
    let first_address = derive_address(&req.mnemonic, req.coin, 0)
        .map_err(|e| WalletError::InvalidMnemonic(format!("Invalid mnemonic: {}", e)))?;
    let (address_count, next_change_index, discovery_complete) =
        discover_mnemonic_addresses(state, &req.mnemonic, req.coin).await;

    let _write_guard = wallet_write_lock();
    let path = crate::wallet::storage::wallet_path();
    let mut store = if path.exists() {
        load_wallets(None).map_err(|e| anyhow::anyhow!("Failed to load wallets: {}", e))?
    } else {
        WalletStore::default()
    };

    if address_exists(&store, &first_address) {
        return Err(WalletError::InvalidMnemonic(
            "Wallet with this address already exists".to_string(),
        ));
    }

    let name = req
        .name
        .unwrap_or_else(|| format!("Wallet {}", store.wallets.len() + 1));
    let mut wallet = WalletFile::from_mnemonic(req.mnemonic, req.coin, name);
    wallet.address_count = address_count;
    wallet.next_change_index = next_change_index;
    wallet.discovery_complete = discovery_complete;

    let is_first = store.wallets.is_empty();
    let wallet_id = wallet.id.clone();
    let wallet_name = wallet.name.clone();
    let wallet_created_at = wallet.created_at.clone();
    let wallet_active = is_first || store.active_wallet_id.is_none();

    store.wallets.push(wallet);

    if wallet_active {
        store.active_wallet_id = Some(wallet_id.clone());
    }

    let active_id = store.active_wallet_id.clone();
    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    Ok(WalletInfoResponse {
        id: wallet_id.clone(),
        name: wallet_name,
        kind: "mnemonic".to_string(),
        coin: req.coin,
        address_count,
        first_address,
        created_at: wallet_created_at,
        is_active: active_id.as_ref() == Some(&wallet_id),
        mnemonic: None,
        discovery_complete,
    })
}

pub async fn rescan_wallet(
    state: &WalletState,
    wallet_id: String,
) -> Result<WalletInfoResponse, WalletError> {
    let wallet = load_wallets(None)
        .map_err(|error| WalletError::NotFound(format!("Failed to load wallets: {error}")))?
        .wallets
        .into_iter()
        .find(|wallet| wallet.id == wallet_id)
        .ok_or_else(|| WalletError::NotFound(wallet_id.clone()))?;
    let mnemonic = match &wallet.secret {
        Secret::Mnemonic(mnemonic) => mnemonic.clone(),
        Secret::Wif(_) => {
            return Err(WalletError::InvalidMnemonic(
                "WIF wallets contain only one address and cannot be rescanned".to_string(),
            ));
        }
    };
    let (address_count, next_change_index, discovery_complete) =
        discover_mnemonic_addresses(state, &mnemonic, wallet.coin).await;

    let _write_guard = wallet_write_lock();
    let mut store = load_wallets(None)
        .map_err(|error| WalletError::NotFound(format!("Failed to load wallets: {error}")))?;
    let wallet = store
        .wallets
        .iter_mut()
        .find(|wallet| wallet.id == wallet_id)
        .ok_or_else(|| WalletError::NotFound(wallet_id.clone()))?;
    wallet.address_count = wallet.address_count.max(address_count);
    wallet.next_change_index = wallet.next_change_index.max(next_change_index);
    wallet.discovery_complete = discovery_complete;
    let response = WalletInfoResponse {
        id: wallet.id.clone(),
        name: wallet.name.clone(),
        kind: wallet_kind(wallet).to_string(),
        coin: wallet.coin,
        address_count: wallet.address_count,
        first_address: get_wallet_address(wallet),
        created_at: wallet.created_at.clone(),
        is_active: store.active_wallet_id.as_ref() == Some(&wallet.id),
        mnemonic: None,
        discovery_complete,
    };
    save_wallets(&store, None)
        .map_err(|error| anyhow::anyhow!("Failed to save wallet: {error}"))?;
    Ok(response)
}

pub async fn import_private_key(
    _state: &WalletState,
    req: ImportPrivateKeyRequest,
) -> Result<WalletInfoResponse, WalletError> {
    let _write_guard = wallet_write_lock();
    let path = crate::wallet::storage::wallet_path();
    let mut store = if path.exists() {
        load_wallets(None).map_err(|e| anyhow::anyhow!("Failed to load wallets: {}", e))?
    } else {
        WalletStore::default()
    };

    let privkey = wif_to_private_key(&req.private_key)
        .map_err(|e| WalletError::InvalidMnemonic(format!("Invalid private key: {}", e)))?;

    let first_address = private_key_to_address(&privkey, req.coin)
        .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;

    if address_exists(&store, &first_address) {
        return Err(WalletError::InvalidMnemonic(
            "Wallet with this address already exists".to_string(),
        ));
    }

    let name = req
        .name
        .unwrap_or_else(|| format!("Wallet {}", store.wallets.len() + 1));
    let wallet = WalletFile::from_wif(req.private_key, req.coin, name);

    let is_first = store.wallets.is_empty();
    let wallet_id = wallet.id.clone();
    let wallet_name = wallet.name.clone();
    let wallet_created_at = wallet.created_at.clone();
    let wallet_active = is_first || store.active_wallet_id.is_none();

    store.wallets.push(wallet);

    if wallet_active {
        store.active_wallet_id = Some(wallet_id.clone());
    }

    let active_id = store.active_wallet_id.clone();
    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    Ok(WalletInfoResponse {
        id: wallet_id.clone(),
        name: wallet_name,
        kind: "wif".to_string(),
        coin: req.coin,
        address_count: 1,
        first_address,
        created_at: wallet_created_at,
        is_active: active_id.as_ref() == Some(&wallet_id),
        mnemonic: None,
        discovery_complete: true,
    })
}

#[derive(Deserialize)]
pub struct SwitchWalletRequest {
    pub wallet_id: String,
}

pub async fn switch_wallet(
    state: &WalletState,
    req: SwitchWalletRequest,
) -> Result<WalletInfoResponse, WalletError> {
    let _write_guard = wallet_write_lock();
    let mut store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;

    let wallet = store
        .wallets
        .iter()
        .find(|w| w.id == req.wallet_id)
        .ok_or_else(|| WalletError::NotFound(req.wallet_id.clone()))?
        .clone();

    // 跨币种切换时同步切全局 active_coin，保证 list/balance/tx 视图一致
    if wallet.coin != *state.active_coin.lock().unwrap() {
        state
            .switch_coin(wallet.coin)
            .map_err(|e| WalletError::Internal(anyhow::anyhow!("{}", e)))?;
    }

    let first_address = get_wallet_address(&wallet);
    let kind = wallet_kind(&wallet).to_string();
    let discovery_complete = wallet.discovery_complete;

    store.active_wallet_id = Some(req.wallet_id.clone());

    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    Ok(WalletInfoResponse {
        id: req.wallet_id,
        name: wallet.name,
        kind,
        coin: wallet.coin,
        address_count: wallet.address_count,
        first_address,
        created_at: wallet.created_at,
        is_active: true,
        mnemonic: None,
        discovery_complete,
    })
}

#[derive(Deserialize)]
pub struct DeleteWalletRequest {
    pub wallet_id: String,
}

#[derive(Serialize)]
pub struct DeleteWalletResponse {
    pub success: bool,
    pub message: String,
}

pub async fn delete_wallet(
    _state: &WalletState,
    req: DeleteWalletRequest,
) -> Result<DeleteWalletResponse, WalletError> {
    let _write_guard = wallet_write_lock();
    let mut store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;

    let wallet_index = store
        .wallets
        .iter()
        .position(|w| w.id == req.wallet_id)
        .ok_or_else(|| WalletError::NotFound(req.wallet_id.clone()))?;

    store.wallets.remove(wallet_index);

    if store.active_wallet_id.as_ref() == Some(&req.wallet_id) {
        store.active_wallet_id = store.wallets.first().map(|w| w.id.clone());
    }

    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    Ok(DeleteWalletResponse {
        success: true,
        message: "Wallet deleted successfully".to_string(),
    })
}

pub async fn wallet_info(state: &WalletState) -> Result<WalletInfoResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;

    let wallet = select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let first_address = get_wallet_address(wallet);

    Ok(WalletInfoResponse {
        id: wallet.id.clone(),
        name: wallet.name.clone(),
        kind: wallet_kind(wallet).to_string(),
        coin: wallet.coin,
        address_count: wallet.address_count,
        first_address,
        created_at: wallet.created_at.clone(),
        is_active: true,
        mnemonic: None,
        discovery_complete: wallet.discovery_complete,
    })
}

#[derive(Serialize)]
pub struct ExportWalletResponse {
    pub kind: String,
    pub value: String,
    pub name: String,
}

pub async fn export_wallet(
    _state: &WalletState,
    wallet_id: String,
) -> Result<ExportWalletResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;

    let wallet = store
        .wallets
        .iter()
        .find(|w| w.id == wallet_id)
        .ok_or_else(|| WalletError::NotFound(wallet_id.clone()))?;

    let (kind, value) = match &wallet.secret {
        Secret::Mnemonic(m) => ("mnemonic", m.clone()),
        Secret::Wif(w) => ("wif", w.clone()),
    };

    Ok(ExportWalletResponse {
        kind: kind.into(),
        value,
        name: wallet.name.clone(),
    })
}

pub async fn get_balance(state: &WalletState) -> Result<BalanceResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;
    let coin = wallet.coin;

    let source = state.data_source.lock().unwrap().clone();

    let mut total_balance = 0u64;
    let mut total_unconfirmed = 0u64;

    match &wallet.secret {
        Secret::Wif(wif) => {
            let privkey = wif_to_private_key(wif)
                .map_err(|error| WalletError::Internal(anyhow::anyhow!("Invalid WIF: {error}")))?;
            let address = private_key_to_address(&privkey, coin).map_err(|error| {
                WalletError::Internal(anyhow::anyhow!("Failed to derive address: {error}"))
            })?;
            let info = source.get_address_info(&address).await.map_err(|error| {
                WalletError::Rpc(format!("Failed to get balance for {address}: {error}"))
            })?;
            total_balance += info.balance;
            total_unconfirmed += info.unconfirmed_balance;
        }
        Secret::Mnemonic(mnemonic) => {
            // 外部链（收款地址）+ 内部链（找零地址）都要查询
            for i in 0..wallet.address_count {
                let address = derive_address(mnemonic, coin, i).map_err(|error| {
                    WalletError::Internal(anyhow::anyhow!("Failed to derive address {i}: {error}"))
                })?;
                let info = source.get_address_info(&address).await.map_err(|error| {
                    WalletError::Rpc(format!("Failed to get balance for {address}: {error}"))
                })?;
                total_balance += info.balance;
                total_unconfirmed += info.unconfirmed_balance;
            }

            for i in 0..wallet.next_change_index.max(1) {
                let change_addr = derive_change_address(mnemonic, coin, i).map_err(|error| {
                    WalletError::Internal(anyhow::anyhow!(
                        "Failed to derive change address {i}: {error}"
                    ))
                })?;
                let info = source
                    .get_address_info(&change_addr)
                    .await
                    .map_err(|error| {
                        WalletError::Rpc(format!(
                            "Failed to get balance for {change_addr}: {error}"
                        ))
                    })?;
                total_balance += info.balance;
                total_unconfirmed += info.unconfirmed_balance;
            }
        }
    }

    Ok(BalanceResponse {
        confirmed: total_balance,
        unconfirmed: total_unconfirmed,
        synced: true,
    })
}

#[cfg(test)]
mod tests {
    use super::reject_unsupported_passphrase;

    #[test]
    fn rejects_non_empty_bip39_passphrase() {
        assert!(reject_unsupported_passphrase(Some("secret")).is_err());
        assert!(reject_unsupported_passphrase(Some("")).is_ok());
        assert!(reject_unsupported_passphrase(None).is_ok());
    }
}

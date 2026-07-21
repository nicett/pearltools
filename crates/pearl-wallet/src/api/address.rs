use serde::{Deserialize, Serialize};

use crate::error::WalletError;
use crate::state::WalletState;
use crate::wallet::key::{
    derive_address, private_key_to_address, verify_address, wif_to_private_key,
};
use crate::wallet::storage::{load_wallets, save_wallets, wallet_write_lock, Secret, WalletFile};

#[derive(Serialize)]
pub struct AddressResponse {
    pub index: u32,
    pub address: String,
}

#[derive(Serialize)]
pub struct AddressListResponse {
    pub addresses: Vec<AddressResponse>,
    pub total: u32,
}

#[derive(Deserialize)]
pub struct NewAddressRequest {
    pub count: Option<u32>,
}

fn get_wallet_address(wallet: &WalletFile, index: u32) -> Result<String, WalletError> {
    let coin = wallet.coin;
    match &wallet.secret {
        Secret::Wif(wif) => {
            let privkey = wif_to_private_key(wif)
                .map_err(|e| WalletError::Internal(anyhow::anyhow!("Invalid WIF: {}", e)))?;
            private_key_to_address(&privkey, coin).map_err(|e| {
                WalletError::Internal(anyhow::anyhow!("Failed to derive address: {}", e))
            })
        }
        Secret::Mnemonic(mnemonic) => derive_address(mnemonic, coin, index)
            .map_err(|e| WalletError::Internal(anyhow::anyhow!("Failed to derive address: {}", e))),
    }
}

pub async fn list_addresses(state: &WalletState) -> Result<AddressListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let mut addresses = Vec::new();

    if wallet.secret.is_wif() {
        let addr = get_wallet_address(wallet, 0)?;
        addresses.push(AddressResponse {
            index: 0,
            address: addr,
        });
    } else {
        for i in 0..wallet.address_count {
            let addr = get_wallet_address(wallet, i)?;
            addresses.push(AddressResponse {
                index: i,
                address: addr,
            });
        }
    }

    Ok(AddressListResponse {
        total: addresses.len() as u32,
        addresses,
    })
}

pub async fn new_address(
    state: &WalletState,
    req: NewAddressRequest,
) -> Result<AddressResponse, WalletError> {
    let _write_guard = wallet_write_lock();
    let mut store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let active_id = crate::api::wallet::select_wallet_for_coin(state, &store)
        .map(|w| w.id.clone())
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let wallet = store
        .wallets
        .iter_mut()
        .find(|w| w.id == active_id)
        .ok_or_else(|| WalletError::NotFound(active_id.clone()))?;

    let mnemonic = match &wallet.secret {
        Secret::Wif(_) => {
            return Err(WalletError::Internal(anyhow::anyhow!(
                "Cannot generate new addresses for WIF wallets"
            )));
        }
        Secret::Mnemonic(m) => m.clone(),
    };

    let count = req.count.unwrap_or(1);
    if count == 0 || count > 100 {
        return Err(WalletError::Internal(anyhow::anyhow!(
            "Address count must be between 1 and 100"
        )));
    }
    let new_index = wallet.address_count;
    let coin = wallet.coin;

    wallet.address_count = wallet
        .address_count
        .checked_add(count)
        .ok_or_else(|| WalletError::Internal(anyhow::anyhow!("Address index overflow")))?;

    save_wallets(&store, None).map_err(|e| anyhow::anyhow!("Failed to save wallet: {}", e))?;

    let addr = derive_address(&mnemonic, coin, new_index)
        .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;

    Ok(AddressResponse {
        index: new_index,
        address: addr,
    })
}

#[derive(Deserialize)]
pub struct ValidateAddressQuery {
    pub address: String,
}

#[derive(Serialize)]
pub struct ValidateAddressResponse {
    pub valid: bool,
}

/// 校验地址：按当前 active_coin。
pub fn validate_address(state: &WalletState, q: ValidateAddressQuery) -> ValidateAddressResponse {
    let coin = *state.active_coin.lock().unwrap();
    ValidateAddressResponse {
        valid: verify_address(coin, &q.address),
    }
}

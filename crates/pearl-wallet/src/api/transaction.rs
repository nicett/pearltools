use serde::{Deserialize, Serialize};

use crate::coin::Coin;
use crate::datasource::{BlockbookClient, DataSource};
use crate::error::WalletError;
use crate::state::WalletState;
use crate::wallet::key::{
    derive_address, derive_change_address, private_key_to_address, wif_to_private_key,
};
use crate::wallet::signer::{
    build_and_sign_transaction, from_atoms, to_atoms, Utxo,
};
use crate::wallet::storage::{load_wallets, Secret, WalletFile};

/// 最低输出金额，低于此值节点拒绝广播（Taproot 输出标准 dust 阈值）
const DUST_LIMIT_SATS: u64 = 546;

/// (address, derivation_index, change). For WIF wallets returns a single entry with
/// derivation_index=None semantically — the signer ignores it.
struct WalletAddress {
    address: String,
    derivation_index: Option<u32>,
    change: u32,
}

fn wallet_addresses(wallet: &WalletFile) -> Result<Vec<WalletAddress>, WalletError> {
    let coin = wallet.coin;
    match &wallet.secret {
        Secret::Wif(wif) => {
            let privkey = wif_to_private_key(wif)
                .map_err(|e| anyhow::anyhow!("Invalid WIF: {}", e))?;
            let address = private_key_to_address(&privkey, coin)
                .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
            Ok(vec![WalletAddress { address, derivation_index: None, change: 0 }])
        }
        Secret::Mnemonic(mnemonic) => {
            let mut all = Vec::with_capacity((wallet.address_count as usize) * 2);
            // 外部链（收款地址）
            for i in 0..wallet.address_count {
                let address = derive_address(mnemonic, coin, i)
                    .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
                all.push(WalletAddress { address, derivation_index: Some(i), change: 0 });
            }
            // 内部链（找零地址）— UTXO 收集时需要，余额查询要算上
            for i in 0..wallet.address_count {
                let address = derive_change_address(mnemonic, coin, i)
                    .map_err(|e| anyhow::anyhow!("Failed to derive change address: {}", e))?;
                all.push(WalletAddress { address, derivation_index: Some(i), change: 1 });
            }
            Ok(all)
        }
    }
}

/// Compute the change destination for the given wallet. For mnemonic wallets
/// this lives on the BIP-86 internal chain (`m/86'/c'/0'/1/0`), preserving the
/// privacy property that external receive addresses are not reused for change.
/// WIF wallets only have one key, so change has to come back to that address.
fn change_address_for(wallet: &WalletFile, fallback: &str) -> Result<String, WalletError> {
    match &wallet.secret {
        Secret::Wif(_) => Ok(fallback.to_string()),
        Secret::Mnemonic(mnemonic) => derive_change_address(mnemonic, wallet.coin, 0)
            .map_err(|e| WalletError::Internal(anyhow::anyhow!("Failed to derive change address: {}", e))),
    }
}

/// Collect UTXOs across every address in the wallet, tagging each with the
/// derivation index needed to sign it. Returns `(utxos, primary_address)`.
async fn collect_wallet_utxos(
    source: &DataSource,
    wallet: &WalletFile,
) -> Result<(Vec<Utxo>, String), WalletError> {
    let addresses = wallet_addresses(wallet)?;
    if addresses.is_empty() {
        return Err(WalletError::NotFound("wallet has no addresses".to_string()));
    }
    // primary 用首个外部链地址（change=0）作为 fallback 找零，匹配旧行为
    let primary = addresses
        .iter()
        .find(|a| a.change == 0)
        .map(|a| a.address.clone())
        .unwrap_or_else(|| addresses[0].address.clone());

    let mut all = Vec::new();
    for a in &addresses {
        let utxo_infos = source.get_utxos(&a.address).await
            .map_err(|e| WalletError::Rpc(format!("Failed to get UTXOs for {}: {}", a.address, e)))?;
        for u in utxo_infos {
            all.push(Utxo {
                txid: u.txid,
                vout: u.vout,
                amount: u.amount,
                address: a.address.clone(),
                confirmations: u.confirmations,
                derivation_index: a.derivation_index,
                change: a.change,
            });
        }
    }
    Ok((all, primary))
}

#[derive(Deserialize)]
pub struct TransactionQuery {
    pub count: Option<u32>,
    pub skip: Option<u32>,
}

#[derive(Serialize)]
pub struct TransactionResponse {
    pub txid: String,
    pub amount: f64,
    pub fee: f64,
    pub confirmations: u32,
    pub time: u64,
    pub address: String,
    pub category: String,
}

#[derive(Serialize)]
pub struct TransactionListResponse {
    pub transactions: Vec<TransactionResponse>,
}

#[derive(Serialize)]
pub struct TransactionStatusResponse {
    pub txid: String,
    pub confirmations: u32,
}

#[derive(Deserialize)]
pub struct SendRequest {
    pub to_address: String,
    pub amount: f64,
    pub from_index: Option<u32>,
    /// Fee rate in sats/vbyte. Defaults to 2 sat/vb if absent.
    pub fee_rate: Option<f64>,
}

#[derive(Serialize)]
pub struct SendResponse {
    pub txid: String,
    pub tx_hex: String,
    pub inputs: usize,
    pub outputs: usize,
    pub total_input: f64,
    pub total_output: f64,
    pub fee: f64,
}

#[derive(Serialize)]
pub struct TransactionPreview {
    pub to_address: String,
    pub amount: f64,
    pub fee: f64,
    pub total_input: f64,
    pub total_output: f64,
    pub inputs: usize,
    pub outputs: usize,
    pub tx_hex: String,
}

#[derive(Deserialize)]
pub struct BroadcastRequest {
    pub tx_hex: String,
}

#[derive(Serialize)]
pub struct BroadcastResponse {
    pub txid: String,
}

#[derive(Serialize)]
pub struct UtxoResponse {
    pub txid: String,
    pub vout: u32,
    pub amount: f64,
    pub address: String,
    pub confirmations: u32,
}

#[derive(Serialize)]
pub struct UtxoListResponse {
    pub utxos: Vec<UtxoResponse>,
    pub total: f64,
}

#[derive(Serialize)]
pub struct FeeTier {
    pub name: String,
    pub fee_rate: f64,
    pub estimated_blocks: u32,
    pub estimated_minutes: u32,
}

#[derive(Serialize)]
pub struct FeeEstimateResponse {
    pub low: FeeTier,
    pub medium: FeeTier,
    pub high: FeeTier,
}

pub async fn list_transactions(
    state: &WalletState,
    query: TransactionQuery,
) -> Result<TransactionListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;
    let source = state.data_source.lock().unwrap().clone();
    fetch_transactions(wallet, &source, &query).await
}

/// 按指定 coin 查询交易列表（不切换全局 active_coin / data_source）。
///
/// 用于双链 reconcile：前端切到 PRL 时也能查 MDL 链的交易以清除 MDL pending。
/// 临时构建指定 coin 的 BlockbookClient，查询后丢弃，不影响全局状态。
pub async fn list_transactions_for_coin(
    state: &WalletState,
    query: TransactionQuery,
    coin: Coin,
) -> Result<TransactionListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = store
        .wallets
        .iter()
        .find(|w| w.coin == coin)
        .ok_or_else(|| WalletError::NotFound(format!("{} 钱包不存在", coin.symbol())))?;

    // 构建指定 coin 的临时数据源（从 config 读取对应 blockbook URL）。
    // 用独立块限定 MutexGuard 生命周期，避免其跨 .await 点导致 Future 非 Send。
    let base_url = {
        let cfg = state.config.lock().unwrap();
        match coin {
            Coin::Prl => cfg.blockbook.mainnet_url.clone(),
            Coin::Mdl => cfg.mdl.blockbook.mainnet_url.clone(),
        }
    };
    let source = std::sync::Arc::new(DataSource::Blockbook(BlockbookClient::new(&base_url)));
    fetch_transactions(wallet, &source, &query).await
}

fn validate_txid(txid: &str) -> Result<(), WalletError> {
    if txid.len() == 64 && txid.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(WalletError::Rpc("Invalid transaction id".to_string()))
    }
}

fn parse_confirmations(data: &serde_json::Value) -> Result<u32, WalletError> {
    let value = data
        .get("confirmations")
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse::<u64>().ok()))
        })
        .ok_or_else(|| WalletError::Rpc("Transaction response has no confirmations".to_string()))?;

    u32::try_from(value)
        .map_err(|_| WalletError::Rpc("Transaction confirmation count is too large".to_string()))
}

/// Query one transaction without changing the process-wide active coin.
///
/// Pending reservations are fail-closed: any lookup or parsing error is
/// returned to the frontend, which keeps the reservation instead of making
/// possibly-spent funds available again.
pub async fn transaction_status_for_coin(
    state: &WalletState,
    txid: String,
    coin: Coin,
) -> Result<TransactionStatusResponse, WalletError> {
    validate_txid(&txid)?;
    let base_url = {
        let config = state.config.lock().unwrap();
        match coin {
            Coin::Prl => config.blockbook.mainnet_url.clone(),
            Coin::Mdl => config.mdl.blockbook.mainnet_url.clone(),
        }
    };
    if base_url.trim().is_empty() {
        return Err(WalletError::NodeNotConnected(format!(
            "{} Blockbook URL is not configured",
            coin.symbol()
        )));
    }

    let source = DataSource::Blockbook(BlockbookClient::new(&base_url));
    let data = source
        .get_json(&format!("/api/v1/tx/{txid}"))
        .await
        .map_err(|error| WalletError::Rpc(format!("Failed to get transaction status: {error}")))?;
    let confirmations = parse_confirmations(&data)?;

    Ok(TransactionStatusResponse { txid, confirmations })
}

/// 交易查询核心逻辑（与 coin/data_source 解耦，由调用方提供钱包和数据源）。
async fn fetch_transactions(
    wallet: &WalletFile,
    source: &std::sync::Arc<DataSource>,
    query: &TransactionQuery,
) -> Result<TransactionListResponse, WalletError> {
    let coin = wallet.coin;
    let mut our_addresses: std::collections::HashSet<String> = std::collections::HashSet::new();
    match &wallet.secret {
        Secret::Wif(wif) => {
            let privkey = wif_to_private_key(wif)
                .map_err(|e| anyhow::anyhow!("Invalid WIF: {}", e))?;
            let addr = private_key_to_address(&privkey, coin)
                .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
            our_addresses.insert(addr);
        }
        Secret::Mnemonic(mnemonic) => {
            for i in 0..wallet.address_count {
                let addr = derive_address(mnemonic, coin, i)
                    .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
                our_addresses.insert(addr);
            }
            if let Ok(change_addr) = derive_change_address(mnemonic, coin, 0) {
                our_addresses.insert(change_addr);
            }
        }
    }

    let count = query.count.unwrap_or(20);
    let skip = query.skip.unwrap_or(0);
    let page = (skip / count) + 1;

    let display_address = match &wallet.secret {
        Secret::Wif(wif) => {
            let privkey = wif_to_private_key(wif)
                .map_err(|e| anyhow::anyhow!("Invalid WIF: {}", e))?;
            private_key_to_address(&privkey, coin)
                .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?
        }
        Secret::Mnemonic(mnemonic) => {
            derive_address(mnemonic, coin, 0)
                .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?
        }
    };

    let url = format!(
        "/api/v1/address/{}?details=txs&page={}&pageSize={}",
        display_address, page, count
    );
    let data = source.get_json(&url).await
        .map_err(|e| WalletError::Rpc(format!("Failed to get transactions: {}", e)))?;

    let mut transactions = Vec::new();

    if let Some(txs) = data.get("txs").and_then(|v| v.as_array()) {
        for tx in txs {
            let txid = tx.get("txid").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let confirmations = tx.get("confirmations").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let time = tx.get("time").and_then(|v| v.as_u64()).unwrap_or(0);

            let parse_value = |v: &serde_json::Value| -> f64 {
                v.get("value").and_then(|v| v.as_str()).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0)
            };

            let mut sent_by_us = 0.0f64;
            if let Some(vin) = tx.get("vin").and_then(|v| v.as_array()) {
                for input in vin {
                    if let Some(addrs) = input.get("addresses").and_then(|v| v.as_array()) {
                        for addr in addrs {
                            if let Some(a) = addr.as_str() {
                                if our_addresses.contains(a) {
                                    sent_by_us += parse_value(input);
                                }
                            }
                        }
                    }
                }
            }

            let mut received_by_us = 0.0f64;
            let mut sent_to_others = 0.0f64;
            let mut total_out = 0.0f64;
            if let Some(vout) = tx.get("vout").and_then(|v| v.as_array()) {
                for output in vout {
                    let val = parse_value(output);
                    total_out += val;
                    let mut is_ours = false;
                    if let Some(addrs) = output.get("scriptPubKey").and_then(|v| v.get("addresses")).and_then(|v| v.as_array()) {
                        for addr in addrs {
                            if let Some(a) = addr.as_str() {
                                if our_addresses.contains(a) {
                                    is_ours = true;
                                }
                            }
                        }
                    }
                    if is_ours {
                        received_by_us += val;
                    } else {
                        sent_to_others += val;
                    }
                }
            }

            let (amount, fee, category) = if sent_by_us > 0.0 {
                let fee_val = sent_by_us - total_out;
                (-sent_to_others, fee_val, "send")
            } else {
                (received_by_us, 0.0, "receive")
            };

            transactions.push(TransactionResponse {
                txid,
                amount,
                fee,
                confirmations,
                time,
                address: display_address.clone(),
                category: category.to_string(),
            });
        }
    }

    Ok(TransactionListResponse { transactions })
}

/// Preview a transaction (build but don't broadcast)
pub async fn preview_send(
    state: &WalletState,
    req: SendRequest,
) -> Result<TransactionPreview, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let source = state.data_source.lock().unwrap().clone();
    let (utxos, primary_address) = collect_wallet_utxos(&source, wallet).await?;

    let fee_rate_sats = req.fee_rate.unwrap_or(2.0).max(1.0).ceil() as u64;
    let amount_sats = to_atoms(req.amount);
    if amount_sats < DUST_LIMIT_SATS {
        return Err(WalletError::Rpc(format!(
            "金额 {} atom 低于 dust 限制 {} atom，节点会拒绝该交易",
            amount_sats,
            DUST_LIMIT_SATS
        )));
    }

    let change_address = change_address_for(wallet, &primary_address)?;

    let signed = build_and_sign_transaction(
        wallet.coin,
        &wallet.secret.to_legacy_string(),
        &req.to_address,
        amount_sats,
        utxos,
        &change_address,
        fee_rate_sats,
    )
    .map_err(|e| WalletError::Rpc(format!("Failed to build/sign transaction: {}", e)))?;

    Ok(TransactionPreview {
        to_address: req.to_address,
        amount: req.amount,
        fee: from_atoms(signed.fee),
        total_input: from_atoms(signed.total_input),
        total_output: from_atoms(signed.total_output),
        inputs: signed.inputs,
        outputs: signed.outputs,
        tx_hex: signed.tx_hex,
    })
}

/// Build, sign and broadcast a transaction
pub async fn send(
    state: &WalletState,
    req: SendRequest,
) -> Result<SendResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let (utxos, primary_address) = {
        let source = state.data_source.lock().unwrap().clone();
        collect_wallet_utxos(&source, wallet).await?
    };

    let fee_rate_sats = req.fee_rate.unwrap_or(2.0).max(1.0).ceil() as u64;
    let amount_sats = to_atoms(req.amount);
    if amount_sats < DUST_LIMIT_SATS {
        return Err(WalletError::Rpc(format!(
            "金额 {} atom 低于 dust 限制 {} atom，节点会拒绝该交易",
            amount_sats,
            DUST_LIMIT_SATS
        )));
    }

    let change_address = change_address_for(wallet, &primary_address)?;

    let signed = build_and_sign_transaction(
        wallet.coin,
        &wallet.secret.to_legacy_string(),
        &req.to_address,
        amount_sats,
        utxos,
        &change_address,
        fee_rate_sats,
    )
    .map_err(|e| WalletError::Rpc(format!("Failed to build/sign transaction: {}", e)))?;

    let broadcast_result = {
        let source = state.data_source.lock().unwrap().clone();
        source.broadcast(&signed.tx_hex).await
            .map_err(|e| WalletError::Rpc(format!("Broadcast failed: {}", e)))?
    };

    if !broadcast_result.success {
        return Err(WalletError::Rpc(format!(
            "Broadcast failed: {}",
            broadcast_result.error.unwrap_or_else(|| "Unknown error".to_string())
        )));
    }

    Ok(SendResponse {
        txid: broadcast_result.txid,
        tx_hex: signed.tx_hex,
        inputs: signed.inputs,
        outputs: signed.outputs,
        total_input: from_atoms(signed.total_input),
        total_output: from_atoms(signed.total_output),
        fee: from_atoms(signed.fee),
    })
}

/// Broadcast a pre-signed transaction
pub async fn broadcast(
    state: &WalletState,
    req: BroadcastRequest,
) -> Result<BroadcastResponse, WalletError> {
    let source = state.data_source.lock().unwrap().clone();

    let result = source.broadcast(&req.tx_hex).await
        .map_err(|e| WalletError::Rpc(format!("Broadcast failed: {}", e)))?;

    if result.success {
        Ok(BroadcastResponse { txid: result.txid })
    } else {
        Err(WalletError::Rpc(result.error.unwrap_or_else(|| "Unknown error".to_string())))
    }
}

pub async fn list_utxos(
    state: &WalletState,
) -> Result<UtxoListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let source = state.data_source.lock().unwrap().clone();
    let (utxos, _primary) = collect_wallet_utxos(&source, wallet).await?;

    let utxo_responses: Vec<UtxoResponse> = utxos.iter().map(|u| UtxoResponse {
        txid: u.txid.clone(),
        vout: u.vout,
        amount: from_atoms(u.amount),
        address: u.address.clone(),
        confirmations: u.confirmations,
    }).collect();

    let total: f64 = utxo_responses.iter().map(|u| u.amount).sum();

    Ok(UtxoListResponse { utxos: utxo_responses, total })
}

pub async fn estimate_fee(
    state: &WalletState,
) -> Result<FeeEstimateResponse, WalletError> {
    let source = state.data_source.lock().unwrap().clone();
    let fee = source.estimate_fee().await
        .map_err(|e| WalletError::Rpc(e.to_string()))?;

    Ok(FeeEstimateResponse {
        low: FeeTier {
            name: "low".to_string(),
            fee_rate: fee.low,
            estimated_blocks: 6,
            estimated_minutes: 12,
        },
        medium: FeeTier {
            name: "medium".to_string(),
            fee_rate: fee.medium,
            estimated_blocks: 3,
            estimated_minutes: 6,
        },
        high: FeeTier {
            name: "high".to_string(),
            fee_rate: fee.high,
            estimated_blocks: 1,
            estimated_minutes: 2,
        },
    })
}

#[cfg(test)]
mod transaction_status_tests {
    use super::{parse_confirmations, validate_txid};
    use serde_json::json;

    #[test]
    fn parses_numeric_and_string_confirmation_counts() {
        assert_eq!(
            parse_confirmations(&json!({ "confirmations": 7 })).unwrap(),
            7
        );
        assert_eq!(
            parse_confirmations(&json!({ "confirmations": "8" })).unwrap(),
            8
        );
    }

    #[test]
    fn rejects_missing_confirmation_count() {
        assert!(parse_confirmations(&json!({ "txid": "abc" })).is_err());
    }

    #[test]
    fn validates_transaction_ids_before_building_a_request_path() {
        assert!(validate_txid(&"a".repeat(64)).is_ok());
        assert!(validate_txid("../not-a-transaction").is_err());
    }
}

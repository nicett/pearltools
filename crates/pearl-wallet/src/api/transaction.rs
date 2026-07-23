use serde::{Deserialize, Serialize};

use crate::coin::Coin;
use crate::datasource::{BlockbookClient, DataSource};
use crate::error::WalletError;
use crate::state::WalletState;
use crate::wallet::key::{
    derive_address, derive_change_address, private_key_to_address, wif_to_private_key,
};
use crate::wallet::signer::{
    build_and_sign_transaction, estimate_transaction_fee, from_atoms, to_atoms, Utxo,
};
use crate::wallet::storage::{load_wallets, reserve_change_index, Secret, WalletFile};
use futures::future::try_join_all;

/// 最低输出金额，低于此值节点拒绝广播（Taproot 输出标准 dust 阈值）
const DUST_LIMIT_SATS: u64 = 546;

fn validated_fee_rate(fee_rate: f64) -> Result<u64, WalletError> {
    if !fee_rate.is_finite() || !(1.0..=1_000.0).contains(&fee_rate) {
        return Err(WalletError::Rpc(
            "Fee rate must be between 1 and 1000 sat/vB".to_string(),
        ));
    }
    Ok(fee_rate.ceil() as u64)
}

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
            let privkey =
                wif_to_private_key(wif).map_err(|e| anyhow::anyhow!("Invalid WIF: {}", e))?;
            let address = private_key_to_address(&privkey, coin)
                .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
            Ok(vec![WalletAddress {
                address,
                derivation_index: None,
                change: 0,
            }])
        }
        Secret::Mnemonic(mnemonic) => {
            let change_count = wallet.next_change_index.max(1);
            let mut all = Vec::with_capacity((wallet.address_count + change_count) as usize);
            // 外部链（收款地址）
            for i in 0..wallet.address_count {
                let address = derive_address(mnemonic, coin, i)
                    .map_err(|e| anyhow::anyhow!("Failed to derive address: {}", e))?;
                all.push(WalletAddress {
                    address,
                    derivation_index: Some(i),
                    change: 0,
                });
            }
            // 内部链（找零地址）— UTXO 收集时需要，余额查询要算上
            for i in 0..change_count {
                let address = derive_change_address(mnemonic, coin, i)
                    .map_err(|e| anyhow::anyhow!("Failed to derive change address: {}", e))?;
                all.push(WalletAddress {
                    address,
                    derivation_index: Some(i),
                    change: 1,
                });
            }
            Ok(all)
        }
    }
}

fn source_for_coin(
    state: &WalletState,
    coin: Coin,
) -> Result<std::sync::Arc<DataSource>, WalletError> {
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
    Ok(std::sync::Arc::new(DataSource::Blockbook(
        BlockbookClient::new(&base_url),
    )))
}

fn wallet_by_id<'a>(
    wallet_id: &str,
    coin: Coin,
    store: &'a crate::wallet::storage::WalletStore,
) -> Result<&'a WalletFile, WalletError> {
    store
        .wallets
        .iter()
        .find(|wallet| wallet.id == wallet_id && wallet.coin == coin)
        .ok_or_else(|| {
            WalletError::NotFound(format!(
                "{} wallet {} was not found",
                coin.symbol(),
                wallet_id
            ))
        })
}

/// Compute the change destination for the given wallet. For mnemonic wallets
/// this lives on the BIP-86 internal chain (`m/86'/c'/0'/1/0`), preserving the
/// privacy property that external receive addresses are not reused for change.
/// WIF wallets only have one key, so change has to come back to that address.
fn change_address_for(
    wallet: &WalletFile,
    fallback: &str,
    change_index: u32,
) -> Result<String, WalletError> {
    match &wallet.secret {
        Secret::Wif(_) => Ok(fallback.to_string()),
        Secret::Mnemonic(mnemonic) => derive_change_address(mnemonic, wallet.coin, change_index)
            .map_err(|e| {
                WalletError::Internal(anyhow::anyhow!("Failed to derive change address: {}", e))
            }),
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

    let fetched = try_join_all(addresses.iter().map(|address| async move {
        source
            .get_utxos(&address.address)
            .await
            .map(|utxos| (address, utxos))
            .map_err(|error| {
                WalletError::Rpc(format!(
                    "Failed to get UTXOs for {}: {}",
                    address.address, error
                ))
            })
    }))
    .await?;
    let mut all = Vec::new();
    for (a, utxo_infos) in fetched {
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

    Ok(TransactionStatusResponse {
        txid,
        confirmations,
    })
}

pub struct WalletSpendSnapshot {
    pub confirmed_balance_atoms: u64,
    pub conservative_fee_atoms: u64,
}

/// Query a wallet's confirmed UTXOs once and derive both its exact spendable
/// atom balance and a conservative two-output fee reserve.
pub async fn spend_snapshot_for_wallet(
    state: &WalletState,
    wallet_id: &str,
    coin: Coin,
    fee_rate: f64,
) -> Result<WalletSpendSnapshot, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {e}")))?;
    let wallet = wallet_by_id(wallet_id, coin, &store)?;
    let source = source_for_coin(state, coin)?;
    let (utxos, _) = collect_wallet_utxos(&source, wallet).await?;
    let confirmed = utxos
        .iter()
        .filter(|utxo| utxo.confirmations > 0)
        .collect::<Vec<_>>();
    let confirmed_balance_atoms = confirmed.iter().try_fold(0u64, |total, utxo| {
        total
            .checked_add(utxo.amount)
            .ok_or_else(|| WalletError::Rpc("Wallet balance overflow".into()))
    })?;
    let confirmed_inputs = confirmed.len() as u64;
    let fee_rate_sats = validated_fee_rate(fee_rate)?;
    let conservative_fee_atoms = estimate_transaction_fee(confirmed_inputs, 2, fee_rate_sats)
        .ok_or_else(|| WalletError::Rpc("Transaction fee estimate overflow".into()))?;
    Ok(WalletSpendSnapshot {
        confirmed_balance_atoms,
        conservative_fee_atoms,
    })
}

fn deduplicate_and_paginate(
    transactions: Vec<TransactionResponse>,
    skip: usize,
    count: usize,
) -> Vec<TransactionResponse> {
    let mut by_txid = std::collections::HashMap::new();
    for transaction in transactions {
        by_txid
            .entry(transaction.txid.clone())
            .and_modify(|existing: &mut TransactionResponse| {
                if transaction.confirmations > existing.confirmations {
                    existing.confirmations = transaction.confirmations;
                }
                if transaction.time > existing.time {
                    existing.time = transaction.time;
                }
            })
            .or_insert(transaction);
    }
    let mut transactions: Vec<_> = by_txid.into_values().collect();
    transactions.sort_by(|left, right| {
        right
            .time
            .cmp(&left.time)
            .then_with(|| right.txid.cmp(&left.txid))
    });
    transactions.into_iter().skip(skip).take(count).collect()
}

/// 交易查询核心逻辑（与 coin/data_source 解耦，由调用方提供钱包和数据源）。
async fn fetch_transactions(
    wallet: &WalletFile,
    source: &std::sync::Arc<DataSource>,
    query: &TransactionQuery,
) -> Result<TransactionListResponse, WalletError> {
    let count = query.count.unwrap_or(20);
    if count == 0 || count > 100 {
        return Err(WalletError::Rpc(
            "Transaction count must be between 1 and 100".to_string(),
        ));
    }
    let skip = query.skip.unwrap_or(0);
    if skip > 10_000 {
        return Err(WalletError::Rpc(
            "Transaction offset must not exceed 10000".to_string(),
        ));
    }
    let page_size = skip.saturating_add(count).min(10_100);
    let addresses = wallet_addresses(wallet)?;
    let our_addresses: std::collections::HashSet<String> =
        addresses.iter().map(|item| item.address.clone()).collect();
    let mut transactions = Vec::new();
    for queried_address in addresses.iter().map(|item| &item.address) {
        let url = format!(
            "/api/v1/address/{}?details=txs&page=1&pageSize={}",
            queried_address, page_size
        );
        let data = source
            .get_json(&url)
            .await
            .map_err(|e| WalletError::Rpc(format!("Failed to get transactions: {}", e)))?;
        let Some(txs) = data.get("txs").and_then(|value| value.as_array()) else {
            continue;
        };
        for tx in txs {
            let txid = tx
                .get("txid")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if txid.is_empty() {
                continue;
            }
            let confirmations = tx
                .get("confirmations")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let time = tx.get("time").and_then(|v| v.as_u64()).unwrap_or(0);

            let parse_value = |v: &serde_json::Value| -> f64 {
                v.get("value")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0)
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
                    if let Some(addrs) = output
                        .get("scriptPubKey")
                        .and_then(|v| v.get("addresses"))
                        .and_then(|v| v.as_array())
                    {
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
                address: queried_address.clone(),
                category: category.to_string(),
            });
        }
    }

    let transactions = deduplicate_and_paginate(transactions, skip as usize, count as usize);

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

    let fee_rate_sats = validated_fee_rate(req.fee_rate.unwrap_or(2.0))?;
    let amount_sats = to_atoms(req.amount);
    if amount_sats < DUST_LIMIT_SATS {
        return Err(WalletError::Rpc(format!(
            "金额 {} atom 低于 dust 限制 {} atom，节点会拒绝该交易",
            amount_sats, DUST_LIMIT_SATS
        )));
    }

    let change_index = if wallet.secret.is_wif() {
        0
    } else {
        reserve_change_index(&wallet.id, None)
            .map_err(|error| WalletError::Internal(anyhow::anyhow!(error)))?
    };
    let change_address = change_address_for(wallet, &primary_address, change_index)?;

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
pub async fn send(state: &WalletState, req: SendRequest) -> Result<SendResponse, WalletError> {
    let _transaction_guard = state.transaction_lock.lock().await;
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let source = state.data_source.lock().unwrap().clone();
    send_from_wallet(
        &source,
        wallet,
        &req.to_address,
        to_atoms(req.amount),
        req.fee_rate.unwrap_or(2.0),
        false,
        || Ok(()),
    )
    .await
}

async fn send_from_wallet(
    source: &DataSource,
    wallet: &WalletFile,
    to_address: &str,
    amount_sats: u64,
    fee_rate: f64,
    confirmed_only: bool,
    before_broadcast: impl FnOnce() -> Result<(), WalletError>,
) -> Result<SendResponse, WalletError> {
    if !crate::wallet::key::verify_address(wallet.coin, to_address) {
        return Err(WalletError::Rpc(
            "Destination address is invalid for this coin".to_string(),
        ));
    }
    let fee_rate_sats = validated_fee_rate(fee_rate)?;
    if amount_sats < DUST_LIMIT_SATS {
        return Err(WalletError::Rpc(format!(
            "Amount {amount_sats} atom is below the dust limit {DUST_LIMIT_SATS} atom"
        )));
    }
    let (mut utxos, primary_address) = collect_wallet_utxos(source, wallet).await?;
    if confirmed_only {
        utxos.retain(|utxo| utxo.confirmations > 0);
    }
    let change_index = if wallet.secret.is_wif() {
        0
    } else {
        reserve_change_index(&wallet.id, None)
            .map_err(|error| WalletError::Internal(anyhow::anyhow!(error)))?
    };
    let change_address = change_address_for(wallet, &primary_address, change_index)?;
    let signed = build_and_sign_transaction(
        wallet.coin,
        &wallet.secret.to_legacy_string(),
        to_address,
        amount_sats,
        utxos,
        &change_address,
        fee_rate_sats,
    )
    .map_err(|error| WalletError::Rpc(format!("Failed to build/sign transaction: {error}")))?;
    // The caller may durably journal an intent here. This boundary is after
    // every local validation/build failure, but before the first remote side
    // effect, so a failed build cannot be mistaken for an uncertain broadcast.
    before_broadcast()?;
    let broadcast_result = source
        .broadcast(&signed.tx_hex)
        .await
        .map_err(|error| WalletError::Rpc(format!("Broadcast failed: {error}")))?;
    if !broadcast_result.success {
        return Err(WalletError::Rpc(format!(
            "Broadcast failed: {}",
            broadcast_result
                .error
                .unwrap_or_else(|| "Unknown error".to_string())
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

/// Build, sign and broadcast from a specifically selected wallet. Unlike
/// `send`, this does not rely on or modify the process-wide active selection.
pub async fn send_for_wallet(
    state: &WalletState,
    wallet_id: &str,
    coin: Coin,
    to_address: &str,
    amount_sats: u64,
    fee_rate: f64,
    before_broadcast: impl FnOnce() -> Result<(), WalletError>,
) -> Result<SendResponse, WalletError> {
    let _transaction_guard = state.transaction_lock.lock().await;
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {e}")))?;
    let wallet = wallet_by_id(wallet_id, coin, &store)?;
    let source = source_for_coin(state, coin)?;
    send_from_wallet(
        &source,
        wallet,
        to_address,
        amount_sats,
        fee_rate,
        true,
        before_broadcast,
    )
    .await
}

/// Broadcast a pre-signed transaction
pub async fn broadcast(
    state: &WalletState,
    req: BroadcastRequest,
) -> Result<BroadcastResponse, WalletError> {
    let source = state.data_source.lock().unwrap().clone();

    let result = source
        .broadcast(&req.tx_hex)
        .await
        .map_err(|e| WalletError::Rpc(format!("Broadcast failed: {}", e)))?;

    if result.success {
        Ok(BroadcastResponse { txid: result.txid })
    } else {
        Err(WalletError::Rpc(
            result.error.unwrap_or_else(|| "Unknown error".to_string()),
        ))
    }
}

pub async fn list_utxos(state: &WalletState) -> Result<UtxoListResponse, WalletError> {
    let store = load_wallets(None)
        .map_err(|e| WalletError::NotFound(format!("Failed to load wallets: {}", e)))?;
    let wallet = crate::api::wallet::select_wallet_for_coin(state, &store)
        .ok_or_else(|| WalletError::NotFound("当前币种无钱包，请创建或导入".to_string()))?;

    let source = state.data_source.lock().unwrap().clone();
    let (utxos, _primary) = collect_wallet_utxos(&source, wallet).await?;

    let utxo_responses: Vec<UtxoResponse> = utxos
        .iter()
        .map(|u| UtxoResponse {
            txid: u.txid.clone(),
            vout: u.vout,
            amount: from_atoms(u.amount),
            address: u.address.clone(),
            confirmations: u.confirmations,
        })
        .collect();

    let total: f64 = utxo_responses.iter().map(|u| u.amount).sum();

    Ok(UtxoListResponse {
        utxos: utxo_responses,
        total,
    })
}

pub async fn estimate_fee(state: &WalletState) -> Result<FeeEstimateResponse, WalletError> {
    let source = state.data_source.lock().unwrap().clone();
    let fee = source
        .estimate_fee()
        .await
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
    use super::{
        deduplicate_and_paginate, fetch_transactions, parse_confirmations, validate_txid,
        TransactionQuery, TransactionResponse,
    };
    use crate::coin::Coin;
    use crate::datasource::{BlockbookClient, DataSource};
    use crate::wallet::storage::WalletFile;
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

    #[test]
    fn deduplicates_transactions_from_multiple_wallet_addresses() {
        let make_transaction = |txid: &str, time, confirmations| TransactionResponse {
            txid: txid.to_string(),
            amount: 1.0,
            fee: 0.0,
            confirmations,
            time,
            address: "address".to_string(),
            category: "receive".to_string(),
        };
        let merged = deduplicate_and_paginate(
            vec![
                make_transaction("same", 10, 1),
                make_transaction("same", 20, 2),
                make_transaction("other", 15, 1),
            ],
            0,
            20,
        );
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].txid, "same");
        assert_eq!(merged[0].confirmations, 2);
        assert_eq!(merged[0].time, 20);
    }

    #[test]
    fn wallet_addresses_uses_the_correct_external_and_change_counts() {
        let mut wallet = WalletFile::from_mnemonic(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".into(),
            Coin::Prl,
            "wallet".into(),
        );
        wallet.address_count = 3;
        wallet.next_change_index = 2;
        let addresses = super::wallet_addresses(&wallet).unwrap();
        assert_eq!(addresses.iter().filter(|item| item.change == 0).count(), 3);
        assert_eq!(addresses.iter().filter(|item| item.change == 1).count(), 2);
    }

    #[tokio::test]
    async fn zero_transaction_count_is_rejected_without_panicking() {
        let wallet = WalletFile::from_mnemonic(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".into(),
            Coin::Prl,
            "wallet".into(),
        );
        let source = std::sync::Arc::new(DataSource::Blockbook(BlockbookClient::new(
            "http://127.0.0.1:1",
        )));
        let result = fetch_transactions(
            &wallet,
            &source,
            &TransactionQuery {
                count: Some(0),
                skip: None,
            },
        )
        .await;
        assert!(result.is_err());
    }
}

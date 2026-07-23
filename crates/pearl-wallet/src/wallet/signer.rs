use anyhow::{anyhow, Result};
use bitcoin::hashes::Hash;
use bitcoin::secp256k1::SecretKey;
use bitcoin::{
    absolute::LockTime,
    consensus::encode::serialize_hex,
    key::{Secp256k1, TapTweak},
    sighash::{Prevouts, SighashCache},
    transaction::Version,
    Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
};

use crate::coin::Coin;
use crate::wallet::bech32::decode_pearl_address;
use crate::wallet::key::{derive_private_key_full, mnemonic_to_seed, wif_to_private_key};

const ATOMS_PER_COIN: u64 = 100_000_000;

fn coin_address_to_script(coin: Coin, address: &str) -> Result<ScriptBuf> {
    let (program, version) = decode_pearl_address(coin, address)?;
    if version != 1 {
        return Err(anyhow!("Unsupported witness version: {}", version));
    }

    // Create Taproot script: OP_1 <32-byte-pubkey>
    let mut script = Vec::new();
    script.push(0x51); // OP_1 (witness version 1)
    script.push(0x20); // PUSH_32
    script.extend_from_slice(&program);

    Ok(ScriptBuf::from(script))
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Utxo {
    pub txid: String,
    pub vout: u32,
    pub amount: u64, // in satoshis
    pub address: String,
    pub confirmations: u32,
    /// BIP-86 derivation index this UTXO belongs to.
    /// `None` for WIF single-key wallets — the wallet's only private key is used.
    #[serde(default)]
    pub derivation_index: Option<u32>,
    /// BIP-86 chain: 0 = external (receive), 1 = internal (change).
    /// Defaults to 0 for backward compatibility with old wallets.
    #[serde(default)]
    pub change: u32,
}

#[derive(Debug, serde::Serialize)]
pub struct SignedTransaction {
    pub tx_hex: String,
    pub txid: String,
    pub inputs: usize,
    pub outputs: usize,
    pub total_input: u64,
    pub total_output: u64,
    pub fee: u64,
}

pub fn to_atoms(amount: f64) -> u64 {
    // Use integer arithmetic to avoid floating point precision issues
    let amount_str = format!("{:.8}", amount);
    let parts: Vec<&str> = amount_str.split('.').collect();
    let whole: u64 = parts[0].parse().unwrap_or(0);
    let frac_str = if parts.len() > 1 {
        parts[1]
    } else {
        "00000000"
    };
    let frac: u64 = frac_str.parse().unwrap_or(0);
    whole * ATOMS_PER_COIN + frac
}

pub fn from_atoms(atoms: u64) -> f64 {
    let whole = atoms / ATOMS_PER_COIN;
    let frac = atoms % ATOMS_PER_COIN;
    whole as f64 + frac as f64 / ATOMS_PER_COIN as f64
}

pub fn select_utxos(utxos: &[Utxo], target_amount: u64, fee_rate: u64) -> Result<(Vec<Utxo>, u64)> {
    if utxos.is_empty() {
        return Err(anyhow!("No UTXOs available"));
    }

    // Fee rate is sats/vbyte. Sizes below are in vbytes (Taproot).
    // Sort UTXOs by amount (largest first)
    let mut sorted_utxos: Vec<&Utxo> = utxos.iter().collect();
    sorted_utxos.sort_by(|a, b| b.amount.cmp(&a.amount));

    let mut selected = Vec::new();
    let mut total = 0u64;

    for utxo in sorted_utxos {
        selected.push(utxo.clone());
        total += utxo.amount;

        // Recalculate fee with current number of inputs
        let num_inputs = selected.len() as u64;
        let num_outputs = 2; // target + change
        let estimated_fee = estimate_transaction_fee(num_inputs, num_outputs, fee_rate)
            .ok_or_else(|| anyhow!("Transaction fee estimate overflow"))?;

        if total >= target_amount + estimated_fee {
            let change = total - target_amount - estimated_fee;
            return Ok((selected, change));
        }
    }

    // Calculate final fee for error message
    let num_inputs = selected.len() as u64;
    let num_outputs = 2;
    let estimated_fee = estimate_transaction_fee(num_inputs, num_outputs, fee_rate)
        .ok_or_else(|| anyhow!("Transaction fee estimate overflow"))?;

    Err(anyhow!(
        "Insufficient funds: need {} satoshis (including fee of {}), have {}",
        target_amount + estimated_fee,
        estimated_fee,
        total
    ))
}

/// Conservative Taproot transaction fee estimate in atoms. Automation uses
/// this to reserve the miner fee before applying its per-execution cap.
pub fn estimate_transaction_fee(input_count: u64, output_count: u64, fee_rate: u64) -> Option<u64> {
    const INPUT_SIZE: u64 = 58;
    const OUTPUT_SIZE: u64 = 43;
    const OVERHEAD: u64 = 10;
    let size = input_count
        .checked_mul(INPUT_SIZE)?
        .checked_add(output_count.checked_mul(OUTPUT_SIZE)?)?
        .checked_add(OVERHEAD)?;
    fee_rate.checked_mul(size)
}

fn get_private_key(mnemonic: &str, coin: Coin, change: u32, index: u32) -> Result<SecretKey> {
    if mnemonic.starts_with("wif:") {
        let wif = &mnemonic[4..];
        let key = wif_to_private_key(wif)?;
        Ok(bitcoin::secp256k1::SecretKey::from_slice(&key.to_bytes())?)
    } else {
        let seed = mnemonic_to_seed(mnemonic, "")?;
        let key = derive_private_key_full(&seed, coin, change, index)?;
        Ok(bitcoin::secp256k1::SecretKey::from_slice(&key.to_bytes())?)
    }
}

pub fn build_and_sign_transaction(
    coin: Coin,
    mnemonic: &str,
    to_address: &str,
    amount_satoshis: u64,
    utxos: Vec<Utxo>,
    change_address: &str,
    fee_rate: u64,
) -> Result<SignedTransaction> {
    let secp = Secp256k1::new();

    // Select UTXOs
    let (selected_utxos, change_amount) = select_utxos(&utxos, amount_satoshis, fee_rate)?;

    let total_input: u64 = selected_utxos.iter().map(|u| u.amount).sum();
    // Build inputs
    let inputs: Vec<TxIn> = selected_utxos
        .iter()
        .map(|utxo| -> Result<TxIn> {
            let mut txid_bytes =
                hex::decode(&utxo.txid).map_err(|e| anyhow!("Invalid txid hex: {}", e))?;
            txid_bytes.reverse(); // Blockbook returns display order, bitcoin crate needs internal order
            let txid = Txid::from_slice(&txid_bytes).map_err(|e| anyhow!("Invalid txid: {}", e))?;
            Ok(TxIn {
                previous_output: OutPoint::new(txid, utxo.vout),
                script_sig: ScriptBuf::new(),
                sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: Witness::new(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // Build outputs
    let to_script = coin_address_to_script(coin, to_address)?;

    let mut outputs = vec![TxOut {
        value: Amount::from_sat(amount_satoshis),
        script_pubkey: to_script,
    }];

    if change_amount > 546 {
        let change_script = coin_address_to_script(coin, change_address)?;
        outputs.push(TxOut {
            value: Amount::from_sat(change_amount),
            script_pubkey: change_script,
        });
    }

    // Compute totals from the outputs that will actually be serialized. When
    // sub-dust change is omitted it becomes additional miner fee and must not
    // be reported as an output.
    let total_output: u64 = outputs.iter().map(|output| output.value.to_sat()).sum();
    let fee = total_input
        .checked_sub(total_output)
        .ok_or_else(|| anyhow!("Transaction outputs exceed inputs"))?;

    // Create unsigned transaction
    let mut tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: inputs,
        output: outputs,
    };

    // Sign each input with the private key matching its derivation_index.
    let prevouts: Vec<TxOut> = selected_utxos
        .iter()
        .map(|utxo| -> Result<TxOut> {
            let script = coin_address_to_script(coin, &utxo.address)?;
            Ok(TxOut {
                value: Amount::from_sat(utxo.amount),
                script_pubkey: script,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let prevouts_ref = Prevouts::All(&prevouts);
    let mut sighash_cache = SighashCache::new(&tx);

    let mut signatures = Vec::new();

    for (idx, utxo) in selected_utxos.iter().enumerate() {
        let script = coin_address_to_script(coin, &utxo.address)?;
        if !script.is_p2tr() {
            return Err(anyhow!(
                "Unsupported address type for UTXO {}:{}",
                utxo.txid,
                utxo.vout
            ));
        }

        // Derive the key matching this UTXO's address. For WIF wallets the
        // derivation index is ignored and the single key is used.
        let utxo_index = utxo.derivation_index.unwrap_or(0);
        let private_key = get_private_key(mnemonic, coin, utxo.change, utxo_index)?;

        let sighash = sighash_cache
            .taproot_key_spend_signature_hash(
                idx,
                &prevouts_ref,
                bitcoin::sighash::TapSighashType::Default,
            )
            .map_err(|e| anyhow!("Failed to compute sighash: {}", e))?;

        let keypair = bitcoin::key::Keypair::from_secret_key(&secp, &private_key);
        let tweaked = keypair.tap_tweak(&secp, None);

        let msg = bitcoin::secp256k1::Message::from(sighash);
        let signature = secp.sign_schnorr_no_aux_rand(&msg, &tweaked.to_keypair());

        let sig = bitcoin::taproot::Signature {
            signature,
            sighash_type: bitcoin::sighash::TapSighashType::Default,
        };

        signatures.push((idx, sig));
    }

    // Apply signatures to transaction
    for (idx, sig) in signatures {
        tx.input[idx].witness.push(sig.to_vec());
    }

    let tx_hex = serialize_hex(&tx);
    let txid = tx.compute_txid().to_string();

    Ok(SignedTransaction {
        tx_hex,
        txid,
        inputs: selected_utxos.len(),
        outputs: tx.output.len(),
        total_input,
        total_output,
        fee,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atom_conversion() {
        assert_eq!(to_atoms(1.0), 100_000_000);
        assert_eq!(to_atoms(0.5), 50_000_000);
        assert!((from_atoms(100_000_000) - 1.0).abs() < 0.00000001);
    }

    #[test]
    fn test_select_utxos() {
        let utxos = vec![
            Utxo {
                txid: "a".into(),
                vout: 0,
                amount: 1000,
                address: "addr1".into(),
                confirmations: 1,
                derivation_index: Some(0),
                change: 0,
            },
            Utxo {
                txid: "b".into(),
                vout: 0,
                amount: 2000,
                address: "addr2".into(),
                confirmations: 1,
                derivation_index: Some(0),
                change: 0,
            },
            Utxo {
                txid: "c".into(),
                vout: 0,
                amount: 3000,
                address: "addr3".into(),
                confirmations: 1,
                derivation_index: Some(0),
                change: 0,
            },
        ];

        let (selected, change) = select_utxos(&utxos, 2500, 10).unwrap();
        assert!(selected.len() > 0);
        assert!(change >= 0);
    }

    /// fee_rate is sats/vbyte; size is in vbytes; therefore fee should equal
    /// fee_rate * size. Single Taproot input + 2 outputs ≈ 10+58+86 = 154 vb,
    /// so at 10 sat/vB fee should land near 1540 sat — and crucially must be
    /// far less than 1.5e6 (which was the pre-fix sats/KB-misinterpreted-as-
    /// sats/vbyte behavior — see #2).
    #[test]
    fn fee_rate_units_are_sats_per_vbyte() {
        // Single big UTXO so only 1 input is needed.
        let utxos = vec![Utxo {
            txid: "a".into(),
            vout: 0,
            amount: 1_000_000,
            address: "addr".into(),
            confirmations: 1,
            derivation_index: Some(0),
            change: 0,
        }];
        let (selected, change) = select_utxos(&utxos, 500_000, 10).unwrap();
        assert_eq!(selected.len(), 1);
        let total_in: u64 = selected.iter().map(|u| u.amount).sum();
        let fee = total_in - 500_000 - change;
        // Expected: 10 sat/vB * (10 + 58 + 86) vB = 1540 sat.
        assert_eq!(
            fee, 1540,
            "fee must be sats/vB * vbytes, not sats/KB-confused"
        );
        // And, sanity, far below the buggy 1.54e6.
        assert!(fee < 100_000);
    }

    /// Rate of 1 sat/vB should give the smallest possible relayable fee for
    /// the same template — guards against any accidental rescaling.
    #[test]
    fn fee_scales_linearly_with_rate() {
        let utxos = vec![Utxo {
            txid: "a".into(),
            vout: 0,
            amount: 1_000_000,
            address: "addr".into(),
            confirmations: 1,
            derivation_index: Some(0),
            change: 0,
        }];
        let (_, change_at_1) = select_utxos(&utxos, 500_000, 1).unwrap();
        let (_, change_at_10) = select_utxos(&utxos, 500_000, 10).unwrap();
        let fee_at_1 = 1_000_000 - 500_000 - change_at_1;
        let fee_at_10 = 1_000_000 - 500_000 - change_at_10;
        assert_eq!(fee_at_10, fee_at_1 * 10);
    }

    #[test]
    fn omitted_dust_change_is_reported_as_fee() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let address = crate::wallet::key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
        let utxos = vec![Utxo {
            txid: "00".repeat(32),
            vout: 0,
            amount: 1_000_000,
            address: address.clone(),
            confirmations: 1,
            derivation_index: Some(0),
            change: 0,
        }];

        // The selector leaves 500 sats of dust change. Since that output is
        // omitted, the serialized transaction pays it as additional fee.
        let signed =
            build_and_sign_transaction(Coin::Prl, mnemonic, &address, 997_960, utxos, &address, 10)
                .unwrap();

        assert_eq!(signed.outputs, 1);
        assert_eq!(signed.total_output, 997_960);
        assert_eq!(signed.fee, 2_040);
        assert_eq!(signed.total_input - signed.total_output, signed.fee);
    }

    #[test]
    fn fee_estimation_rejects_integer_overflow() {
        assert!(estimate_transaction_fee(u64::MAX, 2, 1).is_none());
        assert!(estimate_transaction_fee(1, 2, u64::MAX).is_none());
    }
}

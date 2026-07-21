use anyhow::{anyhow, Result};
use bip39::Mnemonic;
use hmac::{Hmac, Mac};
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::SecretKey;
use sha2::{Digest, Sha256};

use crate::coin::Coin;
use crate::wallet::bech32::{decode_pearl_address, encode_pearl_address};

type HmacSha512 = Hmac<sha2::Sha512>;

const PURPOSE: u32 = 86;
const CURVE_ORDER: [u8; 32] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFE,
    0xBA, 0xAE, 0xDC, 0xE6, 0xAF, 0x48, 0xA0, 0x3B, 0xBF, 0xD2, 0x5E, 0x8C, 0xD0, 0x36, 0x41, 0x41,
];

pub fn generate_mnemonic() -> String {
    let mut entropy = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut entropy);
    // 16 bytes of entropy is always a valid BIP-39 input; if the bip39 crate
    // ever rejects it the only safe behavior is to abort — silently falling
    // back to a known test mnemonic would publish user funds.
    Mnemonic::from_entropy_in(bip39::Language::English, &entropy)
        .expect("BIP-39: from_entropy_in cannot fail on 16-byte input")
        .to_string()
}

pub fn wif_to_private_key(wif: &str) -> Result<SecretKey> {
    // Base58 decode
    let decoded = bs58::decode(wif)
        .into_vec()
        .map_err(|e| anyhow!("Invalid WIF: {}", e))?;

    if decoded.len() != 38 && decoded.len() != 37 {
        return Err(anyhow!("Invalid WIF length: {}", decoded.len()));
    }

    // Check prefix (0x80 for mainnet)
    if decoded[0] != 0x80 {
        return Err(anyhow!("Invalid WIF prefix: {}", decoded[0]));
    }

    // Check suffix (0x01 for compressed)
    let compressed = decoded.len() == 38 && decoded[33] == 0x01;

    // Verify checksum
    let payload = &decoded[..decoded.len() - 4];
    let checksum = &decoded[decoded.len() - 4..];
    let hash = Sha256::digest(&Sha256::digest(payload));
    if checksum != &hash[..4] {
        return Err(anyhow!("Invalid WIF checksum"));
    }

    let key_bytes: [u8; 32] = if compressed {
        payload[1..33].try_into().unwrap()
    } else {
        payload[1..33].try_into().unwrap()
    };

    SecretKey::from_bytes((&key_bytes).into()).map_err(|e| anyhow!("Invalid private key: {}", e))
}

pub fn mnemonic_to_seed(mnemonic: &str, passphrase: &str) -> Result<[u8; 64]> {
    let m = Mnemonic::parse(mnemonic).map_err(|e| anyhow!("Invalid mnemonic: {}", e))?;
    let seed = m.to_seed(passphrase);
    Ok(seed)
}

fn bn_add(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let a_bn = num_bigint::BigUint::from_bytes_be(a);
    let b_bn = num_bigint::BigUint::from_bytes_be(b);
    let order = num_bigint::BigUint::from_bytes_be(&CURVE_ORDER);
    let sum = (a_bn + b_bn) % &order;
    let bytes = sum.to_bytes_be();
    let mut result = [0u8; 32];
    result[32 - bytes.len()..].copy_from_slice(&bytes);
    result
}

/// Returns true when `value` (interpreted big-endian) is strictly less than
/// the secp256k1 group order. Used to enforce BIP-32 child-key validity.
fn is_less_than_curve_order(value: &[u8; 32]) -> bool {
    let v = num_bigint::BigUint::from_bytes_be(value);
    let n = num_bigint::BigUint::from_bytes_be(&CURVE_ORDER);
    v < n
}

fn is_zero(value: &[u8; 32]) -> bool {
    value.iter().all(|&b| b == 0)
}

fn derive_child_key(
    parent_key: &[u8; 32],
    parent_chain: &[u8; 32],
    index: u32,
    hardened: bool,
) -> Result<([u8; 32], [u8; 32])> {
    let actual_index = if hardened { index + 0x80000000 } else { index };

    let mut data = Vec::new();
    if hardened {
        data.push(0);
        data.extend_from_slice(parent_key);
    } else {
        let sk = SecretKey::from_bytes(parent_key.into())?;
        let public_key = sk.public_key();
        let compressed = public_key.to_encoded_point(true);
        data.extend_from_slice(compressed.as_bytes());
    }
    data.extend_from_slice(&actual_index.to_be_bytes());

    let mut mac = HmacSha512::new_from_slice(parent_chain)?;
    mac.update(&data);
    let result = mac.finalize().into_bytes();

    let il: [u8; 32] = result[..32].try_into().unwrap();

    // BIP-32: if IL >= n, this child key is invalid — caller must retry with
    // the next index. We don't auto-bump here because the path semantics
    // belong to the caller; returning an error lets `derive_private_key`
    // surface the situation. The probability is ~2^-127.
    if !is_less_than_curve_order(&il) {
        return Err(anyhow!(
            "BIP-32: IL >= curve order at index {} (hardened={}); skip this index per spec",
            index,
            hardened
        ));
    }

    let child_key = bn_add(parent_key, &il);
    let child_chain: [u8; 32] = result[32..].try_into().unwrap();

    // BIP-32: child key must also be non-zero.
    if is_zero(&child_key) {
        return Err(anyhow!(
            "BIP-32: derived child key is zero at index {} (hardened={}); skip this index per spec",
            index,
            hardened
        ));
    }

    Ok((child_key, child_chain))
}

pub fn derive_private_key(seed: &[u8; 64], coin: Coin, index: u32) -> Result<SecretKey> {
    derive_private_key_full(seed, coin, 0, index)
}

/// BIP-86 derivation with explicit change/internal flag. `change=0` is the
/// external receive chain, `change=1` is the internal (change) chain.
pub fn derive_private_key_full(
    seed: &[u8; 64],
    coin: Coin,
    change: u32,
    index: u32,
) -> Result<SecretKey> {
    let mut mac = HmacSha512::new_from_slice(b"Bitcoin seed")?;
    mac.update(seed);
    let result = mac.finalize().into_bytes();

    let mut key: [u8; 32] = result[..32].try_into().unwrap();
    let mut chain: [u8; 32] = result[32..].try_into().unwrap();

    let path = [
        (PURPOSE, true),
        (coin.coin_type(), true),
        (0, true),
        (change, false),
        (index, false),
    ];

    for (i, hardened) in path {
        (key, chain) = derive_child_key(&key, &chain, i, hardened)?;
    }

    SecretKey::from_bytes((&key).into()).map_err(|e| anyhow!("Invalid key: {}", e))
}

fn compute_taproot_key(privkey: &SecretKey) -> Result<[u8; 32]> {
    let public_key = privkey.public_key();
    let compressed = public_key.to_encoded_point(true);
    let parity_byte = compressed.as_bytes()[0];
    let mut x_only: [u8; 32] = compressed.as_bytes()[1..33].try_into()?;

    // BIP-341: internal key must have even y-coordinate
    let internal_key = if parity_byte == 0x03 {
        // Odd y, negate the private key
        let negated = negate_secret_key(privkey)?;
        let neg_pubkey = negated.public_key();
        let neg_compressed = neg_pubkey.to_encoded_point(true);
        x_only = neg_compressed.as_bytes()[1..33].try_into()?;
        negated
    } else {
        privkey.clone()
    };

    let tag_hash = Sha256::digest(b"TapTweak");
    let mut input = Vec::new();
    input.extend_from_slice(&tag_hash);
    input.extend_from_slice(&tag_hash);
    input.extend_from_slice(&x_only);
    let tweak_hash = Sha256::digest(&input);

    let mut tweak_bytes = [0u8; 32];
    tweak_bytes.copy_from_slice(&tweak_hash);

    let privkey_bytes: [u8; 32] = internal_key.to_bytes().into();
    let result = bn_add(&privkey_bytes, &tweak_bytes);

    let tweaked_sk = SecretKey::from_bytes((&result).into())?;
    let tweaked_pk = tweaked_sk.public_key();
    let tweaked_compressed = tweaked_pk.to_encoded_point(true);
    let mut output_x_only = [0u8; 32];
    output_x_only.copy_from_slice(&tweaked_compressed.as_bytes()[1..33]);
    Ok(output_x_only)
}

fn negate_secret_key(key: &SecretKey) -> Result<SecretKey> {
    let bytes: [u8; 32] = key.to_bytes().into();
    let order = num_bigint::BigUint::from_bytes_be(&CURVE_ORDER);
    let key_bn = num_bigint::BigUint::from_bytes_be(&bytes);
    let neg_bn = &order - &key_bn;
    let neg_bytes = neg_bn.to_bytes_be();
    let mut negated = [0u8; 32];
    negated[32 - neg_bytes.len()..].copy_from_slice(&neg_bytes);
    SecretKey::from_bytes((&negated).into())
        .map_err(|e| anyhow!("Failed to create negated key: {}", e))
}

pub fn derive_address(mnemonic: &str, coin: Coin, index: u32) -> Result<String> {
    let seed = mnemonic_to_seed(mnemonic, "")?;
    let privkey = derive_private_key(&seed, coin, index)?;
    let witness_program = compute_taproot_key(&privkey)?;
    encode_pearl_address(coin, &witness_program, 1)
}

/// Derive an address on the BIP-86 internal (change) chain at `index`.
pub fn derive_change_address(mnemonic: &str, coin: Coin, index: u32) -> Result<String> {
    let seed = mnemonic_to_seed(mnemonic, "")?;
    let privkey = derive_private_key_full(&seed, coin, 1, index)?;
    let witness_program = compute_taproot_key(&privkey)?;
    encode_pearl_address(coin, &witness_program, 1)
}

pub fn private_key_to_address(privkey: &SecretKey, coin: Coin) -> Result<String> {
    let witness_program = compute_taproot_key(privkey)?;
    encode_pearl_address(coin, &witness_program, 1)
}

pub fn verify_address(coin: Coin, address: &str) -> bool {
    decode_pearl_address(coin, address).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_mnemonic_12_words() {
        let mnemonic = generate_mnemonic();
        let words: Vec<&str> = mnemonic.split_whitespace().collect();
        assert_eq!(words.len(), 12);
    }

    #[test]
    fn test_derive_address_format() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let address = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        assert!(address.starts_with("prl1"));
    }

    #[test]
    fn test_derive_different_indices() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let addr0 = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        let addr1 = derive_address(mnemonic, Coin::Prl, 1).unwrap();
        assert_ne!(addr0, addr1);
    }

    #[test]
    fn test_verify_valid_address() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let address = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        assert!(verify_address(Coin::Prl, &address));
    }

    #[test]
    fn test_verify_invalid_address() {
        assert!(!verify_address(Coin::Prl, "prl1badaddress"));
        assert!(!verify_address(Coin::Prl, "bc1qtest"));
        assert!(!verify_address(Coin::Prl, "prl1"));
    }

    /// External chain (`m/86'/c'/0'/0/i`) and internal chain (`m/86'/c'/0'/1/i`)
    /// must produce different addresses, otherwise change reuses the receive
    /// address and the BIP-86 privacy property is gone. Regression test for #4.
    #[test]
    fn external_and_change_addresses_differ() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let external_0 = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        let change_0 = super::derive_change_address(mnemonic, Coin::Prl, 0).unwrap();
        let external_1 = derive_address(mnemonic, Coin::Prl, 1).unwrap();
        let change_1 = super::derive_change_address(mnemonic, Coin::Prl, 1).unwrap();

        assert_ne!(external_0, change_0, "change/0 must differ from external/0");
        assert_ne!(external_1, change_1, "change/1 must differ from external/1");
        assert_ne!(
            change_0, change_1,
            "change indices must produce distinct addresses"
        );
        // Sanity: still valid Pearl addresses
        assert!(verify_address(Coin::Prl, &change_0));
        assert!(verify_address(Coin::Prl, &change_1));
    }

    /// Same seed + same path must be deterministic across runs. This guards
    /// against accidental randomness creeping into BIP-32 derivation.
    #[test]
    fn derivation_is_deterministic() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let a = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        let b = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn test_derive_mdl_address_format() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let address = derive_address(mnemonic, Coin::Mdl, 0).unwrap();
        assert!(
            address.starts_with("mdl1"),
            "MDL address should start with mdl1, got {}",
            address
        );
    }

    #[test]
    fn test_prl_and_mdl_addresses_differ_for_same_seed() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let prl = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        let mdl = derive_address(mnemonic, Coin::Mdl, 0).unwrap();
        assert_ne!(
            prl, mdl,
            "Different coin_type must yield different addresses"
        );
    }

    #[test]
    fn test_verify_address_rejects_wrong_coin_prefix() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let prl_addr = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        assert!(!verify_address(Coin::Mdl, &prl_addr));
    }

    /// Boundary checks for BIP-32 child-key validity (#5). The order-of-curve
    /// boundary itself, n-1, and one-below-zero must classify correctly.
    #[test]
    fn bip32_order_boundary_classifier() {
        // n itself: must be classified as NOT less than curve order.
        assert!(!super::is_less_than_curve_order(&super::CURVE_ORDER));
        // n - 1: must classify as valid.
        let mut n_minus_one = super::CURVE_ORDER;
        n_minus_one[31] -= 1;
        assert!(super::is_less_than_curve_order(&n_minus_one));
        // Zero: detected by is_zero, separate guard.
        assert!(super::is_zero(&[0u8; 32]));
        assert!(!super::is_zero(&n_minus_one));
    }

    /// Non-pathological indices on the standard BIP-86 path must derive
    /// successfully — i.e. the new checks haven't introduced false positives
    /// at the small indices we'll actually use.
    #[test]
    fn first_indices_do_not_trip_bip32_checks() {
        let seed = mnemonic_to_seed(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "",
        )
        .unwrap();
        for i in 0..16u32 {
            derive_private_key(&seed, Coin::Prl, i)
                .unwrap_or_else(|e| panic!("idx {} failed: {}", i, e));
            super::derive_private_key_full(&seed, Coin::Prl, 1, i)
                .unwrap_or_else(|e| panic!("change idx {} failed: {}", i, e));
        }
    }

    /// Diagnostic: print the external and change addresses for a mnemonic
    /// passed via the MNEMONIC env var. Useful when sanity-checking a real
    /// wallet's BIP-86 change destination before broadcasting (#4).
    #[test]
    #[ignore]
    fn print_change_address() {
        let m = std::env::var("MNEMONIC").expect("set MNEMONIC env var");
        let external = derive_address(&m, Coin::Prl, 0).unwrap();
        let change = super::derive_change_address(&m, Coin::Prl, 0).unwrap();
        println!("external m/86'/c'/0'/0/0 = {}", external);
        println!("change   m/86'/c'/0'/1/0 = {}", change);
    }

    /// Diagnostic: deserialize a tx_hex via the bitcoin crate to confirm
    /// structural validity. Run before broadcasting on real money:
    ///   TX_HEX=02000000... cargo test parse_tx_hex -- --ignored --nocapture
    #[test]
    #[ignore]
    fn parse_tx_hex() {
        use bitcoin::consensus::Decodable;
        let tx_hex = std::env::var("TX_HEX").expect("set TX_HEX env var");
        let bytes = hex::decode(&tx_hex).expect("invalid hex");
        let tx: bitcoin::Transaction =
            bitcoin::Transaction::consensus_decode(&mut bytes.as_slice()).expect("decode failed");
        println!("version={:?} lock_time={:?}", tx.version, tx.lock_time);
        println!("inputs={}", tx.input.len());
        for (i, txin) in tx.input.iter().enumerate() {
            println!(
                "  in[{}] prev={}:{} seq={:#x} witness_items={}",
                i,
                txin.previous_output.txid,
                txin.previous_output.vout,
                txin.sequence.0,
                txin.witness.len()
            );
        }
        println!("outputs={}", tx.output.len());
        for (i, txo) in tx.output.iter().enumerate() {
            println!(
                "  out[{}] value={} sats script={}",
                i,
                txo.value.to_sat(),
                txo.script_pubkey.to_hex_string()
            );
        }
        println!("txid = {}", tx.compute_txid());
        println!("vsize = {} weight = {}", tx.vsize(), tx.weight().to_wu());
    }
}

#[cfg(test)]
mod test_derive {
    use super::*;

    #[test]
    fn test_find_address() {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

        let address = derive_address(mnemonic, Coin::Prl, 0).unwrap();
        assert!(
            address.starts_with("prl1"),
            "Address should start with prl1"
        );
        assert!(address.len() > 10, "Address should be valid length");

        let address1 = derive_address(mnemonic, Coin::Prl, 1).unwrap();
        assert_ne!(
            address, address1,
            "Different indices should produce different addresses"
        );
    }
}

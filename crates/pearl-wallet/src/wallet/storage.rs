use anyhow::{anyhow, Result};
use serde::{Deserialize, Deserializer, Serialize};

use crate::coin::Coin;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const WALLETS_FILE: &str = "wallets.json";

/// Wallet secret material. `Mnemonic` for BIP-39 seeds (BIP-86 derivation
/// supported), `Wif` for single-key imports. Keeping these distinct removes
/// the `wif:` prefix magic that used to live inside the `mnemonic` field.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", content = "value")]
pub enum Secret {
    #[serde(rename = "mnemonic")]
    Mnemonic(String),
    #[serde(rename = "wif")]
    Wif(String),
}

impl Secret {
    pub fn is_wif(&self) -> bool {
        matches!(self, Secret::Wif(_))
    }
    pub fn as_str(&self) -> &str {
        match self {
            Secret::Mnemonic(s) | Secret::Wif(s) => s,
        }
    }
    /// Legacy serialization used by `signer.rs` / `key.rs`: WIF keys are
    /// represented as `wif:<key>` and mnemonics pass through verbatim. New
    /// code should prefer pattern matching on `Secret` directly; this
    /// adapter exists so we don't have to thread the enum into every helper.
    pub fn to_legacy_string(&self) -> String {
        match self {
            Secret::Mnemonic(m) => m.clone(),
            Secret::Wif(w) => format!("wif:{}", w),
        }
    }
}

#[derive(Serialize, Clone)]
pub struct WalletFile {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub secret: Secret,
    pub address_count: u32,
    pub created_at: String,
    pub coin: Coin,
}

/// Custom deserialization: accepts either the new `secret` field, or the
/// legacy `mnemonic` field where a `wif:` prefix denoted a WIF key.
impl<'de> Deserialize<'de> for WalletFile {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            version: u32,
            id: String,
            name: String,
            #[serde(default)]
            secret: Option<Secret>,
            #[serde(default)]
            mnemonic: Option<String>,
            address_count: u32,
            created_at: String,
            #[serde(default = "Coin::default_prl")]
            coin: Coin,
        }
        let r = Raw::deserialize(d)?;
        let secret = match (r.secret, r.mnemonic) {
            (Some(s), _) => s,
            (None, Some(m)) if m.starts_with("wif:") => Secret::Wif(m[4..].to_string()),
            (None, Some(m)) => Secret::Mnemonic(m),
            (None, None) => return Err(serde::de::Error::missing_field("secret")),
        };
        Ok(WalletFile {
            version: r.version,
            id: r.id,
            name: r.name,
            secret,
            address_count: r.address_count,
            created_at: r.created_at,
            coin: r.coin,
        })
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WalletStore {
    pub wallets: Vec<WalletFile>,
    pub active_wallet_id: Option<String>,
}

impl Default for WalletStore {
    fn default() -> Self {
        Self {
            wallets: Vec::new(),
            active_wallet_id: None,
        }
    }
}

impl WalletFile {
    pub fn from_mnemonic(mnemonic: String, coin: Coin, name: String) -> Self {
        Self::with_secret(coin, Secret::Mnemonic(mnemonic), name)
    }

    pub fn from_wif(wif: String, coin: Coin, name: String) -> Self {
        Self::with_secret(coin, Secret::Wif(wif), name)
    }

    fn with_secret(coin: Coin, secret: Secret, name: String) -> Self {
        Self {
            version: 1,
            id: uuid::Uuid::new_v4().to_string(),
            name,
            secret,
            address_count: 1,
            created_at: chrono::Utc::now().to_rfc3339(),
            coin,
        }
    }
}

pub fn wallet_path() -> PathBuf {
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pearltools");
    std::fs::create_dir_all(&data_dir).ok();
    data_dir.join(WALLETS_FILE)
}

pub fn save_wallets(store: &WalletStore, path: Option<&Path>) -> Result<PathBuf> {
    let path = path.map(|p| p.to_path_buf()).unwrap_or_else(wallet_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(store)?;
    
    // Use restricted permissions (0600 on Unix; on Windows we rely on default
    // user-profile ACL — see README "Known limitations").
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        opts.mode(0o600);
    }
    let mut file = opts.open(&path)?;
    file.write_all(json.as_bytes())?;

    Ok(path)
}

pub fn load_wallets(path: Option<&Path>) -> Result<WalletStore> {
    let path = path.map(|p| p.to_path_buf()).unwrap_or_else(wallet_path);
    
    // Migration: check for old single wallet file
    let old_path = path.parent().unwrap_or(Path::new(".")).join("pearl-wallet.json");
    if old_path.exists() && !path.exists() {
        let json = std::fs::read_to_string(&old_path)?;
        let old_wallet: serde_json::Value = serde_json::from_str(&json)?;
        if let Some(mnemonic) = old_wallet.get("mnemonic").and_then(|v| v.as_str()) {
            let secret = if let Some(rest) = mnemonic.strip_prefix("wif:") {
                Secret::Wif(rest.to_string())
            } else {
                Secret::Mnemonic(mnemonic.to_string())
            };
            let wallet = WalletFile {
                version: 1,
                id: uuid::Uuid::new_v4().to_string(),
                name: "Main Wallet".to_string(),
                secret,
                address_count: old_wallet.get("address_count").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
                created_at: old_wallet.get("created_at").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                coin: Coin::Prl,
            };
            let store = WalletStore {
                wallets: vec![wallet.clone()],
                active_wallet_id: Some(wallet.id),
            };
            save_wallets(&store, Some(&path))?;
            // Remove old file
            let _ = std::fs::remove_file(&old_path);
            return Ok(store);
        }
    }
    
    let json = std::fs::read_to_string(&path)
        .map_err(|_| anyhow!("Wallet file not found at {}", path.display()))?;
    let store: WalletStore = serde_json::from_str(&json)?;
    Ok(store)
}

pub fn wallets_exist(path: Option<&Path>) -> bool {
    let path = path.map(|p| p.to_path_buf()).unwrap_or_else(wallet_path);
    path.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Legacy file format: secret carried inside the `mnemonic` field, with a
    /// `wif:` prefix denoting a WIF key. New code must still load these in
    /// place without rewriting them; this regression-tests #12's custom
    /// `Deserialize` impl.
    #[test]
    fn deserializes_legacy_mnemonic_wallet() {
        let json = r#"{
            "version": 1,
            "id": "abc",
            "name": "Old Wallet",
            "mnemonic": "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "address_count": 1,
            "created_at": "2024-01-01T00:00:00Z"
        }"#;
        let w: WalletFile = serde_json::from_str(json).expect("legacy mnemonic should deserialize");
        match w.secret {
            Secret::Mnemonic(m) => assert!(m.starts_with("abandon")),
            other => panic!("expected Mnemonic, got {:?}", other),
        }
    }

    #[test]
    fn deserializes_legacy_wif_wallet() {
        let json = r#"{
            "version": 1,
            "id": "abc",
            "name": "WIF Wallet",
            "mnemonic": "wif:KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn",
            "address_count": 1,
            "created_at": "2024-01-01T00:00:00Z"
        }"#;
        let w: WalletFile = serde_json::from_str(json).expect("legacy wif should deserialize");
        match w.secret {
            Secret::Wif(k) => assert_eq!(k, "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn"),
            other => panic!("expected Wif, got {:?}", other),
        }
    }

    /// New format uses the tagged `secret` field directly. Both legacy and new
    /// must coexist while the on-disk store contains a mix.
    #[test]
    fn deserializes_new_secret_field() {
        let json = r#"{
            "version": 1,
            "id": "abc",
            "name": "New",
            "secret": { "kind": "mnemonic", "value": "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" },
            "address_count": 1,
            "created_at": "2024-01-01T00:00:00Z"
        }"#;
        let w: WalletFile = serde_json::from_str(json).expect("new format should deserialize");
        assert!(matches!(w.secret, Secret::Mnemonic(_)));
    }

    /// Roundtrip: a wallet we created via `from_mnemonic` should serialize and
    /// deserialize back to the same Secret variant.
    #[test]
    fn roundtrip_new_format() {
        let wallet = WalletFile::from_wif("KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn".into(), Coin::Prl, "t".into());
        let s = serde_json::to_string(&wallet).unwrap();
        let back: WalletFile = serde_json::from_str(&s).unwrap();
        assert!(matches!(back.secret, Secret::Wif(_)));
    }

    #[test]
    fn deserializes_legacy_wallet_defaults_to_prl() {
        let json = r#"{
            "version": 1, "id": "abc", "name": "Old",
            "mnemonic": "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "address_count": 1, "created_at": "2024-01-01T00:00:00Z"
        }"#;
        let w: WalletFile = serde_json::from_str(json).unwrap();
        assert_eq!(w.coin, Coin::Prl);
    }

    #[test]
    fn deserializes_wallet_with_mdl_coin() {
        let json = r#"{
            "version": 1, "id": "abc", "name": "MDL",
            "secret": { "kind": "mnemonic", "value": "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" },
            "address_count": 1, "created_at": "2024-01-01T00:00:00Z",
            "coin": "mdl"
        }"#;
        let w: WalletFile = serde_json::from_str(json).unwrap();
        assert_eq!(w.coin, Coin::Mdl);
    }

    #[test]
    fn roundtrip_preserves_coin() {
        let wallet = WalletFile::from_wif(
            "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn".into(),
            Coin::Mdl,
            "t".into(),
        );
        let s = serde_json::to_string(&wallet).unwrap();
        let back: WalletFile = serde_json::from_str(&s).unwrap();
        assert_eq!(back.coin, Coin::Mdl);
    }

    /// to_legacy_string is what the signer currently receives. Both flavors
    /// must round-trip through it correctly.
    #[test]
    fn legacy_string_adapter_preserves_intent() {
        assert_eq!(Secret::Mnemonic("abandon".into()).to_legacy_string(), "abandon");
        assert_eq!(Secret::Wif("KEY".into()).to_legacy_string(), "wif:KEY");
    }
}

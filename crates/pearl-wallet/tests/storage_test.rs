use pearl_wallet::coin::Coin;
use pearl_wallet::wallet::storage::{
    load_wallets, save_wallets, Secret, WalletFile, WalletStore,
};
use tempfile::tempdir;

#[test]
fn save_then_load_roundtrips() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("wallets.json");

    let mut store = WalletStore::default();
    let wallet = WalletFile::from_mnemonic(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".into(),
        Coin::Prl,
        "Test".into(),
    );
    store.wallets.push(wallet);
    store.active_wallet_id = Some(store.wallets[0].id.clone());

    save_wallets(&store, Some(&path)).unwrap();
    let loaded = load_wallets(Some(&path)).unwrap();

    assert_eq!(loaded.wallets.len(), 1);
    assert_eq!(loaded.wallets[0].name, "Test");
    assert_eq!(loaded.wallets[0].coin, Coin::Prl);
    assert_eq!(loaded.active_wallet_id, store.active_wallet_id);
}

#[test]
fn load_missing_file_returns_error() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("nonexistent.json");
    let res = load_wallets(Some(&path));
    assert!(res.is_err(), "loading a nonexistent file should error");
}

#[test]
fn secret_mnemonic_to_string_and_back() {
    let s = Secret::Mnemonic("test mnemonic".into());
    assert!(!s.is_wif());
    assert_eq!(s.as_str(), "test mnemonic");
}

#[test]
fn secret_wif_detection() {
    let s = Secret::Wif("KwDiBf89...".into());
    assert!(s.is_wif());
    assert_eq!(s.to_legacy_string(), "wif:KwDiBf89...");
}

#[cfg(unix)]
#[test]
fn save_sets_0600_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("wallets.json");
    let store = WalletStore::default();
    save_wallets(&store, Some(&path)).unwrap();
    let perms = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(perms & 0o777, 0o600);
}

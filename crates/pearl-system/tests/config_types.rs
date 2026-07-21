use pearl_system::config::AppConfig;

#[test]
fn default_config_has_pearl_fortune_pool() {
    let cfg = AppConfig::default_config();
    assert_eq!(cfg.mining.pools.len(), 1);
    assert_eq!(cfg.mining.pools[0].id, "pearl_fortune");
    assert_eq!(cfg.mining.pools[0].label, "Pearl Fortune");
    assert_eq!(
        cfg.mining.pools[0].base_url,
        "https://pearlfortune.org/api/v1"
    );
    assert!(cfg.mining.pools[0].enabled);
    assert_eq!(cfg.mining.pools[0].poll_interval_sec, 15);
}

#[test]
fn default_config_safetrade_disabled() {
    let cfg = AppConfig::default_config();
    assert!(!cfg.exchange.safetrade.enabled);
    assert_eq!(cfg.exchange.safetrade.rest_url, "https://safe.trade/api/v2");
    assert_eq!(cfg.exchange.safetrade.default_market, "prlusdt");
}

#[test]
fn default_config_blockbook_urls() {
    let cfg = AppConfig::default_config();
    assert_eq!(
        cfg.blockbook.mainnet_url,
        "https://blockbook.pearlresearch.ai"
    );
}

#[test]
fn default_config_has_empty_saved_addresses() {
    let cfg = AppConfig::default_config();
    assert!(cfg.wallet.saved_addresses.is_empty());
}

#[test]
fn saved_addresses_roundtrip() {
    use pearl_system::config::SavedAddress;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("config.toml");

    let mut cfg = AppConfig::default_config();
    cfg.wallet.saved_addresses.push(SavedAddress {
        label: "Alice".to_string(),
        address: "prl1qxxxxxxxxx".to_string(),
    });
    cfg.wallet.saved_addresses.push(SavedAddress {
        label: "Bob".to_string(),
        address: "prl1qyyyyyyyyy".to_string(),
    });

    AppConfig::save_to(&cfg, &path).unwrap();
    let loaded = AppConfig::load_from(&path).unwrap();
    assert_eq!(loaded.wallet.saved_addresses.len(), 2);
    assert_eq!(loaded.wallet.saved_addresses[0].label, "Alice");
    assert_eq!(loaded.wallet.saved_addresses[0].address, "prl1qxxxxxxxxx");
    assert_eq!(loaded.wallet.saved_addresses[1].label, "Bob");
    assert_eq!(loaded.wallet.saved_addresses[1].address, "prl1qyyyyyyyyy");
}

#[test]
fn old_config_without_saved_addresses_loads_as_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("config.toml");
    let old_toml = r#"
[wallet]
data_dir = "/tmp/data"

[blockbook]
mainnet_url = "https://blockbook.pearlresearch.ai"
testnet_url = "http://testnet"

[node]
url = "http://127.0.0.1:44207"
user = "rpcuser"

[exchange.safetrade]
enabled = false
rest_url = "https://safe.trade/api/v2"
ws_url = "wss://safe.trade/api/v2"
default_market = "prlusdt"

[[mining.pools]]
id = "pearl_fortune"
label = "Pearl Fortune"
base_url = "https://pearlfortune.org/api/v1"
enabled = true
poll_interval_sec = 15
default_address = ""
"#;
    std::fs::write(&path, old_toml).unwrap();
    let cfg = AppConfig::load_from(&path).unwrap();
    assert!(cfg.wallet.saved_addresses.is_empty());
}

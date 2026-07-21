use pearl_system::config::AppConfig;
#[cfg(unix)]
use std::fs;
use tempfile::tempdir;

#[test]
fn save_then_load_roundtrips() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("pearltools").join("config.toml");

    let mut cfg = AppConfig::default_config();
    cfg.exchange.safetrade.enabled = true;
    cfg.exchange.safetrade.default_market = "prlusdt".to_string();

    // 直接调用 save_to 而非 save（避免依赖真实 config_dir）
    AppConfig::save_to(&cfg, &path).unwrap();
    let loaded = AppConfig::load_from(&path).unwrap();
    assert_eq!(cfg, loaded);
}

#[test]
fn save_sets_0600_permissions_on_unix() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("config.toml");
    let cfg = AppConfig::default_config();
    AppConfig::save_to(&cfg, &path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(
            perms & 0o777,
            0o600,
            "perms should be 0600, got {:o}",
            perms
        );
    }
}

#[test]
fn load_from_missing_file_returns_default() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("nonexistent.toml");
    let cfg = AppConfig::load_from(&path).unwrap();
    assert_eq!(cfg, AppConfig::default_config());
}

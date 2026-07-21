use pearl_system::secrets::SecretStore;

#[test]
fn set_get_delete_roundtrip_in_memory() {
    // 使用 in-memory 后端避免依赖真实 keychain
    let store = SecretStore::in_memory();
    store.set("test_key", "test_value").unwrap();
    assert_eq!(
        store.get("test_key").unwrap(),
        Some("test_value".to_string())
    );
    store.delete("test_key").unwrap();
    assert_eq!(store.get("test_key").unwrap(), None);
}

#[test]
fn get_missing_returns_none() {
    let store = SecretStore::in_memory();
    assert_eq!(store.get("nonexistent").unwrap(), None);
}

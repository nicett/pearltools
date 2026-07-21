use pearl_system::config::AppConfig;
use pearl_wallet::api::address;
use pearl_wallet::api::wallet;
use pearl_wallet::coin::Coin;
use pearl_wallet::state::WalletState;
use std::sync::OnceLock;
use tempfile::TempDir;

static TEST_WALLET_DIR: OnceLock<TempDir> = OnceLock::new();

fn test_state() -> WalletState {
    TEST_WALLET_DIR.get_or_init(|| {
        let directory = tempfile::tempdir().expect("create isolated wallet test directory");
        std::env::set_var("PEARLTOOLS_WALLET_DIR", directory.path());
        directory
    });
    WalletState::from_config(AppConfig::default_config())
}

fn validate(addr: &str) -> bool {
    let state = test_state();
    let q = address::ValidateAddressQuery {
        address: addr.to_string(),
    };
    address::validate_address(&state, q).valid
}

#[test]
fn create_and_list_wallet() {
    let state = test_state();
    // 创建钱包（返回助记词）
    let req = wallet::CreateWalletRequest {
        name: Some("TestWallet".into()),
        passphrase: None,
        coin: Coin::Prl,
    };
    let resp = futures::executor::block_on(wallet::create_wallet(&state, req)).unwrap();
    assert_eq!(resp.name, "TestWallet");
    assert!(resp.mnemonic.is_some(), "should return mnemonic on create");

    // 列出钱包
    let list = futures::executor::block_on(wallet::list_wallets(&state)).unwrap();
    assert!(list.wallets.iter().any(|w| w.name == "TestWallet"));
}

#[test]
fn import_wallet_with_mnemonic() {
    let state = test_state();
    let req = wallet::ImportWalletRequest {
        mnemonic: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".into(),
        name: Some("Imported".into()),
        passphrase: None,
        coin: Coin::Prl,
    };
    let result = futures::executor::block_on(wallet::import_wallet(&state, req));
    // Accept either success or "already exists" (shared wallets.json across test runs)
    match result {
        Ok(resp) => assert_eq!(resp.name, "Imported"),
        Err(e) => assert!(
            e.to_string().contains("already exists"),
            "unexpected error: {e}"
        ),
    }
}

#[test]
fn validate_address_sync() {
    assert!(!validate("invalid"));
    let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let addr = pearl_wallet::wallet::key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
    assert!(validate(&addr));
}

#[test]
fn switch_and_delete_wallet() {
    let state = test_state();
    // 创建两个钱包
    let req1 = wallet::CreateWalletRequest {
        name: Some("W1".into()),
        passphrase: None,
        coin: Coin::Prl,
    };
    let r1 = futures::executor::block_on(wallet::create_wallet(&state, req1)).unwrap();
    let req2 = wallet::CreateWalletRequest {
        name: Some("W2".into()),
        passphrase: None,
        coin: Coin::Prl,
    };
    let r2 = futures::executor::block_on(wallet::create_wallet(&state, req2)).unwrap();

    // 切换到 W1
    let switch_resp = futures::executor::block_on(wallet::switch_wallet(
        &state,
        wallet::SwitchWalletRequest {
            wallet_id: r1.id.clone(),
        },
    ))
    .unwrap();
    assert_eq!(switch_resp.name, "W1");

    // 删除 W2
    let del_resp = futures::executor::block_on(wallet::delete_wallet(
        &state,
        wallet::DeleteWalletRequest {
            wallet_id: r2.id.clone(),
        },
    ))
    .unwrap();
    assert!(del_resp.success);

    // 确认列表中不再包含 W2，且仍包含 W1
    let list = futures::executor::block_on(wallet::list_wallets(&state)).unwrap();
    assert!(list.wallets.iter().any(|w| w.name == "W1"));
    assert!(!list.wallets.iter().any(|w| w.id == r2.id));
}

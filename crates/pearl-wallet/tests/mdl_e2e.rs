//! MDL 端到端联调用例（手工触发，需联网 + MDL 测试助记词）。
//!   $env:MDL_TEST_MNEMONIC="<12 words>"; cargo test --test mdl_e2e -- --ignored --nocapture
use pearl_wallet::coin::Coin;
use pearl_wallet::wallet::key::{derive_address, derive_change_address, verify_address};

#[test]
#[ignore]
fn mdl_addresses_round_trip() {
    let m = std::env::var("MDL_TEST_MNEMONIC").expect("set MDL_TEST_MNEMONIC");
    let external = derive_address(&m, Coin::Mdl, 0).unwrap();
    let change = derive_change_address(&m, Coin::Mdl, 0).unwrap();
    assert!(external.starts_with("mdl1"), "got {}", external);
    assert!(change.starts_with("mdl1"));
    assert_ne!(external, change);
    assert!(verify_address(Coin::Mdl, &external));
    assert!(!verify_address(Coin::Prl, &external));
}

#[test]
#[ignore]
fn mdl_same_seed_yields_different_prl() {
    let m = std::env::var("MDL_TEST_MNEMONIC").expect("set MDL_TEST_MNEMONIC");
    let prl = derive_address(&m, Coin::Prl, 0).unwrap();
    let mdl = derive_address(&m, Coin::Mdl, 0).unwrap();
    assert_ne!(prl, mdl);
}

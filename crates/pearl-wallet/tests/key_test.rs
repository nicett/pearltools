use pearl_wallet::coin::Coin;
use pearl_wallet::wallet::key;

#[test]
fn generate_mnemonic_returns_12_words() {
    let mnemonic = key::generate_mnemonic();
    let words: Vec<&str> = mnemonic.split_whitespace().collect();
    assert_eq!(words.len(), 12, "BIP-39 mnemonic should be 12 words");
}

#[test]
fn derive_address_is_deterministic() {
    let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let addr0 = key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
    let addr0_again = key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
    assert_eq!(
        addr0, addr0_again,
        "same mnemonic+index must give same address"
    );
}

#[test]
fn derive_address_starts_with_prl1() {
    let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let addr = key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
    assert!(
        addr.starts_with("prl1"),
        "address should start with prl1, got: {addr}"
    );
}

#[test]
fn verify_address_accepts_valid() {
    let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let addr = key::derive_address(mnemonic, Coin::Prl, 0).unwrap();
    assert!(
        key::verify_address(Coin::Prl, &addr),
        "derived address should verify"
    );
}

#[test]
fn verify_address_rejects_garbage() {
    assert!(!key::verify_address(Coin::Prl, "invalid_address"));
    assert!(!key::verify_address(Coin::Prl, "prl1invalid"));
}

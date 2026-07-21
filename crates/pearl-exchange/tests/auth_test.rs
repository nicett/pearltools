use pearl_exchange::auth;

#[test]
fn sign_produces_known_hmac() {
    // HMAC-SHA256("secret", "nonce123apikey")
    // python3 -c "import hmac,hashlib;print(hmac.new(b'secret',b'nonce123apikey',hashlib.sha256).hexdigest())"
    let sig = auth::sign("apikey", "secret", "nonce123");
    assert_eq!(
        sig,
        "5577b90ebbbbb01420f28891b456ce3eb7009b44f17cc21da283f144efd68844"
    );
}

#[test]
fn nonce_is_13_digit_ms() {
    let nonce = auth::make_nonce();
    assert!(nonce.len() >= 13, "nonce should be at least 13 digits");
    assert!(
        nonce.chars().all(|c| c.is_ascii_digit()),
        "nonce should be all digits"
    );
}

#[test]
fn auth_headers_has_three_keys() {
    let headers = auth::auth_headers("mykey", "mysecret");
    assert!(headers.contains_key("X-Auth-Apikey"));
    assert!(headers.contains_key("X-Auth-Nonce"));
    assert!(headers.contains_key("X-Auth-Signature"));
    assert_eq!(headers.get("X-Auth-Apikey").unwrap(), "mykey");
}

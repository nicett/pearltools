use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// 生成 13 位毫秒时间戳 nonce。
pub fn make_nonce() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    ms.to_string()
}

/// 计算 HMAC-SHA256 签名：HMAC(secret, nonce + apikey) 小写 hex。
pub fn sign(api_key: &str, api_secret: &str, nonce: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(api_secret.as_bytes()).expect("HMAC key");
    mac.update((nonce.to_string() + api_key).as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// 构造完整鉴权头。
pub fn auth_headers(api_key: &str, api_secret: &str) -> std::collections::HashMap<String, String> {
    let nonce = make_nonce();
    let signature = sign(api_key, api_secret, &nonce);
    let mut headers = std::collections::HashMap::new();
    headers.insert("X-Auth-Apikey".into(), api_key.into());
    headers.insert("X-Auth-Nonce".into(), nonce);
    headers.insert("X-Auth-Signature".into(), signature);
    headers
}

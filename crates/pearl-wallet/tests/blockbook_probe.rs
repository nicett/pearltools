//! MDL Blockbook 接口探针（开发期验证用）。默认不执行，需用 --ignored 显式触发。
//!   cargo test --test blockbook_probe -- --ignored --nocapture
use serde_json::Value;

const MDL_BASE: &str = "https://explorer.modeloslab.xyz";

async fn get(path: &str) -> Value {
    let url = format!("{}{}", MDL_BASE, path);
    let resp = reqwest::get(&url).await.unwrap();
    let status = resp.status();
    let body = resp.text().await.unwrap();
    if status != 200 {
        panic!("GET {} -> {} : {}", url, status, body);
    }
    serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("parse {} failed: {} body={}", url, e, body))
}

#[tokio::test]
#[ignore]
async fn probe_address_fields() {
    let addr = std::env::var("MDL_PROBE_ADDR").unwrap_or_default();
    if addr.is_empty() {
        eprintln!("SET MDL_PROBE_ADDR to run address probe; skipping");
        return;
    }
    let data = get(&format!("/api/v1/address/{}", addr)).await;
    println!(
        "addr keys = {:?}",
        data.as_object().map(|o| o.keys().collect::<Vec<_>>())
    );
    println!("balance = {:?}", data.get("balance"));
    println!("unconfirmedBalance = {:?}", data.get("unconfirmedBalance"));
    println!(
        "txs = {:?}",
        data.get("txs").map(|v| v.as_array().map(Vec::len))
    );
}

#[tokio::test]
#[ignore]
async fn probe_estimate_fee() {
    let data = get("/api/v1/estimatefee/2").await;
    println!("estimatefee = {}", data);
}

#[tokio::test]
#[ignore]
async fn probe_sendtx_path() {
    let url = format!("{}/api/v2/sendtx", MDL_BASE);
    let resp = reqwest::Client::new()
        .post(&url)
        .body("")
        .send()
        .await
        .unwrap();
    let status = resp.status();
    let body = resp.text().await.unwrap();
    println!("POST /api/v2/sendtx status={} body={}", status, body);
}

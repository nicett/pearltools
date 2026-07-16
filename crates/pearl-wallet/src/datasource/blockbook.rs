use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;

use super::{AddressInfo, BroadcastResult, FeeEstimate, SourceStatus, SourceType, UtxoInfo};

// ponytail: MDL Blockbook (explorer.modeloslab.xyz) 字段与 PRL 探针对齐结论
// —— /api/v1/address balance/unconfirmedBalance 为字符串；txs 字段缺失，get_address_info 已有 .or(txApperances) 兜底
//   （注意：MDL 实际字段拼写未实跑验证，后续真实地址联调用再核，见 Task 17）；
//   /api/v1/utxo 数组含 satoshis(整数)/txid/vout/confirmations；
//   /api/v1/estimatefee/<n> 返回 {"result":"<str>"}；
//   探针实测 POST /api/v2/sendtx 接受；生产代码走 /api/v1/sendtx/（见 blockbook.rs:140），未单独探针验证，沿用 Blockbook 标准。
//   详见 tests/blockbook_probe.rs。

pub struct BlockbookClient {
    client: Client,
    base_url: String,
}

impl BlockbookClient {
    pub fn new(url: &str) -> Self {
        Self {
            client: Client::new(),
            base_url: url.to_string(),
        }
    }

    pub async fn get_json(&self, path: &str) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.client.get(&url).send().await?.error_for_status()?;
        let data: Value = resp.json().await?;
        if let Some(error) = data.get("error") {
            return Err(anyhow!("Blockbook error: {}", error));
        }
        Ok(data)
    }

    async fn post_raw(&self, path: &str, body: &str) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.client
            .post(&url)
            .header("Content-Type", "text/plain")
            .body(body.to_string())
            .send()
            .await?;
        let data: Value = resp.json().await?;
        Ok(data)
    }

    pub async fn get_status(&self) -> Result<SourceStatus> {
        let height = self.get_block_height().await.unwrap_or(0);
        Ok(SourceStatus {
            source_type: SourceType::Blockbook,
            url: self.base_url.clone(),
            connected: height > 0,
            block_height: height,
            synced: height > 0,
        })
    }

    pub async fn get_address_info(&self, address: &str) -> Result<AddressInfo> {
        let data = self.get_json(&format!("/api/v1/address/{}", address)).await?;

        let balance = parse_coin_amount(&data, "balance")?;
        let unconfirmed = parse_coin_amount(&data, "unconfirmedBalance")?;
        
        let tx_count = data.get("txs")
            .or(data.get("txApperances"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;

        Ok(AddressInfo {
            address: address.to_string(),
            balance,
            unconfirmed_balance: unconfirmed,
            tx_count,
        })
    }

    pub async fn get_utxos(&self, address: &str) -> Result<Vec<UtxoInfo>> {
        let data = self.get_json(&format!("/api/v1/utxo/{}", address)).await?;
        
        let utxos = data.as_array()
            .unwrap_or(&vec![])
            .iter()
            .map(|u| {
                // Try "satoshis" field first, then parse "value" as PRL
                let amount = u.get("satoshis")
                    .and_then(|v| v.as_u64())
                    .unwrap_or_else(|| {
                        u.get("value")
                            .and_then(|v| v.as_str())
                            .and_then(|s| s.parse::<f64>().ok())
                            .map(|f| (f * 100_000_000.0) as u64)
                            .unwrap_or(0)
                    });
                
                UtxoInfo {
                    txid: u.get("txid").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    vout: u.get("vout").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    amount,
                    confirmations: u.get("confirmations").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                }
            })
            .collect();

        Ok(utxos)
    }

    pub async fn estimate_fee(&self) -> Result<FeeEstimate> {
        let (high, medium, low) = tokio::join!(
            self.get_json("/api/v1/estimatefee/1"),
            self.get_json("/api/v1/estimatefee/3"),
            self.get_json("/api/v1/estimatefee/6"),
        );

        // Blockbook returns BTC/KB as a string. Convert to sats/vbyte:
        //   sats/vbyte = (BTC/KB) * 100_000_000 / 1000 = (BTC/KB) * 100_000
        // Floor at 1 sat/vbyte to keep transactions relayable.
        let parse_fee = |r: Result<Value>| -> f64 {
            let btc_per_kb: f64 = r
                .ok()
                .and_then(|v| v.get("result").cloned())
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|f| *f > 0.0)
                .unwrap_or(0.00001);
            (btc_per_kb * 100_000.0).max(1.0)
        };

        Ok(FeeEstimate {
            low: parse_fee(low),
            medium: parse_fee(medium),
            high: parse_fee(high),
        })
    }

    pub async fn broadcast(&self, tx_hex: &str) -> Result<BroadcastResult> {
        let data = self.post_raw("/api/v1/sendtx/", tx_hex).await?;
        
        if let Some(error) = data.get("error") {
            let error_msg = error.as_str().unwrap_or("Unknown error").to_string();
            return Ok(BroadcastResult {
                txid: String::new(),
                success: false,
                error: Some(error_msg),
            });
        }

        let txid = data.get("result")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        Ok(BroadcastResult {
            txid,
            success: true,
            error: None,
        })
    }

    pub async fn get_block_height(&self) -> Result<u64> {
        let data = self.get_json("/api/v2").await?;
        let height = data.get("blockbook")
            .and_then(|b| b.get("bestHeight"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        Ok(height)
    }
}

fn parse_coin_amount(data: &Value, field: &str) -> Result<u64> {
    let raw = data
        .get(field)
        .ok_or_else(|| anyhow!("Blockbook response missing {field}"))?;
    let coins = raw
        .as_str()
        .and_then(|text| text.parse::<f64>().ok())
        .or_else(|| raw.as_f64())
        .ok_or_else(|| anyhow!("Blockbook response has invalid {field}"))?;
    if !coins.is_finite() {
        return Err(anyhow!("Blockbook response has invalid {field}"));
    }

    // Negative unconfirmed balances represent outgoing mempool transactions;
    // AddressInfo keeps the legacy unsigned shape, so clamp them to zero.
    Ok((coins.max(0.0) * 100_000_000.0) as u64)
}

#[cfg(test)]
mod tests {
    use super::parse_coin_amount;
    use serde_json::json;

    #[test]
    fn parses_string_and_numeric_coin_amounts() {
        assert_eq!(
            parse_coin_amount(&json!({ "balance": "1.25" }), "balance").unwrap(),
            125_000_000
        );
        assert_eq!(
            parse_coin_amount(&json!({ "balance": 2.5 }), "balance").unwrap(),
            250_000_000
        );
    }

    #[test]
    fn rejects_missing_or_invalid_amounts_instead_of_returning_zero() {
        assert!(parse_coin_amount(&json!({}), "balance").is_err());
        assert!(
            parse_coin_amount(&json!({ "balance": "not-a-number" }), "balance").is_err()
        );
    }
}

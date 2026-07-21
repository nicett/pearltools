use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

use super::{AddressInfo, BroadcastResult, FeeEstimate, SourceStatus, SourceType, UtxoInfo};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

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
            client: Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .build()
                .expect("valid Blockbook HTTP client configuration"),
            base_url: url.to_string(),
        }
    }

    pub async fn get_json(&self, path: &str) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self.client.get(&url).send().await?.error_for_status()?;
        let data: Value = resp.json().await?;
        if let Some(error) = data.get("error").filter(|error| !error.is_null()) {
            return Err(anyhow!("Blockbook error: {}", error));
        }
        Ok(data)
    }

    async fn post_raw(&self, path: &str, body: &str) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .client
            .post(&url)
            .header("Content-Type", "text/plain")
            .body(body.to_string())
            .send()
            .await?
            .error_for_status()?;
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
        let data = self
            .get_json(&format!("/api/v1/address/{}", address))
            .await?;

        let balance = parse_coin_amount(&data, "balance")?;
        let unconfirmed = parse_coin_amount(&data, "unconfirmedBalance")?;

        let tx_count = parse_tx_count(&data);

        Ok(AddressInfo {
            address: address.to_string(),
            balance,
            unconfirmed_balance: unconfirmed,
            tx_count,
        })
    }

    pub async fn get_utxos(&self, address: &str) -> Result<Vec<UtxoInfo>> {
        let data = self.get_json(&format!("/api/v1/utxo/{}", address)).await?;
        parse_utxos(&data)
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
        parse_broadcast_response(&data)
    }

    pub async fn get_block_height(&self) -> Result<u64> {
        let data = self.get_json("/api/v2").await?;
        let height = data
            .get("blockbook")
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
    if coins < 0.0 {
        if field == "unconfirmedBalance" {
            return Ok(0);
        }
        return Err(anyhow!("Blockbook response has negative {field}"));
    }
    let atoms = (coins * 100_000_000.0).round();
    if atoms > u64::MAX as f64 {
        return Err(anyhow!("Blockbook response {field} is too large"));
    }
    Ok(atoms as u64)
}

fn parse_tx_count(data: &Value) -> u32 {
    let value = data
        .get("txs")
        .or_else(|| data.get("txAppearances"))
        .or_else(|| data.get("txApperances"));
    let count = value.and_then(|value| {
        value
            .as_array()
            .map(|items| items.len() as u64)
            .or_else(|| value.as_u64())
            .or_else(|| value.as_str().and_then(|text| text.parse::<u64>().ok()))
    });
    count
        .map(|count| u32::try_from(count).unwrap_or(u32::MAX))
        .unwrap_or(0)
}

fn parse_u64(value: &Value, field: &str) -> Result<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse::<u64>().ok()))
        .ok_or_else(|| anyhow!("Blockbook response has invalid {field}"))
}

fn valid_txid(txid: &str) -> bool {
    txid.len() == 64 && txid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_utxos(data: &Value) -> Result<Vec<UtxoInfo>> {
    let entries = data
        .as_array()
        .ok_or_else(|| anyhow!("Blockbook UTXO response is not an array"))?;

    entries
        .iter()
        .map(|entry| {
            let txid = entry
                .get("txid")
                .and_then(Value::as_str)
                .filter(|txid| valid_txid(txid))
                .ok_or_else(|| anyhow!("Blockbook UTXO has invalid txid"))?;
            let vout = u32::try_from(parse_u64(
                entry
                    .get("vout")
                    .ok_or_else(|| anyhow!("Blockbook UTXO missing vout"))?,
                "vout",
            )?)
            .map_err(|_| anyhow!("Blockbook UTXO vout is too large"))?;
            let amount = if let Some(satoshis) = entry.get("satoshis") {
                parse_u64(satoshis, "satoshis")?
            } else {
                parse_coin_amount(entry, "value")?
            };
            if amount == 0 {
                return Err(anyhow!("Blockbook UTXO has zero amount"));
            }
            let confirmations = u32::try_from(parse_u64(
                entry
                    .get("confirmations")
                    .ok_or_else(|| anyhow!("Blockbook UTXO missing confirmations"))?,
                "confirmations",
            )?)
            .map_err(|_| anyhow!("Blockbook UTXO confirmation count is too large"))?;

            Ok(UtxoInfo {
                txid: txid.to_string(),
                vout,
                amount,
                confirmations,
            })
        })
        .collect()
}

fn parse_broadcast_response(data: &Value) -> Result<BroadcastResult> {
    if let Some(error) = data.get("error").filter(|error| !error.is_null()) {
        return Ok(BroadcastResult {
            txid: String::new(),
            success: false,
            error: Some(
                error
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| error.to_string()),
            ),
        });
    }

    let txid = data
        .get("result")
        .and_then(Value::as_str)
        .filter(|txid| valid_txid(txid))
        .ok_or_else(|| anyhow!("Blockbook broadcast response has no valid transaction id"))?;
    Ok(BroadcastResult {
        txid: txid.to_string(),
        success: true,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_broadcast_response, parse_coin_amount, parse_tx_count, parse_utxos};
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
        assert_eq!(
            parse_coin_amount(&json!({ "balance": "0.29" }), "balance").unwrap(),
            29_000_000
        );
    }

    #[test]
    fn rejects_missing_or_invalid_amounts_instead_of_returning_zero() {
        assert!(parse_coin_amount(&json!({}), "balance").is_err());
        assert!(parse_coin_amount(&json!({ "balance": "not-a-number" }), "balance").is_err());
        assert!(parse_coin_amount(&json!({ "balance": "-1" }), "balance").is_err());
        assert_eq!(
            parse_coin_amount(
                &json!({ "unconfirmedBalance": "-0.5" }),
                "unconfirmedBalance",
            )
            .unwrap(),
            0
        );
    }

    #[test]
    fn rejects_malformed_utxos_instead_of_creating_zero_value_inputs() {
        assert!(parse_utxos(&json!({ "not": "an array" })).is_err());
        assert!(parse_utxos(&json!([{ "vout": 0, "satoshis": 1, "confirmations": 1 }])).is_err());
    }

    #[test]
    fn parses_valid_utxos_without_losing_coin_precision() {
        let txid = "a".repeat(64);
        let utxos = parse_utxos(&json!([{
            "txid": txid,
            "vout": 2,
            "value": "0.29",
            "confirmations": 4
        }]))
        .unwrap();

        assert_eq!(utxos.len(), 1);
        assert_eq!(utxos[0].amount, 29_000_000);
        assert_eq!(utxos[0].vout, 2);
        assert_eq!(utxos[0].confirmations, 4);
    }

    #[test]
    fn accepts_null_error_with_txid_and_rejects_empty_success_responses() {
        let txid = "b".repeat(64);
        let result = parse_broadcast_response(&json!({
            "error": null,
            "result": txid,
        }))
        .unwrap();
        assert!(result.success);
        assert_eq!(result.txid.len(), 64);
        assert!(parse_broadcast_response(&json!({ "result": "" })).is_err());
        assert!(parse_broadcast_response(&json!({})).is_err());
    }

    #[test]
    fn parses_transaction_count_from_arrays_numbers_and_strings() {
        assert_eq!(parse_tx_count(&json!({ "txs": [{}, {}] })), 2);
        assert_eq!(parse_tx_count(&json!({ "txAppearances": 3 })), 3);
        assert_eq!(parse_tx_count(&json!({ "txApperances": "4" })), 4);
    }
}

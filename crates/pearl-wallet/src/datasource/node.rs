use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::{json, Value};

use super::{AddressInfo, BroadcastResult, FeeEstimate, SourceStatus, SourceType, UtxoInfo};

pub struct NodeClient {
    client: Client,
    url: String,
    auth: (String, String),
}

impl NodeClient {
    pub fn new(url: &str, user: &str, pass: &str) -> Self {
        Self {
            client: Client::new(),
            url: url.to_string(),
            auth: (user.to_string(), pass.to_string()),
        }
    }

    async fn call(&self, method: &str, params: Vec<Value>) -> Result<Value> {
        let request = json!({
            "jsonrpc": "1.0",
            "id": 1,
            "method": method,
            "params": params
        });

        let resp = self
            .client
            .post(&self.url)
            .basic_auth(&self.auth.0, Some(&self.auth.1))
            .json(&request)
            .send()
            .await?;

        let data: Value = resp.json().await?;

        if let Some(error) = data.get("error") {
            if !error.is_null() {
                let msg = error
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown error");
                return Err(anyhow!("RPC error: {}", msg));
            }
        }

        data.get("result")
            .cloned()
            .ok_or_else(|| anyhow!("No result in RPC response"))
    }

    pub async fn get_status(&self) -> Result<SourceStatus> {
        let height = self.get_block_height().await.unwrap_or(0);

        let synced = self
            .call("getsyncprogress", vec![])
            .await
            .ok()
            .and_then(|v| v.get("synced").and_then(|s| s.as_bool()))
            .unwrap_or(false);

        Ok(SourceStatus {
            source_type: SourceType::Node,
            url: self.url.clone(),
            connected: height > 0,
            block_height: height,
            synced,
        })
    }

    pub async fn get_address_info(&self, address: &str) -> Result<AddressInfo> {
        let balance = self
            .call("getreceivedbyaddress", vec![json!(address), json!(1)])
            .await
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);

        let balance_sats = (balance * 100_000_000.0) as u64;

        Ok(AddressInfo {
            address: address.to_string(),
            balance: balance_sats,
            unconfirmed_balance: 0,
            tx_count: 0,
        })
    }

    pub async fn get_utxos(&self, address: &str) -> Result<Vec<UtxoInfo>> {
        let data = self
            .call("listunspent", vec![json!(1), json!(9999999)])
            .await?;

        let utxos = data
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter(|u| u.get("address").and_then(|a| a.as_str()) == Some(address))
            .map(|u| UtxoInfo {
                txid: u
                    .get("txid")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                vout: u.get("vout").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                amount: (u.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100_000_000.0)
                    as u64,
                confirmations: u.get("confirmations").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            })
            .collect();

        Ok(utxos)
    }

    pub async fn estimate_fee(&self) -> Result<FeeEstimate> {
        // Bitcoin Core's estimatefee returns BTC/KB. Convert to sats/vbyte and
        // floor at 1 sat/vbyte.
        let to_satvb = |btc_per_kb: f64| -> f64 { (btc_per_kb * 100_000.0).max(1.0) };

        let low = self
            .call("estimatefee", vec![json!(6)])
            .await
            .ok()
            .and_then(|v| v.as_f64())
            .map(to_satvb)
            .unwrap_or(1.0);

        let medium = self
            .call("estimatefee", vec![json!(3)])
            .await
            .ok()
            .and_then(|v| v.as_f64())
            .map(to_satvb)
            .unwrap_or(2.0);

        let high = self
            .call("estimatefee", vec![json!(1)])
            .await
            .ok()
            .and_then(|v| v.as_f64())
            .map(to_satvb)
            .unwrap_or(10.0);

        Ok(FeeEstimate { low, medium, high })
    }

    pub async fn broadcast(&self, tx_hex: &str) -> Result<BroadcastResult> {
        match self.call("sendrawtransaction", vec![json!(tx_hex)]).await {
            Ok(txid) => Ok(BroadcastResult {
                txid: txid.as_str().unwrap_or("").to_string(),
                success: true,
                error: None,
            }),
            Err(e) => Ok(BroadcastResult {
                txid: String::new(),
                success: false,
                error: Some(e.to_string()),
            }),
        }
    }

    pub async fn get_block_height(&self) -> Result<u64> {
        self.call("getblockcount", vec![])
            .await
            .and_then(|v| v.as_u64().ok_or_else(|| anyhow!("Invalid block count")))
    }
}

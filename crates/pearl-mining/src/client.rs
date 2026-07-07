use crate::error::MiningError;
use crate::mappers::{
    map_blocks, map_connections, map_ledger, map_market_price, map_miner_overview,
    map_pool_summary, map_shares,
};
use crate::types::{
    LedgerEntry, MarketPrice, MinerConnections, MinerOverview, PoolBlockPage, PoolSummary,
    ShareRow,
};

#[derive(Debug, Clone)]
pub struct PearlFortuneClient {
    client: reqwest::Client,
    base_url: String,
}

impl PearlFortuneClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    pub async fn get_connections(
        &self,
        address: &str,
    ) -> Result<MinerConnections, MiningError> {
        let url = format!("{}/miners/{}/connections", self.base_url, address);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(MiningError::Api {
                status: status.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_connections(&value))
    }

    pub async fn get_shares(
        &self,
        address: &str,
        status: Option<&str>,
        page: u32,
        page_size: u32,
    ) -> Result<Vec<ShareRow>, MiningError> {
        let url = format!("{}/miners/{}/shares", self.base_url, address);
        let mut query: Vec<(&str, String)> = vec![
            ("page", page.to_string()),
            ("page_size", page_size.to_string()),
        ];
        if let Some(s) = status {
            query.push(("status", s.to_string()));
        }
        let resp = self
            .client
            .get(&url)
            .query(&query)
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status_code = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status_code.is_success() {
            return Err(MiningError::Api {
                status: status_code.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_shares(&value))
    }

    pub async fn get_ledger(
        &self,
        address: &str,
        page: u32,
        page_size: u32,
    ) -> Result<Vec<LedgerEntry>, MiningError> {
        let url = format!("{}/miners/{}/ledger", self.base_url, address);
        let resp = self
            .client
            .get(&url)
            .query(&[("page", page), ("page_size", page_size)])
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status_code = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status_code.is_success() {
            return Err(MiningError::Api {
                status: status_code.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_ledger(&value))
    }

    /// 拉取矿工聚合视图（余额/待入账/累计入账/小时算力）。
    ///
    /// - `chain = None`：PRL 链，用 `time_window=24h` 查询（保持原行为）。
    /// - `chain = Some("modelos")`：MDL 链，用 `chain=modelos&hours=24&tz_offset_min=480` 查询。
    ///   两条链返回的 `MinerOverview` 结构兼容（MDL 的额外字段被 `#[serde(default)]` 忽略）。
    pub async fn get_miner_overview(
        &self,
        address: &str,
        time_window: &str,
        chain: Option<&str>,
    ) -> Result<MinerOverview, MiningError> {
        let url = format!("{}/miners/{}", self.base_url, address);
        let mut req = self.client.get(&url);
        if let Some(chain) = chain {
            // MDL 链：用 chain/hours/tz_offset_min 查询；hours 从 time_window（如 "24h"）提取数字
            let hours = time_window.trim_end_matches('h');
            req = req.query(&[
                ("chain", chain),
                ("hours", hours),
                ("tz_offset_min", "480"),
            ]);
        } else {
            // PRL 链：用 time_window 查询（保持原行为）
            req = req.query(&[("time_window", time_window)]);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(MiningError::Api {
                status: status.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_miner_overview(&value))
    }

    pub async fn get_summary(&self, time_window: &str) -> Result<PoolSummary, MiningError> {
        let url = format!("{}/summary", self.base_url);
        let resp = self
            .client
            .get(&url)
            .query(&[("time_window", time_window)])
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(MiningError::Api {
                status: status.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_pool_summary(&value))
    }

    pub async fn get_market_price(&self) -> Result<MarketPrice, MiningError> {
        let url = format!("{}/market/price", self.base_url);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(MiningError::Api {
                status: status.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_market_price(&value))
    }

    pub async fn get_blocks(
        &self,
        page: u32,
        page_size: u32,
    ) -> Result<PoolBlockPage, MiningError> {
        let url = format!("{}/blocks", self.base_url);
        let resp = self
            .client
            .get(&url)
            .query(&[("page", page), ("page_size", page_size)])
            .send()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| MiningError::Network(e.to_string()))?;
        if !status.is_success() {
            return Err(MiningError::Api {
                status: status.as_u16(),
                message: text,
            });
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(MiningError::Json)?;
        Ok(map_blocks(&value))
    }
}

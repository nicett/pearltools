use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SourceType {
    Blockbook,
    Node,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceStatus {
    pub source_type: SourceType,
    pub url: String,
    pub connected: bool,
    pub block_height: u64,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressInfo {
    pub address: String,
    pub balance: u64,
    pub unconfirmed_balance: u64,
    pub tx_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UtxoInfo {
    pub txid: String,
    pub vout: u32,
    pub amount: u64,
    pub confirmations: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeEstimate {
    /// All three fields are in sats/vbyte. Datasource implementations are
    /// responsible for converting from their native unit (Blockbook returns
    /// BTC/KB, Bitcoin Core returns BTC/KB as well).
    pub low: f64,
    pub medium: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BroadcastResult {
    pub txid: String,
    pub success: bool,
    pub error: Option<String>,
}

mod blockbook;
mod node;

pub use blockbook::BlockbookClient;
pub use node::NodeClient;

pub enum DataSource {
    Blockbook(BlockbookClient),
    Node(NodeClient),
}

impl DataSource {
    pub async fn get_json(&self, path: &str) -> Result<serde_json::Value> {
        match self {
            DataSource::Blockbook(c) => c.get_json(path).await,
            DataSource::Node(_) => Err(anyhow::anyhow!("get_json not supported for node")),
        }
    }

    pub async fn get_status(&self) -> Result<SourceStatus> {
        match self {
            DataSource::Blockbook(c) => c.get_status().await,
            DataSource::Node(c) => c.get_status().await,
        }
    }

    pub async fn get_address_info(&self, address: &str) -> Result<AddressInfo> {
        match self {
            DataSource::Blockbook(c) => c.get_address_info(address).await,
            DataSource::Node(c) => c.get_address_info(address).await,
        }
    }

    pub async fn get_utxos(&self, address: &str) -> Result<Vec<UtxoInfo>> {
        match self {
            DataSource::Blockbook(c) => c.get_utxos(address).await,
            DataSource::Node(c) => c.get_utxos(address).await,
        }
    }

    pub async fn estimate_fee(&self) -> Result<FeeEstimate> {
        match self {
            DataSource::Blockbook(c) => c.estimate_fee().await,
            DataSource::Node(c) => c.estimate_fee().await,
        }
    }

    pub async fn broadcast(&self, tx_hex: &str) -> Result<BroadcastResult> {
        match self {
            DataSource::Blockbook(c) => c.broadcast(tx_hex).await,
            DataSource::Node(c) => c.broadcast(tx_hex).await,
        }
    }

    pub async fn get_block_height(&self) -> Result<u64> {
        match self {
            DataSource::Blockbook(c) => c.get_block_height().await,
            DataSource::Node(c) => c.get_block_height().await,
        }
    }
}

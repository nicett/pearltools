use serde::{Deserialize, Serialize};

use crate::coin::Coin;
use crate::datasource::{BlockbookClient, DataSource, NodeClient, SourceType};
use crate::error::WalletError;
use crate::state::WalletState;
use pearl_system::secrets::{SecretStore, NODE_RPC_PASS};

#[derive(Deserialize)]
pub struct SwitchSourceRequest {
    pub source_type: String,
}

#[derive(Serialize)]
pub struct SourceResponse {
    pub current: String,
    pub available: Vec<String>,
    pub status: Option<SourceStatusResponse>,
}

#[derive(Serialize)]
pub struct SourceStatusResponse {
    pub source_type: String,
    pub url: String,
    pub connected: bool,
    pub block_height: u64,
    pub synced: bool,
}

pub async fn get_source(state: &WalletState) -> Result<SourceResponse, WalletError> {
    let source_type = state.source_type.lock().unwrap().clone();
    let source = state.data_source.lock().unwrap().clone();

    let status = source
        .get_status()
        .await
        .ok()
        .map(|s| SourceStatusResponse {
            source_type: format!("{:?}", s.source_type),
            url: s.url,
            connected: s.connected,
            block_height: s.block_height,
            synced: s.synced,
        });

    Ok(SourceResponse {
        current: format!("{:?}", source_type),
        available: vec!["blockbook".to_string(), "node".to_string()],
        status,
    })
}

pub async fn switch_source(
    state: &WalletState,
    req: SwitchSourceRequest,
) -> Result<SourceResponse, WalletError> {
    let new_type = match req.source_type.as_str() {
        "blockbook" => SourceType::Blockbook,
        "node" => SourceType::Node,
        _ => {
            let source_type = state.source_type.lock().unwrap().clone();
            return Ok(SourceResponse {
                current: format!("{:?}", source_type),
                available: vec!["blockbook".to_string(), "node".to_string()],
                status: None,
            });
        }
    };

    let mainnet_url = {
        let active_coin = *state.active_coin.lock().unwrap();
        let cfg = state.config.lock().unwrap();
        match active_coin {
            Coin::Prl => cfg.blockbook.mainnet_url.clone(),
            Coin::Mdl => cfg.mdl.blockbook.mainnet_url.clone(),
        }
    };
    let (node_url, node_user) = {
        let cfg = state.config.lock().unwrap();
        (cfg.node.url.clone(), cfg.node.user.clone())
    };
    let node_pass = SecretStore::new()
        .get(NODE_RPC_PASS)
        .ok()
        .flatten()
        .unwrap_or_default();
    let new_source: std::sync::Arc<DataSource> = match &new_type {
        SourceType::Blockbook => {
            std::sync::Arc::new(DataSource::Blockbook(BlockbookClient::new(&mainnet_url)))
        }
        SourceType::Node => std::sync::Arc::new(DataSource::Node(NodeClient::new(
            &node_url, &node_user, &node_pass,
        ))),
    };

    {
        let mut source = state.data_source.lock().unwrap();
        *source = new_source;
    }
    {
        let mut source_type = state.source_type.lock().unwrap();
        *source_type = new_type.clone();
    }

    let source = state.data_source.lock().unwrap().clone();
    let status = source
        .get_status()
        .await
        .ok()
        .map(|s| SourceStatusResponse {
            source_type: format!("{:?}", s.source_type),
            url: s.url,
            connected: s.connected,
            block_height: s.block_height,
            synced: s.synced,
        });

    Ok(SourceResponse {
        current: format!("{:?}", new_type),
        available: vec!["blockbook".to_string(), "node".to_string()],
        status,
    })
}

use crate::coin::Coin;
use crate::datasource::{BlockbookClient, DataSource, NodeClient, SourceType};
use pearl_system::config::AppConfig;
use pearl_system::secrets::{SecretStore, NODE_RPC_PASS};
use std::sync::Mutex;

/// 钱包模块的共享状态（由 Tauri manage 管理）。
///
/// 锁获取顺序约定（避免死锁）：
///   active_coin → source_type → config → data_source
/// 所有 public 方法必须遵守此顺序，不得嵌套持有外层锁后再获取内层。
pub struct WalletState {
    pub config: Mutex<AppConfig>,
    pub data_source: Mutex<std::sync::Arc<DataSource>>,
    pub source_type: Mutex<SourceType>,
    pub active_coin: Mutex<Coin>,
    /// Serializes transaction construction and broadcast so manual sends and
    /// automation cannot select the same UTXOs concurrently.
    pub transaction_lock: tokio::sync::Mutex<()>,
}

impl WalletState {
    /// 从 AppConfig 创建。节点 RPC 密码从 SecretStore 读取（缺失时为空串）。
    /// 默认 active_coin = Coin::Prl，保持与历史 PRL 钱包行为一致。
    pub fn from_config(config: AppConfig) -> Self {
        let source_type = if config.blockbook.mainnet_url.is_empty() {
            SourceType::Node
        } else {
            SourceType::Blockbook
        };
        let node_pass = SecretStore::new()
            .get(NODE_RPC_PASS)
            .ok()
            .flatten()
            .unwrap_or_default();
        let data_source = match source_type {
            SourceType::Blockbook => std::sync::Arc::new(DataSource::Blockbook(
                BlockbookClient::new(&config.blockbook.mainnet_url),
            )),
            SourceType::Node => std::sync::Arc::new(DataSource::Node(NodeClient::new(
                &config.node.url,
                &config.node.user,
                &node_pass,
            ))),
        };
        Self {
            config: Mutex::new(config),
            data_source: Mutex::new(data_source),
            source_type: Mutex::new(source_type),
            active_coin: Mutex::new(Coin::Prl),
            transaction_lock: tokio::sync::Mutex::new(()),
        }
    }

    /// 取当前 coin 的 blockbook base_url（从 AppConfig 取对应币子节）。
    pub fn blockbook_url(&self) -> String {
        let active_coin = *self.active_coin.lock().unwrap();
        // 先释放 active_coin 锁，再 lock config，避免与 switch_coin 产生锁顺序请求
        let cfg = self.config.lock().unwrap();
        match active_coin {
            Coin::Prl => cfg.blockbook.mainnet_url.clone(),
            Coin::Mdl => cfg.mdl.blockbook.mainnet_url.clone(),
        }
    }

    /// 切币：更新 active_coin 并按新币重建 Blockbook 数据源。返回新 coin。
    /// 仅当当前 source_type=Blockbook 时重建；Node 模式下 Blockbook URL 切换无意义（节点是全局的）。
    pub fn switch_coin(&self, coin: Coin) -> Result<Coin, Box<dyn std::error::Error>> {
        let new_source: std::sync::Arc<DataSource> = {
            let source_type = self.source_type.lock().unwrap().clone();
            match source_type {
                SourceType::Blockbook => {
                    let base_url = {
                        let cfg = self.config.lock().unwrap();
                        match coin {
                            Coin::Prl => cfg.blockbook.mainnet_url.clone(),
                            Coin::Mdl => cfg.mdl.blockbook.mainnet_url.clone(),
                        }
                    };
                    std::sync::Arc::new(DataSource::Blockbook(BlockbookClient::new(&base_url)))
                }
                SourceType::Node => {
                    // Node 模式：数据源全局（不按 coin 切），但 active_coin 仍需更新
                    self.data_source.lock().unwrap().clone()
                }
            }
        };
        *self.data_source.lock().unwrap() = new_source;
        *self.active_coin.lock().unwrap() = coin;
        Ok(coin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_urls(prl: &str, mdl: &str) -> WalletState {
        let mut cfg = AppConfig::default_config();
        cfg.blockbook.mainnet_url = prl.to_string();
        cfg.mdl.blockbook.mainnet_url = mdl.to_string();
        WalletState::from_config(cfg)
    }

    #[test]
    fn defaults_to_prl() {
        let s = state_with_urls("https://p", "https://m");
        assert_eq!(*s.active_coin.lock().unwrap(), Coin::Prl);
        assert_eq!(s.blockbook_url(), "https://p");
    }

    #[test]
    fn switch_to_mdl_updates_url() {
        let s = state_with_urls("https://p", "https://m");
        s.switch_coin(Coin::Mdl).unwrap();
        assert_eq!(*s.active_coin.lock().unwrap(), Coin::Mdl);
        assert_eq!(s.blockbook_url(), "https://m");
    }

    #[test]
    fn switch_back_to_prl_restores_url() {
        let s = state_with_urls("https://p", "https://m");
        s.switch_coin(Coin::Mdl).unwrap();
        s.switch_coin(Coin::Prl).unwrap();
        assert_eq!(s.blockbook_url(), "https://p");
    }
}

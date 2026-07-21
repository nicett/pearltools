use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    pub wallet: WalletConfig,
    pub blockbook: BlockbookConfig,
    pub node: NodeConfig,
    pub exchange: ExchangeConfig,
    pub mining: MiningConfig,
    #[serde(default = "MdlConfig::default")]
    pub mdl: MdlConfig,
    #[serde(default = "true_fn")]
    pub setup_completed: bool,
}

fn true_fn() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MdlConfig {
    pub blockbook: BlockbookConfig,
}

impl Default for MdlConfig {
    fn default() -> Self {
        Self {
            blockbook: BlockbookConfig {
                mainnet_url: "https://explorer.modeloslab.xyz".to_string(),
                testnet_url: "".to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedAddress {
    pub label: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WalletConfig {
    pub data_dir: String,
    #[serde(default)]
    pub saved_addresses: Vec<SavedAddress>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlockbookConfig {
    pub mainnet_url: String,
    pub testnet_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodeConfig {
    pub url: String,
    pub user: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExchangeConfig {
    pub safetrade: SafetradeConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SafetradeConfig {
    pub enabled: bool,
    pub rest_url: String,
    pub ws_url: String,
    pub default_market: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MiningConfig {
    pub pools: Vec<PoolConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PoolConfig {
    pub id: String,
    pub label: String,
    pub base_url: String,
    pub enabled: bool,
    pub poll_interval_sec: u64,
    pub default_address: String,
}

impl AppConfig {
    pub fn default_config() -> Self {
        let data_dir = dirs::data_dir()
            .map(|p| p.join("pearltools").to_string_lossy().to_string())
            .unwrap_or_else(|| "~/.local/share/pearltools".to_string());

        Self {
            wallet: WalletConfig {
                data_dir,
                saved_addresses: vec![],
            },
            blockbook: BlockbookConfig {
                mainnet_url: "https://blockbook.pearlresearch.ai".to_string(),
                testnet_url: "http://blockbook.testnet.testnet.pearlresearch.ai".to_string(),
            },
            node: NodeConfig {
                url: "http://127.0.0.1:44207".to_string(),
                user: "rpcuser".to_string(),
            },
            exchange: ExchangeConfig {
                safetrade: SafetradeConfig {
                    enabled: false,
                    rest_url: "https://safe.trade/api/v2".to_string(),
                    ws_url: "wss://safe.trade/api/v2".to_string(),
                    default_market: "prlusdt".to_string(),
                },
            },
            mining: MiningConfig {
                pools: vec![PoolConfig {
                    id: "pearl_fortune".to_string(),
                    label: "Pearl Fortune".to_string(),
                    base_url: "https://pearlfortune.org/api/v1".to_string(),
                    enabled: true,
                    poll_interval_sec: 15,
                    default_address: "".to_string(),
                }],
            },
            mdl: MdlConfig::default(),
            setup_completed: false,
        }
    }
}

use crate::error::SystemError;
use std::fs;
use std::path::{Path, PathBuf};

impl AppConfig {
    /// 真实配置文件路径（跨平台）。
    pub fn config_path() -> Result<PathBuf, SystemError> {
        let base =
            dirs::config_dir().ok_or_else(|| SystemError::Config("无法确定配置目录".into()))?;
        Ok(base.join("pearltools").join("config.toml"))
    }

    /// 确保配置目录存在。
    pub fn ensure_config_dir() -> Result<PathBuf, SystemError> {
        let path = Self::config_path()?;
        let dir = path
            .parent()
            .ok_or_else(|| SystemError::Config("配置路径无父目录".into()))?;
        fs::create_dir_all(dir)?;
        Ok(dir.to_path_buf())
    }

    /// 从默认路径加载；文件不存在则返回默认值。
    pub fn load() -> Result<Self, SystemError> {
        let path = Self::config_path()?;
        Self::load_from(&path)
    }

    /// 保存到默认路径，权限 0600（Unix）。
    pub fn save(&self) -> Result<(), SystemError> {
        let path = Self::config_path()?;
        Self::save_to(self, &path)
    }

    /// 从指定路径加载（测试用）。
    pub fn load_from(path: &Path) -> Result<Self, SystemError> {
        if !path.exists() {
            return Ok(Self::default_config());
        }
        let content = fs::read_to_string(path)?;
        if content.trim().is_empty() {
            return Ok(Self::default_config());
        }
        let cfg: AppConfig = toml::from_str(&content)?;
        Ok(cfg)
    }

    /// 保存到指定路径（测试用），权限 0600（Unix）。
    pub fn save_to(cfg: &Self, path: &Path) -> Result<(), SystemError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(cfg)?;
        fs::write(path, content)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_config_without_mdl_section() {
        let toml = r#"
[wallet]
data_dir = "/tmp"

[blockbook]
mainnet_url = "https://x"
testnet_url = ""

[node]
url = "http://127.0.0.1:1"
user = "u"

[exchange]
[exchange.safetrade]
enabled = false
rest_url = "x"
ws_url = "x"
default_market = "x"

[mining]
[[mining.pools]]
id = "x"
label = "x"
base_url = "x"
enabled = true
poll_interval_sec = 1
default_address = ""
setup_completed = false
"#;
        let cfg: AppConfig = toml::from_str(toml).unwrap();
        assert_eq!(
            cfg.mdl.blockbook.mainnet_url,
            "https://explorer.modeloslab.xyz"
        );
    }
}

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
    #[serde(default)]
    pub automation: AutomationConfig,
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

/// Persistent, non-secret automation settings. API credentials remain in the
/// operating-system keychain; this file only describes what may be executed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct AutomationConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub start_on_launch: bool,
    #[serde(default)]
    pub keep_running_in_tray: bool,
    #[serde(default)]
    pub rules: Vec<AutomationRule>,
    #[serde(default)]
    pub history: Vec<AutomationEvent>,
    #[serde(default)]
    pub check_history: Vec<AutomationEvent>,
    #[serde(default)]
    pub last_check_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutomationRule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "true_fn")]
    pub needs_confirmation: bool,
    pub trigger_amount: String,
    pub amount_mode: AutomationAmountMode,
    /// Required for every rule. It is applied after amount-mode calculation.
    pub max_amount: String,
    /// Decimal places retained for the final submitted amount. Values are
    /// truncated, never rounded up. Legacy rules default to 8.
    #[serde(default = "default_amount_precision")]
    pub amount_precision: u32,
    pub action: AutomationAction,
    #[serde(default)]
    pub pending_operation: Option<AutomationPendingOperation>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub stats: AutomationRuleStats,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AutomationAmountMode {
    AllAvailable,
    KeepReserve { reserve_amount: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AutomationAction {
    WalletTransfer {
        wallet_id: String,
        coin: String,
        destination: String,
        #[serde(default = "default_fee_rate")]
        fee_rate: f64,
    },
    MarketSell {
        market: String,
    },
    ExchangeWithdraw {
        currency: String,
        beneficiary_id: i64,
        blockchain_key: String,
    },
}

fn default_fee_rate() -> f64 {
    2.0
}

fn default_amount_precision() -> u32 {
    8
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutomationPendingOperation {
    pub operation_type: String,
    pub remote_id: String,
    pub submitted_at: String,
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub amount: Option<String>,
    #[serde(default)]
    pub fee: Option<String>,
    #[serde(default)]
    pub quote_asset: Option<String>,
    #[serde(default)]
    pub quote_amount: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutomationRuleStats {
    #[serde(default)]
    pub success_count: u64,
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default = "zero_string")]
    pub total_amount: String,
    #[serde(default)]
    pub quote_asset: Option<String>,
    #[serde(default = "zero_string")]
    pub total_quote_amount: String,
    #[serde(default)]
    pub quote_amount_count: u64,
    #[serde(default = "zero_string")]
    pub total_fee: String,
    #[serde(default)]
    pub last_success_at: Option<String>,
}

impl Default for AutomationRuleStats {
    fn default() -> Self {
        Self {
            success_count: 0,
            asset: None,
            total_amount: zero_string(),
            quote_asset: None,
            total_quote_amount: zero_string(),
            quote_amount_count: 0,
            total_fee: zero_string(),
            last_success_at: None,
        }
    }
}

fn zero_string() -> String {
    "0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutomationEvent {
    pub id: String,
    pub rule_id: String,
    pub level: String,
    pub message: String,
    pub created_at: String,
    #[serde(default)]
    pub remote_id: Option<String>,
    #[serde(default)]
    pub operation_type: Option<String>,
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub amount: Option<String>,
    #[serde(default)]
    pub fee: Option<String>,
    #[serde(default)]
    pub quote_asset: Option<String>,
    #[serde(default)]
    pub quote_amount: Option<String>,
}

impl AutomationRule {
    pub fn validate(&self) -> Result<(), String> {
        use std::str::FromStr;
        let trigger = rust_decimal::Decimal::from_str(self.trigger_amount.trim())
            .map_err(|_| "触发阈值必须是有效数字".to_string())?;
        let max = rust_decimal::Decimal::from_str(self.max_amount.trim())
            .map_err(|_| "单次最大执行额必须是有效数字".to_string())?;
        if trigger <= rust_decimal::Decimal::ZERO || max <= rust_decimal::Decimal::ZERO {
            return Err("触发阈值和单次最大执行额必须大于 0".to_string());
        }
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("规则名称不能为空".to_string());
        }
        if self.amount_precision > 8 {
            return Err("执行金额精度必须在 0 到 8 位小数之间".to_string());
        }
        if let AutomationAmountMode::KeepReserve { reserve_amount } = &self.amount_mode {
            let reserve = rust_decimal::Decimal::from_str(reserve_amount.trim())
                .map_err(|_| "保留余额必须是有效数字".to_string())?;
            if reserve < rust_decimal::Decimal::ZERO || trigger <= reserve {
                return Err("启用保留余额时，触发阈值必须大于保留余额".to_string());
            }
        }
        match &self.action {
            AutomationAction::WalletTransfer {
                wallet_id,
                coin,
                destination,
                fee_rate,
            } => {
                if wallet_id.trim().is_empty() || destination.trim().is_empty() {
                    return Err("钱包和目标地址不能为空".to_string());
                }
                if coin != "prl" && coin != "mdl" {
                    return Err("钱包规则仅支持 PRL 或 MDL".to_string());
                }
                if !fee_rate.is_finite() || *fee_rate < 1.0 || *fee_rate > 1_000.0 {
                    return Err("手续费率必须在 1 到 1000 sat/vB 之间".to_string());
                }
            }
            AutomationAction::MarketSell { market } => {
                if market != "prlusdt" && market != "mdlusdt" {
                    return Err("首版仅支持 PRL/USDT 或 MDL/USDT 市价卖出".to_string());
                }
            }
            AutomationAction::ExchangeWithdraw {
                currency,
                beneficiary_id,
                blockchain_key,
            } => {
                if !matches!(currency.as_str(), "prl" | "mdl" | "usdt")
                    || *beneficiary_id <= 0
                    || blockchain_key.trim().is_empty()
                {
                    return Err("提现币种、白名单地址或链标识无效".to_string());
                }
            }
        }
        Ok(())
    }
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
            automation: AutomationConfig::default(),
        }
    }
}

use crate::error::SystemError;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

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
        match Self::load_existing(path) {
            Ok(config) => Ok(config),
            Err(primary_error) => {
                let backup = backup_path(path);
                if backup.exists() {
                    if let Ok(config) = Self::load_existing(&backup) {
                        return Ok(config);
                    }
                }
                Err(primary_error)
            }
        }
    }

    /// 保存到指定路径（测试用），权限 0600（Unix）。
    pub fn save_to(cfg: &Self, path: &Path) -> Result<(), SystemError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(cfg)?;
        if path.exists() {
            if let Ok(existing) = fs::read(path) {
                if std::str::from_utf8(&existing)
                    .ok()
                    .and_then(|value| toml::from_str::<AppConfig>(value).ok())
                    .is_some()
                {
                    atomic_write(&backup_path(path), &existing)?;
                }
            }
        }
        atomic_write(path, content.as_bytes())?;
        Ok(())
    }

    fn load_existing(path: &Path) -> Result<Self, SystemError> {
        let content = fs::read_to_string(path)?;
        if content.trim().is_empty() {
            return Err(SystemError::Config("配置文件为空".into()));
        }
        Ok(toml::from_str(&content)?)
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("config.toml");
    path.with_file_name(format!("{file_name}.bak"))
}

fn atomic_write(path: &Path, content: &[u8]) -> Result<(), SystemError> {
    let parent = path
        .parent()
        .ok_or_else(|| SystemError::Config("配置路径无父目录".into()))?;
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(content)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| SystemError::Io(error.error))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        fs::File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = parent;
    }
    Ok(())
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

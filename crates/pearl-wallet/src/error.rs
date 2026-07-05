use thiserror::Error;

#[derive(Debug, Error)]
pub enum WalletError {
    #[error("钱包未找到: {0}")]
    NotFound(String),

    #[error("钱包已存在: {0}")]
    Exists(String),

    #[error("无效助记词: {0}")]
    InvalidMnemonic(String),

    #[error("RPC 错误: {0}")]
    Rpc(String),

    #[error("签名错误: {0}")]
    Signing(String),

    #[error("无效地址: {0}")]
    InvalidAddress(String),

    #[error("余额不足: 需要 {needed}, 可用 {available}")]
    InsufficientFunds { needed: f64, available: f64 },

    #[error("节点未连接: {0}")]
    NodeNotConnected(String),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("内部错误: {0}")]
    Internal(#[from] anyhow::Error),
}

impl serde::Serialize for WalletError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("WalletError", 2)?;
        let (kind, msg): (&str, String) = match self {
            Self::NotFound(m) => ("not_found", m.clone()),
            Self::Exists(m) => ("exists", m.clone()),
            Self::InvalidMnemonic(m) => ("invalid_mnemonic", m.clone()),
            Self::Rpc(m) => ("rpc", m.clone()),
            Self::Signing(m) => ("signing", m.clone()),
            Self::InvalidAddress(m) => ("invalid_address", m.clone()),
            Self::InsufficientFunds { .. } => ("insufficient_funds", self.to_string()),
            Self::NodeNotConnected(m) => ("node_not_connected", m.clone()),
            Self::Io(m) => ("io", m.to_string()),
            Self::Internal(m) => ("internal", m.to_string()),
        };
        s.serialize_field("kind", kind)?;
        s.serialize_field("message", &msg)?;
        s.end()
    }
}

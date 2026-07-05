use thiserror::Error;

#[derive(Debug, Error)]
pub enum MiningError {
    #[error("矿池 API 错误 {status}: {message}")]
    Api { status: u16, message: String },

    #[error("网络错误: {0}")]
    Network(String),

    #[error("JSON 解析错误: {0}")]
    Json(#[from] serde_json::Error),

    #[error("内部错误: {0}")]
    Internal(#[from] anyhow::Error),
}

impl serde::Serialize for MiningError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("MiningError", 2)?;
        match self {
            Self::Api { status, message } => {
                s.serialize_field("kind", "api")?;
                s.serialize_field("message", message)?;
                s.serialize_field("status", status)?;
            }
            Self::Network(m) => {
                s.serialize_field("kind", "network")?;
                s.serialize_field("message", m)?;
            }
            Self::Json(m) => {
                s.serialize_field("kind", "json")?;
                s.serialize_field("message", &m.to_string())?;
            }
            Self::Internal(m) => {
                s.serialize_field("kind", "internal")?;
                s.serialize_field("message", &m.to_string())?;
            }
        }
        s.end()
    }
}

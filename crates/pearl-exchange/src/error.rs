use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExchangeError {
    #[error("鉴权失败: {0}")]
    Auth(String),

    #[error("API 错误 {status}: {message}")]
    Api {
        status: u16,
        message: String,
        body: Option<serde_json::Value>,
    },

    #[error("网络错误: {0}")]
    Network(String),

    #[error("WebSocket 错误: {0}")]
    Ws(String),

    #[error("JSON 解析错误: {0}")]
    Json(#[from] serde_json::Error),

    #[error("内部错误: {0}")]
    Internal(#[from] anyhow::Error),

    #[error("校验失败: {0}")]
    Validation(String),
}

impl serde::Serialize for ExchangeError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("ExchangeError", 3)?;
        match self {
            Self::Auth(m) => {
                s.serialize_field("kind", "auth")?;
                s.serialize_field("message", m)?;
            }
            Self::Api {
                status, message, ..
            } => {
                s.serialize_field("kind", "api")?;
                s.serialize_field("message", message)?;
                s.serialize_field("status", status)?;
            }
            Self::Network(m) => {
                s.serialize_field("kind", "network")?;
                s.serialize_field("message", m)?;
            }
            Self::Ws(m) => {
                s.serialize_field("kind", "ws")?;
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
            Self::Validation(m) => {
                s.serialize_field("kind", "validation")?;
                s.serialize_field("message", m)?;
            }
        }
        s.end()
    }
}

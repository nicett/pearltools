use thiserror::Error;

#[derive(Debug, Error)]
pub enum SystemError {
    #[error("配置错误: {0}")]
    Config(String),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("密钥存储错误: {0}")]
    Keyring(String),

    #[error("TOML 解析错误: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error("TOML 序列化错误: {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

impl serde::Serialize for SystemError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("SystemError", 2)?;
        let (kind, msg): (&str, String) = match self {
            Self::Config(m) => ("config", m.clone()),
            Self::Io(m) => ("io", m.to_string()),
            Self::Keyring(m) => ("keyring", m.clone()),
            Self::TomlParse(m) => ("toml_parse", m.to_string()),
            Self::TomlSerialize(m) => ("toml_serialize", m.to_string()),
        };
        s.serialize_field("kind", kind)?;
        s.serialize_field("message", &msg)?;
        s.end()
    }
}

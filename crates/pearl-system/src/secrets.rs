use crate::error::SystemError;
use std::collections::HashMap;
use std::sync::Mutex;

/// 敏感凭据的 key 常量。
pub const SAFETRADE_API_KEY: &str = "safetrade_api_key";
pub const SAFETRADE_API_SECRET: &str = "safetrade_api_secret";
pub const NODE_RPC_PASS: &str = "node_rpc_pass";

const SERVICE_NAME: &str = "pearltools";

/// 密钥存储抽象：生产用 OS keychain，测试/无 keychain 环境用内存。
pub struct SecretStore {
    backend: SecretBackend,
}

enum SecretBackend {
    Keyring,
    Memory(Mutex<HashMap<String, String>>),
}

impl SecretStore {
    /// 生产构造：走 OS keychain。
    pub fn new() -> Self {
        Self {
            backend: SecretBackend::Keyring,
        }
    }

    /// 测试/fallback：走内存 HashMap。
    pub fn in_memory() -> Self {
        Self {
            backend: SecretBackend::Memory(Mutex::new(HashMap::new())),
        }
    }

    pub fn set(&self, key: &str, value: &str) -> Result<(), SystemError> {
        match &self.backend {
            SecretBackend::Memory(m) => {
                m.lock().unwrap().insert(key.to_string(), value.to_string());
                Ok(())
            }
            SecretBackend::Keyring => {
                let entry = keyring::Entry::new(SERVICE_NAME, key)
                    .map_err(|e| SystemError::Keyring(e.to_string()))?;
                entry
                    .set_password(value)
                    .map_err(|e| SystemError::Keyring(e.to_string()))
            }
        }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>, SystemError> {
        match &self.backend {
            SecretBackend::Memory(m) => Ok(m.lock().unwrap().get(key).cloned()),
            SecretBackend::Keyring => {
                let entry = keyring::Entry::new(SERVICE_NAME, key)
                    .map_err(|e| SystemError::Keyring(e.to_string()))?;
                match entry.get_password() {
                    Ok(v) => Ok(Some(v)),
                    Err(keyring::Error::NoEntry) => Ok(None),
                    Err(e) => Err(SystemError::Keyring(e.to_string())),
                }
            }
        }
    }

    pub fn delete(&self, key: &str) -> Result<(), SystemError> {
        match &self.backend {
            SecretBackend::Memory(m) => {
                m.lock().unwrap().remove(key);
                Ok(())
            }
            SecretBackend::Keyring => {
                let entry = keyring::Entry::new(SERVICE_NAME, key)
                    .map_err(|e| SystemError::Keyring(e.to_string()))?;
                match entry.delete_credential() {
                    Ok(()) => Ok(()),
                    Err(keyring::Error::NoEntry) => Ok(()),
                    Err(e) => Err(SystemError::Keyring(e.to_string())),
                }
            }
        }
    }
}

impl Default for SecretStore {
    fn default() -> Self {
        Self::new()
    }
}

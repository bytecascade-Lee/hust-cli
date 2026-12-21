//! 系统凭据库存储（Windows 凭据管理器 / macOS 钥匙串 / Secret Service）

use credential_keeper::SecretStore as KeeperStore;
use credential_keeper::secrecy::SecretString;

use crate::auth::store::{Backend, CredentialStore, StoreError};

pub const KEYRING_SERVICE: &str = "com.serene.hust-cli-rs";

pub struct KeyringStore {
    inner: credential_keeper::Store,
}

impl KeyringStore {
    pub fn open() -> Result<Self, StoreError> {
        let inner = credential_keeper::open(KEYRING_SERVICE)
            .map_err(|e| StoreError::Unavailable(e.to_string()))?;
        Ok(Self { inner })
    }
}

impl CredentialStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<SecretString>, StoreError> {
        self.inner.get(key).map_err(map_secret_error)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.inner.set(key, value).map_err(map_secret_error)
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.inner.delete(key).map_err(map_secret_error)
    }

    fn backend(&self) -> Backend {
        Backend::Keyring
    }
}

fn map_secret_error(err: credential_keeper::SecretError) -> StoreError {
    use credential_keeper::SecretError;
    match err {
        SecretError::ValueTooLong { len, limit } => StoreError::ValueTooLong { len, limit },
        other => StoreError::Backend(other.to_string()),
    }
}

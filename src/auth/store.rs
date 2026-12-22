//! 凭据存储：文件与系统凭据库

pub mod file;
pub mod keyring;

use std::fmt;
use std::path::Path;

use credential_keeper::secrecy::SecretString;

use crate::auth::session::SESSION_KEY;
use crate::config::CredentialStoreKind;
use crate::error::AppError;
use file::FileStore;
use keyring::KeyringStore;

/// 实际生效的凭据存储后端
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    File,
    Keyring,
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Backend::File => f.write_str("文件"),
            Backend::Keyring => f.write_str("系统凭据库"),
        }
    }
}

#[derive(Debug)]
pub enum StoreError {
    Unavailable(String),
    ValueTooLong { len: usize, limit: usize },
    Backend(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Unavailable(message) => write!(f, "{message}"),
            StoreError::ValueTooLong { len, limit } => {
                write!(f, "凭证值过长（{len} 字节，上限 {limit} 字节）")
            }
            StoreError::Backend(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for StoreError {}

pub trait CredentialStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<SecretString>, StoreError>;
    fn set(&self, key: &str, value: &str) -> Result<(), StoreError>;
    fn delete(&self, key: &str) -> Result<(), StoreError>;
    fn backend(&self) -> Backend;
}

/// 将存储层错误转换为应用错误
pub fn to_app_error(err: StoreError) -> AppError {
    match err {
        StoreError::ValueTooLong { len, limit } => AppError::config(format!(
            "凭证值过长（{len} 字节，系统凭据库上限 {limit} 字节）"
        ))
        .with_hint("可使用 --credential-store file 将会话保存到文件"),
        other => AppError::config(format!("凭据存储错误：{other}")),
    }
}

pub struct OpenedStore {
    pub store: Box<dyn CredentialStore>,
    pub warning: Option<String>,
}

/// 按配置打开凭据存储；`auto` 模式下系统凭据库不可用时回退到文件存储
pub fn open(kind: CredentialStoreKind, config_dir: &Path) -> Result<OpenedStore, AppError> {
    match kind {
        CredentialStoreKind::File => Ok(OpenedStore {
            store: Box::new(FileStore::new(config_dir)),
            warning: None,
        }),
        CredentialStoreKind::Keyring => {
            let store = KeyringStore::open().map_err(to_app_error)?;
            Ok(OpenedStore {
                store: Box::new(store),
                warning: None,
            })
        }
        CredentialStoreKind::Auto => {
            let fallback = |reason: String| {
                let file = FileStore::new(config_dir);
                let warning = format!(
                    "系统凭据库不可用（{reason}），已回退到文件存储：{}",
                    file.path().display()
                );
                OpenedStore {
                    store: Box::new(file),
                    warning: Some(warning),
                }
            };
            match KeyringStore::open() {
                Ok(store) => {
                    // 探测读取：键不存在返回 Ok(None) 属正常，任何错误说明后端不可用
                    match store.get(SESSION_KEY) {
                        Ok(_) => Ok(OpenedStore {
                            store: Box::new(store),
                            warning: None,
                        }),
                        Err(err) => Ok(fallback(err.to_string())),
                    }
                }
                Err(err) => Ok(fallback(err.to_string())),
            }
        }
    }
}

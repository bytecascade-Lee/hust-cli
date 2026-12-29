//! 凭据存储：本地文件

pub mod file;

use std::fmt;

use secrecy::SecretString;

use crate::error::AppError;

#[derive(Debug)]
pub enum StoreError {
    Backend(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Backend(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for StoreError {}

pub trait CredentialStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<SecretString>, StoreError>;
    fn set(&self, key: &str, value: &str) -> Result<(), StoreError>;
    fn delete(&self, key: &str) -> Result<(), StoreError>;
}

/// 将存储层错误转换为应用错误
pub fn to_app_error(err: StoreError) -> AppError {
    AppError::config(format!("凭据存储错误：{err}"))
}

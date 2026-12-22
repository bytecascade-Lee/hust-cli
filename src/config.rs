//! 配置：数据目录、凭据存储选择与本地应用配置

pub mod app_info;
pub mod electricity;
pub mod mode;

use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use electricity::ElectricityConfig;

/// 凭据存储后端
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CredentialStoreKind {
    /// 优先使用系统凭据库，不可用时回退到文件存储
    Auto,
    /// 数据目录下的明文 JSON 文件
    File,
    /// 系统凭据管理器（Windows 凭据管理器 / macOS 钥匙串 / Secret Service）
    Keyring,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub credential_store: CredentialStoreKind,
}

impl Config {
    pub fn resolve(cli_kind: Option<CredentialStoreKind>) -> Result<Self, AppError> {
        let data_dir = resolve_data_dir()?;
        let credential_store = match cli_kind {
            Some(kind) => kind,
            // 开发阶段默认落项目 data 目录；发布构建默认优先系统凭据库
            None if !mode::IS_PROD => CredentialStoreKind::File,
            None => CredentialStoreKind::Auto,
        };
        Ok(Self {
            data_dir,
            credential_store,
        })
    }
}

/// 应用本地配置
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub balance: BalanceConfig,
}

/// balance 相关配置
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electricity: Option<ElectricityConfig>,
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.json")
}

/// 读取应用配置；文件不存在时返回默认配置
pub fn load_config(data_dir: &Path) -> Result<AppConfig, AppError> {
    let path = config_path(data_dir);
    match std::fs::read(&path) {
        Ok(bytes) => {
            if bytes.iter().all(u8::is_ascii_whitespace) {
                return Ok(AppConfig::default());
            }
            serde_json::from_slice(&bytes).map_err(|e| {
                AppError::config(format!("配置文件 {} 不是有效的 JSON：{e}", path.display()))
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(AppConfig::default()),
        Err(error) => Err(AppError::config(format!(
            "读取配置文件 {} 失败：{error}",
            path.display()
        ))),
    }
}

/// 原子写入应用配置
pub fn save_config(data_dir: &Path, config: &AppConfig) -> Result<(), AppError> {
    std::fs::create_dir_all(data_dir)
        .map_err(|e| AppError::config(format!("创建配置目录 {} 失败：{e}", data_dir.display())))?;
    let data = serde_json::to_vec_pretty(config)
        .map_err(|e| AppError::config(format!("序列化配置失败：{e}")))?;

    let mut temp = tempfile::NamedTempFile::new_in(data_dir).map_err(|e| {
        AppError::config(format!(
            "在 {} 创建临时配置文件失败：{e}",
            data_dir.display()
        ))
    })?;
    use std::io::Write;
    temp.write_all(&data)
        .map_err(|e| AppError::config(format!("写入临时配置文件失败：{e}")))?;
    temp.as_file()
        .sync_all()
        .map_err(|e| AppError::config(format!("刷新临时配置文件失败：{e}")))?;
    temp.persist(config_path(data_dir)).map_err(|e| {
        AppError::config(format!(
            "保存配置文件 {} 失败：{}",
            config_path(data_dir).display(),
            e.error
        ))
    })?;
    Ok(())
}

/// 解析数据目录：环境变量 > 开发期项目 data 目录 > 系统用户数据目录
pub fn resolve_data_dir() -> Result<PathBuf, AppError> {
    if let Some(home) = std::env::var_os("HUST_CLI_HOME")
        && !home.is_empty()
    {
        return Ok(PathBuf::from(home));
    }
    if !mode::IS_PROD {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"));
    }
    dirs::data_dir()
        .map(|dir| dir.join("hust-cli-rs"))
        .ok_or_else(|| {
            AppError::config("无法确定用户数据目录").with_hint("通过 HUST_CLI_HOME 指定数据目录")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_electricity() -> ElectricityConfig {
        ElectricityConfig {
            area_id: "0005".to_owned(),
            area_name: "测试公寓".to_owned(),
            building_id: "000068".to_owned(),
            building_name: "测试楼栋".to_owned(),
            floor: 5,
            room_id: "ROOM-001".to_owned(),
            room_name: "501".to_owned(),
            room_addr: "测试公寓·测试楼栋·5层·501".to_owned(),
            meter_id: "METER-001".to_owned(),
        }
    }

    #[test]
    fn loads_default_when_config_missing() {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let config = load_config(dir.path()).expect("读取默认配置");
        assert!(config.balance.electricity.is_none());
    }

    #[test]
    fn saves_and_loads_nested_balance_electricity_config() {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let config = AppConfig {
            balance: BalanceConfig {
                electricity: Some(sample_electricity()),
            },
        };
        save_config(dir.path(), &config).expect("保存配置");

        let raw = std::fs::read_to_string(config_path(dir.path())).expect("读取配置文件");
        let json: serde_json::Value = serde_json::from_str(&raw).expect("解析 JSON");
        assert!(json.get("balance").is_some());
        assert!(json["balance"].get("electricity").is_some());
        assert!(json.get("electricity").is_none());

        let loaded = load_config(dir.path()).expect("重新读取配置");
        assert_eq!(loaded, config);
    }
}

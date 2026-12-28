//! 配置：路径与本地应用配置

pub mod app_info;
pub mod app_paths;
pub mod electricity;
pub mod mode;

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use electricity::ElectricityConfig;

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

pub fn config_path(config_dir: &Path) -> PathBuf {
    config_dir.join("config.json")
}

/// 读取 JSON 文件；文件不存在或全空白时返回默认值
pub(crate) fn read_json_or_default<T>(path: &Path, name: &str) -> Result<T, String>
where
    T: DeserializeOwned + Default,
{
    match std::fs::read(path) {
        Ok(bytes) => {
            if bytes.iter().all(u8::is_ascii_whitespace) {
                return Ok(T::default());
            }
            serde_json::from_slice(&bytes)
                .map_err(|e| format!("{name}文件 {} 不是有效的 JSON：{e}", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(format!(
            "读取{name}文件 {} 失败：{error}",
            path.display()
        )),
    }
}

/// 以 pretty 格式原子写入 JSON 文件
pub(crate) fn write_json_pretty<T: Serialize>(
    path: &Path,
    value: &T,
    name: &str,
) -> Result<(), String> {
    let data =
        serde_json::to_vec_pretty(value).map_err(|e| format!("序列化{name}失败：{e}"))?;
    app_paths::write_atomic(path, &data)
        .map_err(|e| format!("保存{name}文件 {} 失败：{e}", path.display()))
}

/// 读取应用配置；文件不存在时返回默认配置
pub fn load_config(config_dir: &Path) -> Result<AppConfig, AppError> {
    let path = config_path(config_dir);
    read_json_or_default(&path, "配置").map_err(AppError::config)
}

/// 原子写入应用配置
pub fn save_config(config_dir: &Path, config: &AppConfig) -> Result<(), AppError> {
    let path = config_path(config_dir);
    write_json_pretty(&path, config, "配置").map_err(AppError::config)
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
        let dir = app_paths::test_subdir("config_loads_default_when_missing");
        let config = load_config(&dir).expect("读取默认配置");
        assert!(config.balance.electricity.is_none());
    }

    #[test]
    fn saves_and_loads_nested_balance_electricity_config() {
        let dir = app_paths::test_subdir("config_saves_and_loads_nested_balance_electricity");
        let config = AppConfig {
            balance: BalanceConfig {
                electricity: Some(sample_electricity()),
            },
        };
        save_config(&dir, &config).expect("保存配置");

        let raw = std::fs::read_to_string(config_path(&dir)).expect("读取配置文件");
        let json: serde_json::Value = serde_json::from_str(&raw).expect("解析 JSON");
        assert!(json.get("balance").is_some());
        assert!(json["balance"].get("electricity").is_some());
        assert!(json.get("electricity").is_none());

        let loaded = load_config(&dir).expect("重新读取配置");
        assert_eq!(loaded, config);
    }
}

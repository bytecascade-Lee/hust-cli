//! 应用与构建信息

#[cfg(mode = "dev")]
use std::path::PathBuf;
use std::sync::LazyLock;

use jiff::Timestamp;
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::common::sys;
use crate::common::time::timestamp_iso8601;

/// 构建元数据
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInfo {
    pub ref_name: String,
    pub commit_count: u32,
    pub commit_hash: String,
    pub abbreviated_hash: String,
    #[serde(with = "timestamp_iso8601")]
    pub commit_time: Timestamp,
    #[serde(with = "timestamp_iso8601")]
    pub build_time: Timestamp,
}

/// 应用信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: Version,
    pub target: String,
    pub os: sys::OS,
    pub arch: sys::Arch,
    #[serde(flatten)]
    pub build_info: BuildInfo,
}

/// 开发态
#[cfg(mode = "dev")]
fn raw() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("resources")
        .join("gen")
        .join("build")
        .join("build_info.json");
    std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "读取构建信息 `{}` 失败：{error}；请先运行 `uv run ./scripts/codegen.py` 生成构建信息",
            path.display()
        )
    })
}

/// 发布态
#[cfg(mode = "prod")]
fn raw() -> &'static str {
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/gen/build/build_info.json"
    ))
}

fn load() -> AppInfo {
    let build_info: BuildInfo = serde_json::from_str(&raw()).unwrap_or_else(|error| {
        panic!("解析构建信息失败：{error}；请重新运行 `uv run ./scripts/codegen.py` 生成构建信息")
    });
    AppInfo {
        version: Version::parse(env!("CARGO_PKG_VERSION"))
            .expect("Cargo.toml 中的版本号应是合法 semver"),
        target: sys::TARGET.to_owned(),
        os: sys::CURRENT_OS,
        arch: sys::CURRENT_ARCH,
        build_info,
    }
}

static APP_INFO: LazyLock<AppInfo> = LazyLock::new(load);

/// 获取应用信息
pub fn app_info() -> &'static AppInfo {
    &APP_INFO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_build_info() {
        let raw = r#"{
            "ref_name": "develop",
            "commit_count": 42,
            "commit_hash": "0123456789abcdef0123456789abcdef01234567",
            "abbreviated_hash": "0123456",
            "commit_time": "2001-12-22T00:00:00.000Z",
            "build_time": "2001-12-22T00:00:00.000Z"
        }"#;
        let info: BuildInfo = serde_json::from_str(raw).expect("解析构建信息");
        assert_eq!(info.ref_name, "develop");
        assert_eq!(info.commit_count, 42);
        assert_eq!(info.abbreviated_hash, "0123456");
        assert_eq!(
            crate::common::time::ISO8601(&info.commit_time).to_string(),
            "2001-12-22T00:00:00.000Z"
        );
        assert_eq!(
            crate::common::time::ISO8601(&info.build_time).to_string(),
            "2001-12-22T00:00:00.000Z"
        );
    }

    #[test]
    fn loaded_info_matches_package_and_platform() {
        let info = app_info();
        assert_eq!(info.version.to_string(), env!("CARGO_PKG_VERSION"));
        assert_eq!(info.target, sys::TARGET);
        assert_eq!(info.os, sys::CURRENT_OS);
        assert_eq!(info.arch, sys::CURRENT_ARCH);
        assert!(!info.build_info.commit_hash.is_empty());
    }
}

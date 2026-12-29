//! 构建信息命令

use jiff::Timestamp;
use semver::Version;
use serde::Serialize;

use crate::common::sys::{Arch, OS};
use crate::common::time::ISO8601;
use crate::common::time::timestamp_iso8601;
use crate::config::app_info::{AppInfo, app_info};
use crate::config::mode;
use crate::error::AppError;
use crate::output::{Card, Output, Type};

/// 提交信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitData {
    pub ref_name: String,
    pub hash: String,
    pub abbreviated_hash: String,
    pub count: u32,
    #[serde(with = "timestamp_iso8601")]
    pub time: Timestamp,
}

/// 构建信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InfoData {
    pub version: Version,
    pub mode: &'static str,
    pub os: OS,
    pub arch: Arch,
    pub target: String,
    #[serde(with = "timestamp_iso8601")]
    pub build_time: Timestamp,
    pub commit: CommitData,
}

impl From<&AppInfo> for InfoData {
    fn from(info: &AppInfo) -> Self {
        let build = &info.build_info;
        Self {
            version: info.version.clone(),
            mode: mode::MODE,
            os: info.os,
            arch: info.arch,
            target: info.target.clone(),
            build_time: build.build_time,
            commit: CommitData {
                ref_name: build.ref_name.clone(),
                hash: build.commit_hash.clone(),
                abbreviated_hash: build.abbreviated_hash.clone(),
                count: build.commit_count,
                time: build.commit_time,
            },
        }
    }
}

impl From<&InfoData> for Type {
    fn from(data: &InfoData) -> Self {
        Card::new("构建信息")
            .entry("版本", data.version.to_string())
            .entry("模式", data.mode)
            .entry("操作系统", data.os.to_string())
            .entry("架构", data.arch.to_string())
            .entry("目标三元组", data.target.clone())
            .entry("构建时间", ISO8601(&data.build_time).to_string())
            .entry(
                "提交信息",
                format!(
                    "{}@{}-{}",
                    data.commit.ref_name, data.commit.abbreviated_hash, data.commit.count
                ),
            )
            .entry("提交时间", ISO8601(&data.commit.time).to_string())
            .into()
    }
}

/// 构建信息
pub fn run() -> Result<Output, AppError> {
    let data = InfoData::from(app_info());
    Output::new(&data, &data)
}

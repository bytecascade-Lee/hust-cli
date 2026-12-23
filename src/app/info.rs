//! 构建信息命令

use crate::common::time::ISO8601;
use crate::config::{app_info, mode};
use crate::output::{Card, Type};

/// 构建信息
pub fn run() -> Type {
    let info = app_info::app_info();
    let build = &info.build_info;
    Card::new("构建信息")
        .entry("版本", info.version.to_string())
        .entry("模式", mode::MODE)
        .entry("操作系统", info.os.to_string())
        .entry("架构", info.arch.to_string())
        .entry("目标三元组", info.target.clone())
        .entry("构建时间", ISO8601(&build.build_time).to_string())
        .entry(
            "提交信息",
            format!(
                "{}@{}-{}",
                build.ref_name, build.abbreviated_hash, build.commit_count
            ),
        )
        .entry("提交时间", ISO8601(&build.commit_time).to_string())
        .into()
}

//! 构建信息命令

use std::fmt::Write as _;

use crate::common::time::ISO8601;
use crate::config::{app_info, mode};

/// 构建信息
pub fn run() -> String {
    let info = app_info::app_info();
    let build = &info.build_info;
    let rows: Vec<(&str, String)> = vec![
        ("version", info.version.to_string()),
        (
            "commit",
            format!(
                "{}@{}-{}",
                build.ref_name, build.abbreviated_hash, build.commit_count
            ),
        ),
        ("commit_time", ISO8601(&build.commit_time).to_string()),
        ("build_time", ISO8601(&build.build_time).to_string()),
        ("target", info.target.clone()),
        ("mode", mode::MODE.to_string()),
    ];
    let width = rows
        .iter()
        .map(|(key, _)| key.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    // 此处整理为可读的输出结构
    for (key, value) in rows {
        let _ = writeln!(out, "{key:<width$}: {value}", width = width + 1);
    }
    out
}

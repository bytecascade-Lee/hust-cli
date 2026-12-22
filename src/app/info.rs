//! 构建信息命令

use std::fmt::Write as _;

use crate::common::time::ISO8601;
use crate::config::app_info::app_info;

pub fn run() -> String {
    let info = app_info();
    let build = &info.build_info;
    let mut out = String::new();
    let _ = writeln!(out, "版本：{}", info.version);
    let _ = writeln!(out, "目标：{}", info.target);
    let _ = writeln!(out, "系统：{}", info.os);
    let _ = writeln!(out, "架构：{}", info.arch);
    let _ = writeln!(out, "分支：{}", build.ref_name);
    let _ = writeln!(
        out,
        "提交：{}（{}，共 {} 次提交）",
        build.abbreviated_hash, build.commit_hash, build.commit_count
    );
    let _ = writeln!(out, "提交时间：{}", ISO8601(&build.commit_time));
    let _ = writeln!(out, "构建时间：{}", ISO8601(&build.build_time));
    out
}

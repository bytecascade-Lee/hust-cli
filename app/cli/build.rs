//! 构建脚本：注入构建态与目标信息

use std::env;

fn main() {
    emit_mode();
    emit_target();
}

/// 构建态：`release` 档为 `prod`，其余（含测试）为 `dev`
fn emit_mode() {
    println!("cargo:rustc-check-cfg=cfg(mode, values(\"dev\", \"prod\"))");
    let profile = env::var("PROFILE").expect("cargo 会在 build script 中注入 PROFILE");
    let mode = if profile == "release" { "prod" } else { "dev" };
    println!("cargo:rustc-cfg=mode=\"{mode}\"");
}

/// 注入目标三元组供 `common::sys` 使用
fn emit_target() {
    let target = env::var("TARGET").expect("cargo 会在 build script 中注入 TARGET");
    println!("cargo:rustc-env=HUST_CLI_TARGET={target}");
}

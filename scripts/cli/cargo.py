#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
cargo 命令封装
"""

from collections.abc import Sequence
from pathlib import Path

from cli.tool import Timeout, Tool
from common.constant.paths import CARGO_TOML_PATH, PROJECT_BASE_DIR
from common.entity.target import Target

CLIPPY_ALL_TARGETS = "--all-targets"
CLIPPY_DENY = "warnings"
MAIN_PACKAGE = "hust-cli-rs"
MAIN_BIN = "hust"
DOCGEN_PACKAGE = "hust-cli-docgen"


class CargoError(Exception):
    """cargo 调用失败"""


# 默认不捕获，输出直接进控制台
TOOL = Tool(
    "cargo",
    CargoError,
    cwd=PROJECT_BASE_DIR,
    timeout=Timeout.NORMAL,
    capture=False,
    hint="请安装 Rust 工具链并加入 PATH：https://rustup.rs/",
)


def _args(command: str, *args: str) -> list[str]:
    """构造带 workspace manifest 路径的 cargo 参数"""
    return [command, "--manifest-path", str(CARGO_TOML_PATH), *args]


def lock() -> None:
    """刷新工作区成员在 Cargo.lock 里的版本：`cargo update --workspace --offline`"""
    _ = TOOL.run(_args("update", "--workspace", "--offline"))


def fetch() -> None:
    """下载 Cargo 依赖：`cargo fetch --locked`"""
    _ = TOOL.run(_args("fetch", "--locked"), timeout=Timeout.NETWORK)


def build(target: Target) -> None:
    """构建 release 二进制：`cargo build --release --locked --package hust-cli-rs --bin hust`"""
    args = _args(
        "build",
        "--release",
        "--locked",
        "--package",
        MAIN_PACKAGE,
        "--bin",
        MAIN_BIN,
        "--target",
        target.triple,
    )
    _ = TOOL.run(args, timeout=Timeout.EXTENDED)


def run(target: Target, extra: Sequence[str] = ()) -> int:
    """以开发态运行二进制，其余参数原样透传给 `cargo run`，返回进程退出码"""
    args = _args(
        "run",
        "--locked",
        "--package",
        MAIN_PACKAGE,
        "--bin",
        MAIN_BIN,
        "--target",
        target.triple,
        "--",
        *extra,
    )
    return TOOL.run(args, timeout=Timeout.UNRESTRICTED, allow=range(1, 256)).returncode


def test(target: Target) -> int:
    """运行 workspace 测试：`cargo test --locked --workspace --target <triple>`，返回退出码"""
    args = _args("test", "--locked", "--workspace", "--target", target.triple)
    return TOOL.run(args, timeout=Timeout.EXTENDED).returncode


def lint(target: Target) -> None:
    """
    执行 workspace lint：`cargo clippy --locked --workspace --all-targets -- -D warnings`

    :raise CargoError: clippy 组件缺失时给出安装提示
    """
    args = _args(
        "clippy",
        "--locked",
        "--workspace",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--",
        "-D",
        CLIPPY_DENY,
    )
    try:
        _ = TOOL.run(args, timeout=Timeout.EXTENDED)
    except CargoError as error:
        if "no such command" in str(error) or "not installed" in str(error):
            raise CargoError("未找到 'cargo-clippy'，请执行 'rustup component add clippy' 安装") from error
        raise


def fix(target: Target) -> None:
    """
    应用编译器提供的安全自动修复：

    `cargo fix --locked --workspace --target <triple> --all-targets --allow-dirty --allow-staged`
    """
    args = _args(
        "fix",
        "--locked",
        "--workspace",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--allow-dirty",
        "--allow-staged",
    )
    _ = TOOL.run(args, timeout=Timeout.EXTENDED)


def clippy_fix(target: Target) -> None:
    """
    应用 clippy 提供的安全自动修复：

    `cargo clippy --fix --locked --workspace --all-targets --allow-dirty --allow-staged -- -D warnings`
    """
    args = _args(
        "clippy",
        "--fix",
        "--locked",
        "--workspace",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--allow-dirty",
        "--allow-staged",
        "--",
        "-D",
        CLIPPY_DENY,
    )
    try:
        _ = TOOL.run(args, timeout=Timeout.EXTENDED)
    except CargoError as error:
        if "no such command" in str(error) or "not installed" in str(error):
            raise CargoError("未找到 'cargo-clippy'，请执行 'rustup component add clippy' 安装") from error
        raise


def run_docgen(markdown: Path, completions: Path, man: Path) -> None:
    """运行文档生成器：`cargo run --package hust-cli-docgen`"""
    args = _args(
        "run",
        "--locked",
        "--package",
        DOCGEN_PACKAGE,
        "--",
        "--markdown",
        str(markdown),
        "--completions",
        str(completions),
        "--man",
        str(man),
    )
    _ = TOOL.run(args, timeout=Timeout.EXTENDED)


def format() -> None:
    """格式化：`cargo fmt --all`"""
    _ = TOOL.run(_args("fmt", "--all"))


def check_format() -> None:
    """检查格式：`cargo fmt --all --check`"""
    _ = TOOL.run(_args("fmt", "--all", "--check"))

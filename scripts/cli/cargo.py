#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
cargo 命令封装
"""

from collections.abc import Sequence
from pathlib import Path

from cli.tool import Timeout, Tool
from common.constant.paths import APP_CLI_DIR, APP_DOCGEN_DIR
from common.entity.target import Target

CLIPPY_ALL_TARGETS = "--all-targets"
CLIPPY_DENY = "warnings"


class CargoError(Exception):
    """cargo 调用失败"""


# 默认不捕获，输出直接进控制台
CLI_TOOL = Tool(
    "cargo",
    CargoError,
    cwd=APP_CLI_DIR,
    timeout=Timeout.NORMAL,
    capture=False,
    hint="请安装 Rust 工具链并加入 PATH：https://rustup.rs/",
)

# 文档生成器只做本地开发，固定使用 dev profile
DOCGEN_TOOL = Tool(
    "cargo",
    CargoError,
    cwd=APP_DOCGEN_DIR,
    timeout=Timeout.NORMAL,
    capture=False,
    hint="请安装 Rust 工具链并加入 PATH：https://rustup.rs/",
)

TOOLS = (CLI_TOOL, DOCGEN_TOOL)


def _clippy(tool: Tool, args: Sequence[str]) -> None:
    """执行 clippy 并把缺少组件翻译成安装提示"""
    try:
        _ = tool.run(args, timeout=Timeout.EXTENDED)
    except CargoError as error:
        if "no such command" in str(error) or "not installed" in str(error):
            raise CargoError("未找到 'cargo-clippy'，请执行 'rustup component add clippy' 安装") from error
        raise


def lock() -> None:
    """刷新工作区成员在 Cargo.lock 里的版本：`cargo update --workspace --offline`"""
    _ = CLI_TOOL.run(["update", "--workspace", "--offline"])


def metadata(target: Target) -> str:
    """
    导出指定目标平台的依赖元数据：
    `cargo metadata --format-version 1 --offline --locked --filter-platform <triple>`
    """
    args = [
        "metadata",
        "--format-version",
        "1",
        "--offline",
        "--locked",
        "--filter-platform",
        target.triple,
    ]
    return CLI_TOOL.text(args)


def fetch() -> None:
    """下载 CLI 与 docgen 的 Cargo 依赖：各执行一次 `cargo fetch --locked`"""
    for tool in TOOLS:
        _ = tool.run(["fetch", "--locked"], timeout=Timeout.NETWORK)


def build(target: Target) -> None:
    """在 cli 目录构建 release 二进制：`cargo build --release --locked --target <triple>`"""
    _ = CLI_TOOL.run(
        ["build", "--release", "--locked", "--target", target.triple],
        timeout=Timeout.EXTENDED,
    )


def run(target: Target, extra: Sequence[str] = ()) -> int:
    """在 cli 目录以开发态运行二进制，其余参数原样透传给 `cargo run`，返回进程退出码"""
    result = CLI_TOOL.run(
        ["run", "--locked", "--target", target.triple, "--", *extra],
        timeout=Timeout.UNRESTRICTED,
        allow=range(1, 256),
    )
    return result.returncode


def test(target: Target) -> int:
    """依次运行 cli 与 docgen 测试：各执行一次 `cargo test --locked --target <triple>`，返回退出码"""
    result = CLI_TOOL.run(
        ["test", "--locked", "--target", target.triple],
        timeout=Timeout.EXTENDED,
    )
    _ = DOCGEN_TOOL.run(
        ["test", "--locked", "--target", target.triple],
        timeout=Timeout.EXTENDED,
    )
    return result.returncode


def lint(target: Target) -> None:
    """
    依次 lint cli 与 docgen 各执行一次
    `cargo clippy --locked --target <triple> --all-targets -- -D warnings`
    """
    args = [
        "clippy",
        "--locked",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--",
        "-D",
        CLIPPY_DENY,
    ]
    for tool in TOOLS:
        _clippy(tool, args)


def fix(target: Target) -> None:
    """
    依次对 cli 与 docgen 应用编译器安全自动修复：
    `cargo fix --locked --target <triple> --all-targets --allow-dirty --allow-staged`
    """
    args = [
        "fix",
        "--locked",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--allow-dirty",
        "--allow-staged",
    ]
    for tool in TOOLS:
        _ = tool.run(args, timeout=Timeout.EXTENDED)


def clippy_fix(target: Target) -> None:
    """
    依次对 cli 与 docgen 应用 clippy 安全自动修复：
    `cargo clippy --fix --locked --target <triple> --all-targets --allow-dirty --allow-staged -- -D warnings`
    """
    args = [
        "clippy",
        "--fix",
        "--locked",
        "--target",
        target.triple,
        CLIPPY_ALL_TARGETS,
        "--allow-dirty",
        "--allow-staged",
        "--",
        "-D",
        CLIPPY_DENY,
    ]
    for tool in TOOLS:
        _clippy(tool, args)


def docgen(target: Target, markdown: Path, completions: Path, man: Path) -> None:
    """在 docgen 目录以 dev profile 运行文档生成器，输出路径必须为绝对路径"""
    _ = DOCGEN_TOOL.run(
        [
            "run",
            "--locked",
            "--target",
            target.triple,
            "--profile",
            "dev",
            "--",
            "--markdown",
            str(markdown),
            "--completions",
            str(completions),
            "--man",
            str(man),
        ],
        timeout=Timeout.EXTENDED,
    )


def format() -> None:
    """依次格式化 cli 与 docgen：各执行一次 `cargo fmt`"""
    for tool in TOOLS:
        _ = tool.run(["fmt"])


def check_format() -> None:
    """依次检查 cli 与 docgen 格式：各执行一次 `cargo fmt --check`"""
    for tool in TOOLS:
        _ = tool.run(["fmt", "--check"])

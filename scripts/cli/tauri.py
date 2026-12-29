#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
构造并执行 tauri 的常见子命令

tauri-cli 通过 pnpm 安装在 `web/tauri/node_modules/.bin` 下，不走全局 PATH。
`tauri` 命令在仓库根目录执行，签名路径仍相对于仓库根解析；
pnpm 安装则在 `web/tauri` 内按 lockfile 执行。
"""

from pathlib import Path

from cli.pnpm import PnpmError
from cli.tool import Timeout, Tool
from common.constant.paths import PROJECT_BASE_DIR, TAURI_BIN_DIR, TAURI_DIR


class TauriError(Exception):
    """tauri-cli 调用失败：可执行文件不可用，或命令返回非 0"""


TOOL = Tool(
    "tauri",
    TauriError,
    cwd=PROJECT_BASE_DIR,
    timeout=Timeout.EXTENDED,
    capture=False,
    search_dir=TAURI_BIN_DIR,
    hint="请先执行 `just setup` 安装依赖（tauri-cli 在 web/tauri/node_modules/.bin 下）",
)

_TAURI_PNPM = Tool(
    "pnpm",
    PnpmError,
    cwd=TAURI_DIR,
    timeout=Timeout.EXTENDED,
    capture=False,
    hint="请安装 pnpm 并加入 PATH：https://pnpm.io/installation",
)


def install() -> None:
    """在 web/tauri 按 lockfile 安装 tauri-cli 及其依赖"""
    _ = _TAURI_PNPM.run(["install", "--frozen-lockfile"])


def sign(path: Path) -> None:
    """执行 `tauri signer sign <path>`"""
    if not path.is_absolute():
        if not path.is_file():
            raise TauriError(f"待签名文件的路径 {path!r} 既不是绝对路径、也定位不到文件，请传递绝对路径")
        path = path.resolve()
    _ = TOOL.run(["signer", "sign", str(path)], timeout=Timeout.NORMAL)

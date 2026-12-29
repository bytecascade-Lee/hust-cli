#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
pnpm 命令封装
"""

from pathlib import Path

from cli.tool import Timeout, Tool
from common.constant.paths import PROJECT_BASE_DIR


class PnpmError(Exception):
    """pnpm 命令无法启动或执行失败"""


_HINT = "请安装 pnpm 并加入 PATH：https://pnpm.io/installation"


def tool(
    cwd: Path,
    *,
    timeout: Timeout = Timeout.NORMAL,
    capture: bool = True,
) -> Tool:
    """构造指向指定项目的 pnpm 工具；各子项目用自己的工作目录"""
    return Tool(
        "pnpm",
        PnpmError,
        cwd=cwd,
        timeout=timeout,
        capture=capture,
        hint=_HINT,
    )


TOOL = tool(PROJECT_BASE_DIR)

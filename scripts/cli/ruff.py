#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
ruff 命令封装
"""

import sys
from pathlib import Path

from cli.tool import Timeout, Tool
from common.constant.paths import PROJECT_BASE_DIR


class RuffError(Exception):
    """ruff 无法启动，或检查发现违规"""


TOOL = Tool(
    "ruff",
    RuffError,
    cwd=PROJECT_BASE_DIR,
    timeout=Timeout.NORMAL,
    capture=False,
    search_dir=Path(sys.executable).parent,
    hint="请执行 `uv sync --frozen` 同步依赖（ruff 随 dev 组安装）",
)


def lint() -> None:
    """按照 pyproject.toml 中的 [tool.ruff] 执行只读 lint 检查：`ruff check`"""
    _ = TOOL.run(["check"])


def fix() -> None:
    """应用安全的 lint 自动修复：`ruff check --fix`"""
    _ = TOOL.run(["check", "--fix"])


def check_format() -> None:
    """检查格式是否统一：`ruff format --check`"""
    _ = TOOL.run(["format", "--check"])


def format() -> None:
    """按照 pyproject.toml 中的 [tool.ruff] 执行格式化：`ruff format`"""
    _ = TOOL.run(["format"])

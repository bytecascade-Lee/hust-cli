#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
pnpm 命令封装
"""

from collections.abc import Sequence

from cli.tool import Timeout, Tool
from common.constant.paths import SITE_DIR


class PnpmError(Exception):
    """pnpm 命令无法启动或执行失败"""


TOOL = Tool(
    "pnpm",
    PnpmError,
    cwd=SITE_DIR,
    timeout=Timeout.NORMAL,
    capture=True,
    hint="请安装 pnpm 并加入 PATH：https://pnpm.io/installation",
)


def passthrough(args: Sequence[str]) -> None:
    """在 web/site 原样透传参数给 pnpm，输出直接进控制台"""
    _ = TOOL.run(args, timeout=Timeout.UNRESTRICTED, capture=False)


def licenses() -> str:
    """列出站点依赖的许可证信息（`pnpm licenses list --json`）"""
    return TOOL.text(["licenses", "list", "--json"], timeout=Timeout.EXTENDED)


def install() -> None:
    """按 lockfile 安装站点依赖"""
    _ = TOOL.run(["install", "--frozen-lockfile"], timeout=Timeout.EXTENDED, capture=False)


def build(*, env: dict[str, str]) -> None:
    """在站点目录执行构建"""
    _ = TOOL.run(["run", "build"], env=env)


def lint() -> None:
    """运行 ESLint（`package.json` 的 lint 脚本），输出直接进控制台"""
    _ = TOOL.run(["lint"], capture=False)


def typecheck() -> None:
    """运行 svelte-check 类型检查（`package.json` 的 check 脚本），输出直接进控制台"""
    _ = TOOL.run(["check"], capture=False)


def format() -> None:
    """格式化站点：`pnpm format`"""
    _ = TOOL.run(["format"], capture=False)


def check_format() -> None:
    """检查站点格式：`pnpm format:check`"""
    _ = TOOL.run(["format:check"], capture=False)

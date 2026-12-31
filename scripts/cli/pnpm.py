#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
pnpm 命令封装
"""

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


def build(*, env: dict[str, str]) -> None:
    _ = TOOL.run(["run", "build"], env=env)

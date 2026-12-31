#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
站点构建: 调用 pnpm 构建 web/site，并校验静态产物
"""

import os
import shutil
from pathlib import Path

from cli import pnpm
from common.constant.paths import (
    SITE_BUILD_DIR,
    SITE_DIR,
    SITE_NODE_MODULES_DIR,
    SITE_PACKAGE_PATH,
)
from common.logger import info
from util.str_format import join_repr

_REQUIRED_OUTPUT_FILES = ("index.html", ".nojekyll", "404.html")


class DeployError(Exception):
    """站点构建前置条件不满足，或静态产物不完整"""


def normalize_base_path(value: str | None) -> str:
    """校验站点 base 路径：允许空串，否则必须形如 /base 且无尾部斜杠"""
    base = (value or "").strip()
    if not base:
        return ""
    if not base.startswith("/") or base == "/" or base.endswith("/"):
        raise DeployError(
            f"BASE_PATH 必须为空，或以 / 开头且不以 / 结尾；当前为 {value!r}",
        )
    return base


def _validate_build_output() -> None:
    if not SITE_BUILD_DIR.is_dir():
        raise DeployError(f"站点构建目录不存在: {SITE_BUILD_DIR!r}")

    missing = [name for name in _REQUIRED_OUTPUT_FILES if
        not (SITE_BUILD_DIR / name).is_file()]
    if missing:
        names = join_repr(missing)
        raise DeployError(f"站点构建产物缺少文件: {names}")

    index = SITE_BUILD_DIR / "index.html"
    if index.stat().st_size == 0:
        raise DeployError(f"站点入口文件为空: {index!r}")


def build_site(base_path: str | None = None) -> Path:
    """在 web/site 执行 pnpm build，校验后返回构建目录"""
    if not SITE_DIR.is_dir() or not SITE_PACKAGE_PATH.is_file():
        raise DeployError(f"未找到站点工程: {SITE_DIR!r}")
    if not SITE_NODE_MODULES_DIR.is_dir():
        raise DeployError(
            "站点依赖未安装，请先执行 `just site install`，CI 中由 setup/site 安装",
        )

    base = normalize_base_path(base_path)
    if SITE_BUILD_DIR.exists():
        shutil.rmtree(SITE_BUILD_DIR)

    env = dict(os.environ)
    if base:
        env["BASE_PATH"] = base
    else:
        env.pop("BASE_PATH", None)

    info(f"构建站点: BASE_PATH={base!r}")
    pnpm.build(env=env)

    _validate_build_output()
    info(f"站点构建产物: {str(SITE_BUILD_DIR)!r}")
    return SITE_BUILD_DIR

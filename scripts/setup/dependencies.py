#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
依赖与脚本导入钩子
"""

import shutil

from build.hasher import digest
from cli import cargo, pnpm, tauri, uv
from common.constant.paths import (
    SITE_NODE_MODULES_DIR,
    SITECUSTOMIZE_HOOK_PATH,
    SITECUSTOMIZE_TEMPLATE_PATH,
    TAURI_BIN_DIR,
    TAURI_NODE_MODULES_DIR,
    VENV_DIR,
)
from common.logger import info
from util.fs import relative_path

from .errors import EnvError


def problems() -> list[str]:
    """检查依赖与导入钩子是否就位，且钩子与模板内容一致"""
    result: list[str] = []
    if not SITE_NODE_MODULES_DIR.is_dir():
        result.append(
            f"站点依赖未安装: {relative_path(SITE_NODE_MODULES_DIR)} 不存在; 执行 `just setup` 安装",
        )
    if not TAURI_NODE_MODULES_DIR.is_dir() or not TAURI_BIN_DIR.is_dir():
        result.append(
            f"Tauri 工具依赖未安装: {relative_path(TAURI_NODE_MODULES_DIR)} 不存在; 执行 `just setup` 安装`",
        )
    if not VENV_DIR.is_dir():
        result.append(f"Python 虚拟环境未创建: {relative_path(VENV_DIR)} 不存在; 执行 `just setup` 初始化")
    if not SITECUSTOMIZE_HOOK_PATH.is_file():
        result.append(f"脚本导入钩子缺失: {relative_path(SITECUSTOMIZE_HOOK_PATH)}; 执行 `just setup` 重新复制")
    elif digest(SITECUSTOMIZE_HOOK_PATH) != digest(SITECUSTOMIZE_TEMPLATE_PATH):
        result.append(f"脚本导入钩子与模板不一致: {relative_path(SITECUSTOMIZE_HOOK_PATH)}; 执行 `just setup` 覆盖")
    if not result:
        info(
            f"依赖与导入钩子就位: {relative_path(TAURI_NODE_MODULES_DIR)}、{relative_path(SITECUSTOMIZE_HOOK_PATH)}",
        )
    return result


def apply() -> None:
    """Cargo -> Site -> Tauri -> Python -> 重建导入钩子；顺序固定，钩子必须落在虚拟环境建好之后"""
    _fetch_backend()
    _install_site()
    _install_tauri()
    _sync_python()
    _install_hook()


def _fetch_backend() -> None:
    """下载 Rust 依赖"""
    info("下载 Rust 依赖: cargo fetch --locked")
    try:
        cargo.fetch()
    except cargo.CargoError as error:
        raise EnvError(f"Rust 依赖下载失败: {error}") from error


def _install_site() -> None:
    """在 web/site 按 lockfile 安装 tauri-cli 依赖"""
    info("安装站点工具依赖: pnpm install --frozen-lockfile")
    try:
        pnpm.install()
    except pnpm.PnpmError as error:
        raise EnvError(f"站点依赖安装失败: {error}") from error


def _install_tauri() -> None:
    """在 web/tauri 按 lockfile 安装 tauri-cli 依赖"""
    info("安装 Tauri 工具依赖: pnpm install --frozen-lockfile")
    try:
        tauri.install()
    except pnpm.PnpmError as error:
        raise EnvError(f"Tauri 工具依赖安装失败: {error}") from error


def _sync_python() -> None:
    """按 uv.lock 同步虚拟环境"""
    info("同步 Python 依赖: uv sync --frozen")
    try:
        uv.sync_frozen()
    except uv.UvError as error:
        raise EnvError(f"Python 依赖同步失败: {error}") from error


def _install_hook() -> None:
    """把被追踪的模板复制进虚拟环境"""
    if not VENV_DIR.is_dir():
        raise EnvError(f"虚拟环境目录 {relative_path(VENV_DIR)} 不存在，uv sync 未成功")
    try:
        if SITECUSTOMIZE_HOOK_PATH.is_file() and digest(SITECUSTOMIZE_HOOK_PATH) == digest(SITECUSTOMIZE_TEMPLATE_PATH):
            info(f"脚本导入钩子已是最新: {relative_path(SITECUSTOMIZE_HOOK_PATH)}")
            return
        shutil.copyfile(SITECUSTOMIZE_TEMPLATE_PATH, SITECUSTOMIZE_HOOK_PATH)
    except OSError as error:
        raise EnvError(f"复制脚本导入钩子失败: {error}") from error
    info(f"已更新脚本导入钩子: {relative_path(SITECUSTOMIZE_HOOK_PATH)}")

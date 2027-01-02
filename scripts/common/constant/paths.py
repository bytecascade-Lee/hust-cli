#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
仓库路径常量
"""

import sysconfig
from pathlib import Path

CURRENT = Path(__file__).resolve()

# 根目录标记文件
_ROOT_MARKER = "pyproject.toml"


class PathNotRightError(Exception):
    """项目根目录定位失败"""


def _find_project_base_dir(start: Path) -> Path:
    for parent in start.parents:
        if (parent / _ROOT_MARKER).is_file():
            return parent
    raise PathNotRightError(f"未能从 {str(start)!r} 向上找到含 {_ROOT_MARKER!r} 的项目根目录，脚本必须位于仓库内运行")


PROJECT_BASE_DIR = _find_project_base_dir(CURRENT)

# 顶层目录
SCRIPTS_DIR = PROJECT_BASE_DIR / "scripts"
DOCS_DIR = PROJECT_BASE_DIR / "docs"
RELEASE_DIR = PROJECT_BASE_DIR / "release"
DEVELOP_DATA_DIR = PROJECT_BASE_DIR / "data"
ASSETS_DIR = PROJECT_BASE_DIR / "assets"
RESOURCES_DIR = PROJECT_BASE_DIR / "resources"
RESOURCES_FONTS_DIR = RESOURCES_DIR / "fonts"
RESOURCES_LICENSES_DIR = RESOURCES_DIR / "licenses"

# 仓库根文档
README_PATH = PROJECT_BASE_DIR / "README.md"
LICENSE_MIT_PATH = PROJECT_BASE_DIR / "LICENSE-MIT"
LICENSE_APACHE_2_0_PATH = PROJECT_BASE_DIR / "LICENSE-APACHE-2.0"
THIRD_PARTY_NOTICES_PATH = PROJECT_BASE_DIR / "THIRD_PARTY_NOTICES.md"
CHANGELOG_PATH = PROJECT_BASE_DIR / "CHANGELOG.md"
RELEASE_NOTES_PATH = PROJECT_BASE_DIR / "RELEASE_NOTES.md"

# Rust 工作区
RUST_DIR = PROJECT_BASE_DIR / "app"
APP_CLI_DIR = RUST_DIR / "cli"
APP_DOCGEN_DIR = RUST_DIR / "docgen"
CARGO_TOML_PATH = RUST_DIR / "Cargo.toml"
CARGO_LOCK_PATH = RUST_DIR / "Cargo.lock"

# Web 与 Tauri 工具依赖
WEB_DIR = PROJECT_BASE_DIR / "web"
SITE_DIR = WEB_DIR / "site"
TAURI_DIR = WEB_DIR / "tauri"
SITE_BUILD_DIR = SITE_DIR / "build"
SITE_NODE_MODULES_DIR = SITE_DIR / "node_modules"
SITE_STATIC_DIR = SITE_DIR / "static"
SITE_FONT_OUTPUT_DIR = SITE_STATIC_DIR / "fonts"
TAURI_NODE_MODULES_DIR = TAURI_DIR / "node_modules"
TAURI_BIN_DIR = TAURI_NODE_MODULES_DIR / ".bin"

# 版本号所在文件
PYPROJECT_PATH = PROJECT_BASE_DIR / "pyproject.toml"
UV_LOCK_PATH = PROJECT_BASE_DIR / "uv.lock"
SITE_PACKAGE_PATH = SITE_DIR / "package.json"
TAURI_PACKAGE_PATH = TAURI_DIR / "package.json"
PNPM_LOCK_PATH = TAURI_DIR / "pnpm-lock.yaml"

# 含版本号字段、由脚本按正则改写的文件
VERSION_FILES = (
    PYPROJECT_PATH,
    SITE_PACKAGE_PATH,
    TAURI_PACKAGE_PATH,
    CARGO_TOML_PATH,
)

# 不带独立版本号、但会随版本一并变动的锁文件，由对应工具同步
VERSION_LOCK_FILES = (
    CARGO_LOCK_PATH,
    UV_LOCK_PATH,
)

# 构建前后做「干净检查」与「还原」的全部文件 = 上述并集
VERSION_TRACKED_FILES = VERSION_FILES + VERSION_LOCK_FILES

# 虚拟环境与脚本导入钩子
VENV_DIR = PROJECT_BASE_DIR / ".venv"
SITECUSTOMIZE_HOOK_PATH = Path(sysconfig.get_path("purelib")).absolute() / "sitecustomize.py"
SITECUSTOMIZE_TEMPLATE_PATH = SCRIPTS_DIR / "setup" / "template" / "sitecustomize.py"

# 构建与发布产物
TARGET_DIR = RUST_DIR / "target"
LOCAL_RELEASE_DIR = RELEASE_DIR / "Local"
CI_CD_RELEASE_DIR = RELEASE_DIR / "CI-CD"

# 构建元数据生成物
BUILD_INFO_PATH = RESOURCES_DIR / "gen" / "build" / "build_info.json"

# CLI 文档与生成资产
CLI_DOCS_DIR = DOCS_DIR / "cli"
CLI_DOC_README_PATH = CLI_DOCS_DIR / "README.md"
CLI_DOC_REFERENCE_PATH = CLI_DOCS_DIR / "reference.md"
CLI_GENERATED_DIR = PROJECT_BASE_DIR / "resources" / "gen" / "cli"
CLI_COMPLETIONS_DIR = CLI_GENERATED_DIR / "completions"
CLI_MAN_DIR = CLI_GENERATED_DIR / "man"

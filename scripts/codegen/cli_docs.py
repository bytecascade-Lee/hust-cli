#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
生成 CLI Markdown 参考、shell 补全与 man page

调用时机：
    开发、构建前
"""

import shutil

from cli import cargo, rustc
from common.constant.paths import (
    CLI_COMPLETIONS_DIR,
    CLI_DOC_REFERENCE_PATH,
    CLI_GENERATED_DIR,
    CLI_MAN_DIR,
)
from common.logger import info, success
from util.fs import relative_path


def generate() -> None:
    """清理并重新生成 CLI 文档与打包资产"""
    if CLI_GENERATED_DIR.exists():
        shutil.rmtree(CLI_GENERATED_DIR)

    info(f"生成 CLI docs: {relative_path(CLI_DOC_REFERENCE_PATH)!r}")
    info(f"生成 CLI completions: {relative_path(CLI_COMPLETIONS_DIR)!r}")
    info(f"生成 CLI man: {relative_path(CLI_MAN_DIR)!r}")

    cargo.docgen(rustc.host_target(), CLI_DOC_REFERENCE_PATH, CLI_COMPLETIONS_DIR, CLI_MAN_DIR)

    success(f"已生成 CLI 文档与打包资产:{relative_path(CLI_GENERATED_DIR)!r}")

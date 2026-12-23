#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
CI 准备入口

计算并写入下列信息到 GITHUB_OUTPUT：
    version 规范化后的版本号（release 模式）
    draft   true / false（release 模式）
    matrix  构建 / 质量门禁矩阵

用法:
    uv run ./scripts/prepare.py --release -v 0.1.0
    uv run ./scripts/prepare.py --release -v 0.1.0 --draft
    uv run ./scripts/prepare.py --quality
"""

import argparse
import os
import sys

from common.entity.version import Version, VersionError
from common.logger import error, info, warning
from prepare.matrix import MatrixError, build_quality_matrix, build_release_matrix
from util.sigint import graceful_sigint


class PrepareError(Exception):
    """CI 准备错误"""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="CI 准备：版本校验与构建矩阵生成")

    _ = parser.add_argument("-r", "--release", action="store_true", help="生成发布门禁矩阵")
    _ = parser.add_argument("-v", "--version", metavar="VERSION", help="发布版本号")
    _ = parser.add_argument("--draft", action="store_true", help="以草稿形式发布")
    _ = parser.add_argument("-q", "--quality", action="store_true", help="生成质量门禁矩阵")

    args = parser.parse_args()
    if args.quality and args.release:
        parser.error("release 与 quality 不可同时声明")
    if args.release and not args.version:
        parser.error("release 模式需要 -v/--version")
    return args


def write_output(key: str, value: str) -> None:
    output_file = os.environ.get("GITHUB_OUTPUT")
    if not output_file:
        warning(f"未设置 GITHUB_OUTPUT，跳过对键值对 '{key}={value}' 输出的写入")
        return
    with open(output_file, "a", encoding="utf-8") as file:
        _ = file.write(f"{key}={value}\n")
        info(f"追加 GitHub 输出内容 '{key}={value}' 到 {str(output_file)!r}")


def main() -> int:
    args = parse_args()

    if args.quality:
        matrix = build_quality_matrix()
        info(f"构建质量门禁矩阵: {matrix}")
        write_output("matrix", matrix)
        return 0

    version = Version.parse(args.version, erase_build_metadata=True)
    info(f"版本校验通过: {version}")
    write_output("version", str(version))
    write_output("draft", "true" if args.draft else "false")

    matrix = build_release_matrix()
    info(f"构建发布门禁矩阵: {matrix}")
    write_output("matrix", matrix)

    return 0


if __name__ == "__main__":
    with graceful_sigint() as is_interrupted:
        try:
            sys.exit(main())
        except (VersionError, MatrixError) as e:
            if not is_interrupted():
                error(f"准备失败: {e}")
                sys.exit(1)

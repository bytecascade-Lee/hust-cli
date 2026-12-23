#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
构建矩阵
"""

import json

from common import support
from common.entity.target import SupportedTarget


class MatrixError(Exception):
    """构建矩阵生成失败"""


def _render(entries: tuple[SupportedTarget, ...], empty_message: str) -> str:
    """把支持表条目渲染为 matrix 所需的单行 JSON，每个条目包含 target / os / runner / arch"""
    if not entries:
        raise MatrixError(empty_message)
    matrix = [
        {
            "target": entry.target.triple,
            "runner": entry.runner,
            "os": entry.target.os.value,
            "arch": entry.target.arch.value,
        }
        for entry in entries
    ]
    return json.dumps(matrix, ensure_ascii=False, separators=(",", ":"))


def build_release_matrix() -> str:
    """生成发布门禁矩阵"""
    return _render(support.release_entries(), "支持表中没有同时开放 BUILD 与 RELEASE 的目标")


def build_quality_matrix() -> str:
    """生成质量门禁矩阵"""
    return _render(support.quality_entries(), "支持表中没有可原生执行 CHECK/TEST 的目标")

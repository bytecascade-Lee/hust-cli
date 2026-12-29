#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
第三方许可证清单

调用时机：
    开发、构建前
"""

from common.constant.paths import THIRD_PARTY_NOTICES_PATH
from common.logger import info, success
from util.fs import relative_path, write_if_changed

from .components import load_rust
from .render import render
from .scan import collect_texts


def generate() -> None:
    """
    收集随发布产物分发的第三方组件，渲染并写入仓库根目录的许可证清单

    :raise NoticesError: 有组件声明不了可判定的许可证，或有许可证找不到正文
    """
    rust = load_rust()
    # [TODO]: 前端接入后在这里加载 Node.js 生产依赖，并与 Rust 组件一起渲染
    info(f"收集到第三方组件共 {len(rust)} 个，全部为 Rust")

    roots = [component.root for component in rust]
    extra_files = [component.license_file for component in rust]
    content = render(rust, collect_texts(roots, extra_files))
    if write_if_changed(THIRD_PARTY_NOTICES_PATH, content):
        size = THIRD_PARTY_NOTICES_PATH.stat().st_size / 1024
        success(f"已生成第三方许可证清单 {relative_path(THIRD_PARTY_NOTICES_PATH)!r}，大小为 {size:.3f} KB")
    else:
        info(f"第三方许可证清单 {relative_path(THIRD_PARTY_NOTICES_PATH)!r} 无变化，未执行写入操作")

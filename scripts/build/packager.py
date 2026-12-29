#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
打包：把编译出的 hust 二进制与可选文档打成便携 zip

文件名与包内布局是对外契约：
    hust-<version>-<os>-<arch>.zip
    根层级: hust（Windows 上为 hust.exe）、README.md、LICENSE（存在时）、THIRD_PARTY_NOTICES.md
"""

import zipfile
from pathlib import Path

from common.constant.app import ASSET_NAME, BINARY_NAME
from common.constant.paths import (
    LICENSE_APACHE_2_0_PATH,
    LICENSE_MIT_PATH,
    README_PATH,
    TARGET_DIR,
    THIRD_PARTY_NOTICES_PATH,
)
from common.entity.target import Target
from common.entity.version import Version
from common.enums.kind import Kind, KindStyle
from common.logger import success


class PackageError(Exception):
    """打包失败"""


def asset_name(version: Version, target: Target, kind: Kind) -> str:
    """产物文件名：hust-cli-<version>-<os>-<arch><extension>"""
    return f"{ASSET_NAME}-{version}-{target.os}-{target.arch}{kind.suffix(target.os)}"


def produce(version: Version, target: Target, kind: Kind) -> Path:
    """按载荷样式产出最终压缩包，返回路径"""
    if kind.style is KindStyle.PORTABLE:
        return _produce_archive(version, target, kind)
    raise PackageError(f"未知的载荷样式: {kind.style!r}")


def _produce_archive(version: Version, target: Target, kind: Kind) -> Path:
    """把二进制与仓库文档平铺打包为 zip"""
    release_dir = TARGET_DIR / target.triple / "release"
    exe_name = f"{BINARY_NAME}{target.os.exe_suffix}"
    exe = release_dir / exe_name

    members: list[tuple[Path, str]] = [(exe, exe_name)]
    for path, name in (
        (README_PATH, "README.md"),
        (LICENSE_MIT_PATH, "LICENSE-MIT"),
        (LICENSE_APACHE_2_0_PATH, "LICENSE-APACHE-2.0"),
        (THIRD_PARTY_NOTICES_PATH, "THIRD_PARTY_NOTICES.md"),
    ):
        if path.is_file():
            members.append((path, name))

    if not exe.is_file():
        raise PackageError(f"打包缺少二进制 {exe_name!r}：{str(exe)!r} 不存在")
    if not THIRD_PARTY_NOTICES_PATH.is_file():
        raise PackageError(f"打包缺少第三方许可证清单 {THIRD_PARTY_NOTICES_PATH.name!r}")

    dest = release_dir / asset_name(version, target, kind)
    dest.unlink(missing_ok=True)
    with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for path, name in members:
            archive.write(path, name)
    success(f"已生成压缩包 {str(dest)!r}")
    return dest

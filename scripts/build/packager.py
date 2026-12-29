#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
打包：把编译出的 hust 二进制与文档、补全、man page 打成便携 zip

文件名与包内布局是对外契约：
    hust-<version>-<os>-<arch>.zip
    根层级:
        hust（Windows 上为 hust.exe）
        README.md
        LICENSE-MIT
        LICENSE-APACHE-2.0
        THIRD_PARTY_NOTICES.md
        docs/cli/README.md
        docs/cli/reference.md
        completions/*
        man/*
"""

import zipfile
from pathlib import Path

from common.constant.app import ASSET_NAME, BINARY_NAME
from common.constant.paths import (
    CLI_COMPLETIONS_DIR,
    CLI_DOC_README_PATH,
    CLI_DOC_REFERENCE_PATH,
    CLI_MAN_DIR,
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


def _tree_members(directory: Path, prefix: str) -> list[tuple[Path, str]]:
    """递归收集目录下全部文件，按相对路径排序，包内路径使用 prefix"""
    if not directory.is_dir():
        raise PackageError(f"打包缺少目录 {str(directory)!r}")
    files = sorted((path for path in directory.rglob("*") if path.is_file()), key=lambda path: path.as_posix())
    if not files:
        raise PackageError(f"目录 {str(directory)!r} 下没有任何文件")
    return [(path, f"{prefix}/{path.relative_to(directory).as_posix()}") for path in files]


def _produce_archive(version: Version, target: Target, kind: Kind) -> Path:
    """把二进制、仓库文档、生成文档与补全/man 打成 zip"""
    release_dir = TARGET_DIR / target.triple / "release"
    exe_name = f"{BINARY_NAME}{target.os.exe_suffix}"
    exe = release_dir / exe_name

    members: list[tuple[Path, str]] = [(exe, exe_name)]
    for path, name in (
        (README_PATH, "README.md"),
        (LICENSE_MIT_PATH, "LICENSE-MIT"),
        (LICENSE_APACHE_2_0_PATH, "LICENSE-APACHE-2.0"),
        (THIRD_PARTY_NOTICES_PATH, "THIRD_PARTY_NOTICES.md"),
        (CLI_DOC_README_PATH, "docs/cli/README.md"),
        (CLI_DOC_REFERENCE_PATH, "docs/cli/reference.md"),
    ):
        if not path.is_file():
            raise PackageError(f"打包缺少文件 {path.name!r}：{str(path)!r}")
        members.append((path, name))

    members.extend(_tree_members(CLI_COMPLETIONS_DIR, "completions"))
    members.extend(_tree_members(CLI_MAN_DIR, "man"))

    if not exe.is_file():
        raise PackageError(f"打包缺少二进制 {exe_name!r}：{str(exe)!r} 不存在")

    dest = release_dir / asset_name(version, target, kind)
    dest.unlink(missing_ok=True)
    with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for path, name in members:
            archive.write(path, name)
    success(f"已生成压缩包 {str(dest)!r}")
    return dest

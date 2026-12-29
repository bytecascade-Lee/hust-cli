#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
Rust 发布依赖 -> `Component` 列表
"""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from cli import cargo
from common import support
from common.constant.paths import PROJECT_BASE_DIR
from common.enums.action import Action

from .errors import NoticesError
from .rules import LICENSE_OVERRIDES
from .scan import collect_notices, copyright_of, license_file_ids
from .spdx import license_ids

ROOT_PACKAGE = "hust-cli-rs"


@dataclass(frozen=True, slots=True)
class Component:
    """一个随发布产物分发的第三方组件"""

    name: str
    version: str
    licenses: tuple[str, ...]
    copyright: str
    root: Path | None
    license_file: Path | None
    notices: tuple[tuple[str, str], ...]


def _is_local(manifest_path: str) -> bool:
    """工作区自身的 crate 不算第三方"""
    try:
        return Path(manifest_path).resolve().is_relative_to(PROJECT_BASE_DIR)
    except OSError, ValueError:
        return False


def _is_proc_macro(package: dict[str, Any]) -> bool:
    """proc-macro 只在编译期执行，不随运行时二进制分发"""
    targets: list[dict[str, Any]] = list(package.get("targets") or [])
    return any("proc-macro" in list(target.get("kind") or []) for target in targets)


def _undeclared_error(name: str) -> NoticesError:
    return NoticesError(
        f"对于组件 {name!r}，无法判定有效的许可证；请在确认其真实许可后，"
        f"写进 scripts/codegen/licenses/rules.py 的 LICENSE_OVERRIDES，再重新生成"
    )


def _runtime_packages(metadata: dict[str, Any]) -> dict[tuple[str, str], dict[str, Any]]:
    """从根包的 normal 依赖边遍历出运行时组件，排除 dev、build 与 proc-macro"""
    packages_by_id: dict[str, dict[str, Any]] = {str(package["id"]): package for package in metadata["packages"]}
    nodes_by_id: dict[str, dict[str, Any]] = {str(node["id"]): node for node in metadata["resolve"]["nodes"]}
    roots = [pid for pid, package in packages_by_id.items() if package.get("name") == ROOT_PACKAGE]
    if len(roots) != 1:
        raise NoticesError(f"无法在 cargo metadata 中唯一定位根包 {ROOT_PACKAGE!r}")

    visited: set[str] = set()
    selected: dict[tuple[str, str], dict[str, Any]] = {}
    stack = list(roots)
    while stack:
        package_id = stack.pop()
        if package_id in visited:
            continue
        visited.add(package_id)
        package = packages_by_id.get(package_id)
        if package is None:
            continue
        if _is_proc_macro(package):
            continue
        if not _is_local(str(package["manifest_path"])):
            key = (str(package["name"]), str(package["version"]))
            selected[key] = package
        node = nodes_by_id.get(package_id)
        if node is None:
            continue
        for dependency in node.get("deps") or []:
            dep_kinds: list[dict[str, Any]] = list(dependency.get("dep_kinds") or [])
            if any(kind.get("kind") is None for kind in dep_kinds):
                stack.append(str(dependency["pkg"]))
    return selected


def load_rust() -> list[Component]:
    """按发布目标收集运行时依赖的第三方 crate"""
    packages: dict[tuple[str, str], dict[str, Any]] = {}
    for supported in support.entries(Action.RELEASE):
        metadata: dict[str, Any] = json.loads(cargo.metadata(supported.target))
        packages.update(_runtime_packages(metadata))

    # [TODO]: 前端接入后补充 Node.js 生产依赖收集，并与 Rust 组件合并；当前前端暂无生产依赖
    components: list[Component] = []
    for (name, version), package in sorted(packages.items()):
        root = Path(str(package["manifest_path"])).resolve().parent
        ids = license_ids(str(package.get("license") or ""))
        license_file: Path | None = None
        raw_license_file = package.get("license_file")
        if raw_license_file:
            candidate = (root / str(raw_license_file)).resolve()
            if candidate.is_file():
                license_file = candidate
        if not ids and license_file is not None:
            ids = license_file_ids(license_file)
        if not ids:
            override = LICENSE_OVERRIDES.get(name)
            if override is not None:
                ids = license_ids(override)
            if not ids:
                raise _undeclared_error(name)
        authors = ", ".join(str(author) for author in list(package.get("authors") or []))
        components.append(
            Component(
                name=name,
                version=version,
                licenses=ids,
                copyright=copyright_of(root, authors or "（未声明）"),
                root=root,
                license_file=license_file,
                notices=collect_notices(root),
            )
        )
    return components

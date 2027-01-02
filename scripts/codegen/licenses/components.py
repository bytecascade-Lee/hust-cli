#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
发布依赖 -> `Component` 列表
"""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from cli import cargo, pnpm
from common import support
from common.constant.paths import PROJECT_BASE_DIR
from common.enums.action import Action
from website.fonts import MAPLE_LICENSE_PATH, MAPLE_VERSION

from .errors import NoticesError
from .rules import LICENSE_OVERRIDES
from .scan import collect_notices, copyright_of, copyright_of_file, license_file_ids
from .spdx import license_ids

ROOT_PACKAGE = "hust-cli-rs"
RUST_GROUP = "Rust"
NODE_GROUP = "Node.js"
FONT_GROUP = "字体"


@dataclass(frozen=True, slots=True)
class Component:
    """一个随发布产物分发的第三方组件"""

    group: str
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
                group=RUST_GROUP,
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


def _node_author(entry: dict[str, Any], package: dict[str, Any]) -> str:
    """从 npm 包元数据取作者字段"""
    for value in (package.get("author"), entry.get("author")):
        if isinstance(value, str) and value.strip():
            return value.strip()
        if isinstance(value, dict):
            name = value.get("name")
            if isinstance(name, str) and name.strip():
                return name.strip()
    return "（未声明）"


def _node_license(entry: dict[str, Any], package: dict[str, Any]) -> str:
    """取 npm 包声明的许可证表达式"""
    for value in (package.get("license"), entry.get("license")):
        if isinstance(value, str):
            return value
    return ""


def load_node() -> list[Component]:
    """通过 pnpm 收集站点 Node.js 依赖组件"""
    raw: Any = json.loads(pnpm.licenses())
    if not isinstance(raw, dict):
        raise NoticesError("pnpm licenses 返回的 JSON 顶层应为对象")

    components: list[Component] = []
    seen: set[tuple[str, str]] = set()
    for entries in raw.values():
        if not isinstance(entries, list):
            continue
        for entry in entries:
            if not isinstance(entry, dict):
                continue
            name = entry.get("name")
            if not isinstance(name, str) or not name:
                raise NoticesError("pnpm licenses 返回的组件缺少 name")
            paths = entry.get("paths")
            if not isinstance(paths, list) or not paths:
                raise NoticesError(f"pnpm licenses 返回的组件 {name!r} 缺少 paths")
            for raw_path in paths:
                root = Path(str(raw_path)).resolve()
                package_path = root / "package.json"
                if not package_path.is_file():
                    raise NoticesError(f"Node.js 组件 {name!r} 缺少 package.json: {str(package_path)!r}")
                package: dict[str, Any] = json.loads(package_path.read_text(encoding="utf-8"))
                # 带 os/cpu 约束的原生可选包按当前平台安装，跳过以保证跨平台生成一致
                if package.get("os") or package.get("cpu"):
                    continue
                version = package.get("version")
                if not isinstance(version, str) or not version:
                    raise NoticesError(f"Node.js 组件 {name!r} 的 package.json 缺少 version")
                key = (name, version)
                if key in seen:
                    continue
                seen.add(key)

                ids = license_ids(_node_license(entry, package))
                if not ids:
                    override = LICENSE_OVERRIDES.get(name)
                    if override is not None:
                        ids = license_ids(override)
                    if not ids:
                        raise _undeclared_error(name)
                components.append(
                    Component(
                        group=NODE_GROUP,
                        name=name,
                        version=version,
                        licenses=ids,
                        copyright=copyright_of(root, _node_author(entry, package)),
                        root=root,
                        license_file=None,
                        notices=collect_notices(root),
                    ),
                )
    return sorted(components, key=lambda component: (component.name, component.version))


MAPLE_FONT_COPYRIGHT_FALLBACK = (
    "Copyright 2022 The Maple Mono Project Authors (https://github.com/subframe7536/maple-font)"
)


def load_fonts() -> list[Component]:
    """收集随站点分发的字体组件"""
    return [
        Component(
            group=FONT_GROUP,
            name="Maple Mono NF CN",
            version=MAPLE_VERSION,
            licenses=("OFL-1.1",),
            copyright=copyright_of_file(MAPLE_LICENSE_PATH, MAPLE_FONT_COPYRIGHT_FALLBACK),
            root=None,
            license_file=MAPLE_LICENSE_PATH,
            notices=(),
        )
    ]

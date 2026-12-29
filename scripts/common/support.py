#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
支持目标注册表
"""

from common.entity.target import SupportedTarget, Target, UnsupportedTargetError
from common.enums.action import Action
from common.enums.kind import Kind
from common.enums.os import OS
from util.str_format import join_repr


class SupportTableError(Exception):
    """支持表自身的注册错误（重复、空集合、运行器与目标 OS 不匹配等）"""


class SupportedError(Exception):
    """目标在当前宿主 / 当前档位下不可构建"""


SUPPORTED_TARGETS: tuple[SupportedTarget, ...] = (
    SupportedTarget(
        target=Target("x86_64-pc-windows-msvc"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="windows-latest",
    ),
    SupportedTarget(
        target=Target("aarch64-pc-windows-msvc"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="windows-latest",
    ),
    SupportedTarget(
        target=Target("x86_64-apple-darwin"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="macos-15-intel",
    ),
    SupportedTarget(
        target=Target("aarch64-apple-darwin"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="macos-latest",
    ),
    SupportedTarget(
        target=Target("x86_64-unknown-linux-gnu"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="ubuntu-latest",
    ),
    SupportedTarget(
        target=Target("aarch64-unknown-linux-gnu"),
        actions=frozenset(Action.actions()),
        kinds=frozenset(Kind.kinds()),
        runner="ubuntu-24.04-arm",
    ),
)

_BY_TRIPLE: dict[str, SupportedTarget] = {entry.target.triple: entry for entry in SUPPORTED_TARGETS}

# 各模式期望产出的载荷；target 自身不支持某个 kind 时，取交集后自然忽略
RELEASE_KINDS: frozenset[Kind] = frozenset(kind for kind in Kind if not kind.local_only)
LOCAL_KINDS: frozenset[Kind] = RELEASE_KINDS | {kind for kind in Kind if kind.local_only}

# 发布门禁要求目标同时开放 Build 与 Release 两个动作
RELEASE_ACTIONS: frozenset[Action] = frozenset({Action.BUILD, Action.RELEASE})

# 质量门禁要求目标开放 Check 与 Test
QUALITY_ACTIONS: frozenset[Action] = frozenset({Action.CHECK, Action.TEST})

# 质量门禁暂不覆盖的目标
# windows-latest 为 x64 运行器，暂未接入原生 arm64 Windows 运行器
# macOS runner 资源紧张，CI 中暂不接入，以免影响整个质量门禁
_QUALITY_EXCLUDED_TARGETS: frozenset[str] = frozenset(
    {"aarch64-pc-windows-msvc", "x86_64-apple-darwin", "aarch64-apple-darwin"}
)

# runner 前缀必须与目标 OS 一致
_RUNNER_PREFIXES: dict[OS, str] = {
    OS.WINDOWS: "windows-",
    OS.MACOS: "macos-",
    OS.LINUX: "ubuntu-",
}


def validate() -> None:
    """导入期自检：任何一条不成立都说明注册表写错了"""
    seen: set[str] = set()
    for entry in SUPPORTED_TARGETS:
        triple = entry.target.triple
        if triple in seen:
            raise SupportTableError(f"目标三元组重复注册: {triple!r}")
        seen.add(triple)
        if not entry.actions:
            raise SupportTableError(f"{triple!r} 未声明任何 Action")
        if not entry.kinds:
            raise SupportTableError(f"{triple!r} 未声明任何 Kind")
        if not entry.runner.strip():
            raise SupportTableError(f"{triple!r} 未声明运行器")

        allowed = {kind for kind in Kind if entry.target.os in kind.oses}
        invalid = entry.kinds - allowed
        if invalid:
            names = join_repr(sorted(kind.key for kind in invalid))
            raise SupportTableError(f"{triple!r} 声明了 {entry.target.os.value!r} 不支持的载荷: {names}")

        prefix = _RUNNER_PREFIXES[entry.target.os]
        if not entry.runner.startswith(prefix):
            message = (
                f"{triple!r} 的 runner {entry.runner!r} 与目标系统 {entry.target.os.value!r} "
                f"不匹配，应以 {prefix!r} 开头"
            )
            raise SupportTableError(message)

    unknown_excluded = _QUALITY_EXCLUDED_TARGETS - seen
    if unknown_excluded:
        names = join_repr(sorted(unknown_excluded))
        raise SupportTableError(f"质量门禁排除表包含未注册的目标: {names}")


def get(target: Target) -> SupportedTarget | None:
    """按 Target 查找，未注册返回 None"""
    return _BY_TRIPLE.get(target.triple)


def require(target: Target, action: Action) -> SupportedTarget:
    """要求目标开放指定动作档位，未注册与未开放分别抛错"""
    entry = get(target)
    if entry is None:
        raise UnsupportedTargetError(f"目标三元组 {target.triple!r} 未在支持表中注册")
    entry.require(action)
    return entry


def entries(action: Action) -> tuple[SupportedTarget, ...]:
    """开放指定动作档位的全部注册项，保持声明顺序"""
    return tuple(entry for entry in SUPPORTED_TARGETS if entry.supports(action))


def release_entries() -> tuple[SupportedTarget, ...]:
    """release门禁矩阵：同时开放 BUILD 与 RELEASE 的注册项"""
    return tuple(entry for entry in SUPPORTED_TARGETS if entry.actions >= RELEASE_ACTIONS)


def quality_entries() -> tuple[SupportedTarget, ...]:
    """质量门禁矩阵：开放 CHECK/TEST 且不在排除表中的注册项"""
    return tuple(
        entry
        for entry in SUPPORTED_TARGETS
        if entry.actions >= QUALITY_ACTIONS and entry.target.triple not in _QUALITY_EXCLUDED_TARGETS
    )


def targets(action: Action) -> tuple[Target, ...]:
    """开放指定动作档位的目标三元组，保持声明顺序"""
    return tuple(entry.target for entry in entries(action))


def kinds(target: Target) -> frozenset[Kind]:
    """该目标可产出的全部载荷，未注册抛 UnsupportedTargetError"""
    entry = get(target)
    if entry is None:
        raise UnsupportedTargetError(f"目标三元组 {target.triple!r} 未在支持表中注册")
    return entry.kinds


validate()


def is_supported(target: Target, action: Action) -> SupportedTarget:
    """
    校验目标可在宿主上执行指定档位，通过则返回支持表条目
    """
    entry = get(target)
    if entry is None:
        known = join_repr(item.target.triple for item in entries(Action.BUILD))
        raise SupportedError(f"目标三元组 {target.triple!r} 未在支持表中注册；当前可构建: {known}")

    if not entry.supports(action):
        opened = join_repr(sorted(item.value for item in entry.actions))
        raise SupportedError(f"目标 {target.triple!r} 未开放 {action.value!r} 档位，目前已开放: {opened}")

    return entry

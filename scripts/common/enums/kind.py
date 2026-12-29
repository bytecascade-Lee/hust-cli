#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
载荷类型

hust-cli 以便携压缩包发布，各系统统一使用 zip。
"""

from collections.abc import Mapping
from enum import Enum, StrEnum
from types import MappingProxyType
from typing import override

from common.enums.os import OS
from util.str_format import join_repr


class KindOSError(Exception):
    """载荷类型不支持目标操作系统"""


class KindStyle(StrEnum):
    """载荷的产出方式"""

    PORTABLE = "portable"


class Kind(Enum):
    """发布载荷类型"""

    PORTABLE = (KindStyle.PORTABLE, ((OS.WINDOWS, ".zip"), (OS.MACOS, ".zip"), (OS.LINUX, ".zip")))

    def __init__(self, style: KindStyle, extensions: tuple[tuple[OS, str], ...]) -> None:
        self.key = self.name.lower()
        self.style = style
        self.extensions: Mapping[OS, str] = MappingProxyType(dict(extensions))
        self.oses = frozenset(self.extensions)

    @classmethod
    def kinds(cls) -> tuple["Kind", ...]:
        return tuple(kind for kind in cls)

    @property
    def local_only(self) -> bool:
        return False

    def suffix(self, os: OS) -> str:
        """该载荷在指定系统上的扩展名，系统不匹配时抛 KindOSError"""
        if os not in self.oses:
            raise KindOSError(
                f"载荷 {self.key!r} 不支持 {os.value!r}，当前仅支持 {join_repr(o.value for o in self.oses)}"
            )
        return self.extensions[os]

    @property
    def label(self) -> str:
        return "Portable"

    @override
    def __str__(self) -> str:
        return self.key

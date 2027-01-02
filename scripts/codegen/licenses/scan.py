#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
从依赖包目录里取许可正文、版权行与 NOTICE 声明
"""

import re
from collections.abc import Iterable
from pathlib import Path

from .rules import SIGNATURES

_LICENSE_FILE_RE = re.compile(r"(?i)^(licen[cs]e|licensing|copying|unlicense)")
_NOTICE_FILE_RE = re.compile(r"(?i)^(notice|notices)(\.|$)")
# 真声明一律以大写 Copyright 或 © 起头；许可正文里被折行切出来的
# "copyright notice that is included..." / "copyright license to reproduce..." 是小写开头
_COPYRIGHT_LINE_RE = re.compile(r"^\s*(?:Copyright\b|©|\(C\))")
_COPYRIGHT_NOISE_RE = re.compile(r"(?i)copyright holders|notice that is included|license to reproduce")
_COPYRIGHT_PLACEHOLDER_RE = re.compile(r"(?i)\[yyyy]|\{yyyy}|\[name of copyright owner]|<year>|\byyyy\b")
_BLANK_RUN_RE = re.compile(r"\n{3,}")

#: 单个文本文件的上限：超过的视为"非许可正文"
_MAX_TEXT_BYTES = 48_000


def _read_text(path: Path) -> str | None:
    """使用 UTF-8 解码为文本；二进制或无法解码时返回 None"""
    try:
        raw = path.read_bytes()
    except OSError:
        return None
    if b"\x00" in raw[:4096]:
        return None
    return raw.decode("utf-8", errors="replace")


def _license_files(root: Path | None) -> list[Path]:
    """包目录里的许可文件"""
    if root is None or not root.is_dir():
        return []
    return [
        entry
        for entry in sorted(root.iterdir())
        if entry.is_file() and _LICENSE_FILE_RE.match(entry.name) and entry.stat().st_size <= _MAX_TEXT_BYTES
    ]


def _detect_ids(name: str, text: str) -> tuple[str, ...]:
    """按正文特征确认许可 id"""
    lowered = text.lower()
    for ids, markers in SIGNATURES:
        if all(marker in lowered for marker in markers):
            return ids
    raised = name.upper()
    if "MIT" in raised:
        return ("MIT",)
    if "APACHE" in raised:
        return ("Apache-2.0",)
    if "BSD" in raised:
        return ("BSD-3-Clause",) if "3" in raised else ("BSD-2-Clause",)
    if "UNLICENSE" in raised:
        return ("Unlicense",)
    return ()


def license_file_ids(path: Path) -> tuple[str, ...]:
    """从 `license-file` 指定的文件识别许可 id"""
    if not path.is_file() or path.stat().st_size > _MAX_TEXT_BYTES:
        return ()
    text = _read_text(path)
    if text is None:
        return ()
    return _detect_ids(path.name, text)


def _clean_license_text(text: str) -> str:
    """去掉正文之前属于某个组件的版权抬头，再压掉多余空行"""
    kept: list[str] = []
    in_header = True
    for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"):
        stripped = line.rstrip()
        if in_header:
            if not stripped.strip():
                continue
            if _COPYRIGHT_LINE_RE.match(stripped):
                continue
            in_header = False
        kept.append(stripped)
    return _BLANK_RUN_RE.sub("\n\n", "\n".join(kept)).strip()


def _scan_licenses(root: Path | None) -> dict[str, str]:
    """扫一个包目录，返回 `{许可 id: 正文}`"""
    found: dict[str, str] = {}
    for entry in _license_files(root):
        text = _read_text(entry)
        if text is None:
            continue
        cleaned = _clean_license_text(text)
        for license_id in _detect_ids(entry.name, text):
            found.setdefault(license_id, cleaned)
    return found


def _copyright_declarations(files: Iterable[Path]) -> list[str]:
    """从许可文件列表里抽版权行"""
    declarations: list[str] = []
    for entry in files:
        text = _read_text(entry)
        if text is None:
            continue
        for line in text.split("\n"):
            candidate = " ".join(line.split())
            if not _COPYRIGHT_LINE_RE.match(candidate):
                continue
            if _COPYRIGHT_PLACEHOLDER_RE.search(candidate) or _COPYRIGHT_NOISE_RE.search(candidate):
                continue
            if candidate not in declarations:
                declarations.append(candidate)
    return declarations


def copyright_of(root: Path | None, fallback: str) -> str:
    """从包内许可文件里抽版权行，抽不到就退回作者字段"""
    declarations = _copyright_declarations(_license_files(root))
    if declarations:
        return "; ".join(declarations[:2])
    return fallback


def copyright_of_file(path: Path | None, fallback: str) -> str:
    """从单个许可文件里抽版权行，抽不到就退回给定文本"""
    if path is None or not path.is_file() or path.stat().st_size > _MAX_TEXT_BYTES:
        return fallback
    declarations = _copyright_declarations([path])
    if declarations:
        return declarations[0]
    return fallback


def collect_notices(root: Path | None) -> tuple[tuple[str, str], ...]:
    """收集包目录下的 NOTICE 文本，返回 `((文件名, 文本), ...)`"""
    if root is None or not root.is_dir():
        return ()
    notices: list[tuple[str, str]] = []
    for entry in sorted(root.iterdir()):
        if not entry.is_file() or not _NOTICE_FILE_RE.match(entry.name):
            continue
        if entry.stat().st_size > _MAX_TEXT_BYTES:
            continue
        text = _read_text(entry)
        if text is None:
            continue
        normalized = text.replace("\r\n", "\n").replace("\r", "\n").strip()
        if normalized:
            notices.append((entry.name, normalized))
    return tuple(notices)


def collect_texts(
    roots: Iterable[Path | None],
    extra_files: Iterable[Path | None] = (),
) -> dict[str, str]:
    """把各组件自带的许可正文汇总成 `{id: 正文}`，同一 id 只留第一次命中的一份"""
    texts: dict[str, str] = {}
    for root in roots:
        for license_id, text in _scan_licenses(root).items():
            texts.setdefault(license_id, text)
    for path in extra_files:
        if path is None or not path.is_file() or path.stat().st_size > _MAX_TEXT_BYTES:
            continue
        text = _read_text(path)
        if text is None:
            continue
        cleaned = _clean_license_text(text)
        for license_id in _detect_ids(path.name, text):
            texts.setdefault(license_id, cleaned)
    return texts

#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
站点字体准备与裁剪

下载 Maple Mono NF CN v8.1 官方归档，按站点实际字符集裁剪为 WOFF2，输出到 web/site/static/fonts/。
"""

import hashlib
import logging
import os
import shutil
import urllib.error
import urllib.request
import uuid
import zipfile
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

from build import hasher
from common.constant.paths import (
    RESOURCES_FONTS_DIR,
    RESOURCES_LICENSES_DIR,
    SITE_DIR,
    SITE_FONT_OUTPUT_DIR,
)
from common.logger import info, success, warning
from util.fs import relative_path, write_if_changed

logging.getLogger("fontTools").setLevel(logging.ERROR)

MAPLE_VERSION = "8.1"
MAPLE_ARCHIVE_NAME = "MapleMono-NF-CN.zip"
MAPLE_FONT_NAME = "MapleMono-NF-CN-Regular.ttf"
MAPLE_DOWNLOAD_URL = (
    f"https://github.com/subframe7536/maple-font/releases/download/v{MAPLE_VERSION}/{MAPLE_ARCHIVE_NAME}"
)
MAPLE_ARCHIVE_SHA256 = "34a1cd03048c3a6f9e388e0ee34fdbb4c29fb466d33cf9864e90c71775ee3265"
MAPLE_LICENSE_PATH = RESOURCES_LICENSES_DIR / "maple-mono-ofl.txt"

FONT_PATH_ENV = "HUST_CLI_MAPLE_MONO_FONT_PATH"
OUTPUT_FONT_NAME = "hust-mono-cn.woff2"
OUTPUT_CSS_NAME = "fonts.css"
OUTPUT_LICENSE_NAME = "OFL.txt"
FONT_FAMILY = "Hust Mono"
FONT_SUBFAMILY = "Regular"
FONT_WEIGHT = 400

_SOURCE_SUFFIXES = frozenset({".svelte", ".ts", ".css", ".html"})
_DOWNLOAD_TIMEOUT = 300


class FontError(Exception):
    """字体准备、校验或裁剪失败"""


def _temp_part_path(directory: Path, name: str) -> Path:
    return directory / f"{Path(name).stem}.{uuid.uuid4().hex[:8]}.part"


def _download_archive(destination: Path | None = None) -> Path:
    destination = destination or RESOURCES_FONTS_DIR
    destination.mkdir(parents=True, exist_ok=True)
    archive_path = destination / MAPLE_ARCHIVE_NAME
    temp_path = _temp_part_path(destination, MAPLE_FONT_NAME)

    info(f"下载 Maple Mono v{MAPLE_VERSION}: {MAPLE_DOWNLOAD_URL}")
    digest = hashlib.sha256()
    request = urllib.request.Request(
        MAPLE_DOWNLOAD_URL,
        headers={"User-Agent": f"hust-cli-site-fonts/{MAPLE_VERSION}"},
    )
    try:
        with urllib.request.urlopen(request, timeout=_DOWNLOAD_TIMEOUT) as response, open(temp_path, "wb") as file:
            while chunk := response.read(1024 * 1024):
                _ = file.write(chunk)
                digest.update(chunk)
    except (OSError, urllib.error.URLError) as error:
        temp_path.unlink(missing_ok=True)
        raise FontError(f"下载字体归档失败: {error}") from error

    actual = digest.hexdigest()
    if actual != MAPLE_ARCHIVE_SHA256:
        temp_path.unlink(missing_ok=True)
        raise FontError(f"字体归档 sha256 不匹配: 期望 {MAPLE_ARCHIVE_SHA256}，实际 {actual}")

    _ = temp_path.replace(archive_path)
    info(f"字体归档校验通过: {relative_path(archive_path)}")
    return archive_path


def _extract_font(archive_path: Path) -> Path:
    destination = archive_path.parent
    font_path = destination / MAPLE_FONT_NAME
    temp_path = _temp_part_path(destination, MAPLE_FONT_NAME)
    try:
        with zipfile.ZipFile(archive_path) as archive:
            try:
                member = archive.getinfo(MAPLE_FONT_NAME)
            except KeyError as error:
                raise FontError(f"字体归档缺少 {MAPLE_FONT_NAME!r}: {relative_path(archive_path)}") from error
            with archive.open(member) as source, open(temp_path, "wb") as target:
                shutil.copyfileobj(source, target)
        _ = temp_path.replace(font_path)
    except (OSError, zipfile.BadZipFile) as error:
        raise FontError(f"解压字体失败: {relative_path(archive_path)}: {error}") from error
    finally:
        temp_path.unlink(missing_ok=True)

    archive_path.unlink(missing_ok=True)
    info(f"已准备字体文件: {relative_path(font_path)}")
    return font_path


def ensure_source_font() -> Path:
    """按 本地资源 -> 环境变量 -> 官方归档 的顺序定位源字体"""
    resource_font = RESOURCES_FONTS_DIR / MAPLE_FONT_NAME
    if resource_font.is_file():
        info(f"使用已下载的字体: {relative_path(resource_font)}")
        return resource_font

    env_value = os.environ.get(FONT_PATH_ENV, "").strip()
    if env_value:
        env_path = Path(env_value).expanduser()
        if not env_path.is_file():
            raise FontError(f"环境变量 {FONT_PATH_ENV} 指向的字体不存在: {env_value!r}")
        info(f"使用环境变量指定的字体: {str(env_path)!r}")
        return env_path

    archive_path = RESOURCES_FONTS_DIR / MAPLE_ARCHIVE_NAME
    if archive_path.is_file():
        actual = hasher.digest(archive_path)
        if actual == MAPLE_ARCHIVE_SHA256:
            info(f"使用已缓存的字体归档: {relative_path(archive_path)}")
            return _extract_font(archive_path)
        warning(f"已缓存的字体归档 sha256 不匹配，重新下载: {relative_path(archive_path)}")
        archive_path.unlink(missing_ok=True)

    return _extract_font(_download_archive())


def collect_chars() -> str:
    """收集站点源码中实际出现的字符，并补齐可打印 ASCII"""
    chars: set[str] = set(chr(code) for code in range(0x20, 0x7F))
    source_dir = SITE_DIR / "src"
    if not source_dir.is_dir():
        raise FontError(f"站点源码目录不存在: {relative_path(source_dir)}")

    for path in sorted(source_dir.rglob("*")):
        if path.is_file() and path.suffix in _SOURCE_SUFFIXES:
            chars.update(path.read_text(encoding="utf-8"))

    # U+2060 是防止换行的不可见控制字符，不是需要渲染的字形
    return "".join(sorted(char for char in chars if char >= " " and char != "\u2060"))


def _rename_font(font: TTFont) -> None:
    replacements = {
        1: FONT_FAMILY,
        2: FONT_SUBFAMILY,
        4: f"{FONT_FAMILY} {FONT_SUBFAMILY}",
        6: f"{FONT_FAMILY.replace(' ', '')}-{FONT_SUBFAMILY}",
        16: FONT_FAMILY,
        17: FONT_SUBFAMILY,
        21: FONT_FAMILY,
        22: FONT_SUBFAMILY,
    }
    name_table = font["name"]
    for record in list(name_table.names):
        if record.nameID in replacements:
            name_table.setName(
                replacements[record.nameID],
                record.nameID,
                record.platformID,
                record.platEncID,
                record.langID,
            )


def _check_coverage(font: TTFont, chars: str) -> None:
    cmap = font.getBestCmap() or {}
    missing = [char for char in chars if ord(char) not in cmap]
    if missing:
        sample = " ".join(f"U+{ord(char):04X}" for char in missing[:10])
        more = f" 等 {len(missing)} 个" if len(missing) > 10 else ""
        raise FontError(f"字体缺少站点所需字符: {sample}{more}")


def subset_font(source: Path, chars: str, output: Path) -> None:
    """按字符集裁剪字体并写出 WOFF2；支持静态字体与可变字体"""
    try:
        font = TTFont(source, recalcTimestamp=False)
    except Exception as error:
        raise FontError(f"读取字体失败: {str(source)!r}: {error}") from error

    try:
        if "fvar" in font:
            axes = {axis.axisTag for axis in font["fvar"].axes}
            if "wght" in axes:
                font = instantiateVariableFont(font, {"wght": FONT_WEIGHT})
        font.recalcTimestamp = False

        _check_coverage(font, chars)
        _rename_font(font)

        options = subset.Options()
        options.layout_features = ["*"]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(text=chars)
        subsetter.subset(font)
        font.flavor = "woff2"

        output.parent.mkdir(parents=True, exist_ok=True)
        temp_path = _temp_part_path(output.parent, output.name)
        try:
            _ = font.save(temp_path)
            _ = temp_path.replace(output)
        finally:
            temp_path.unlink(missing_ok=True)
    except FontError:
        raise
    except Exception as error:
        raise FontError(f"字体裁剪失败: {error}") from error


def _font_css() -> str:
    return (
        "@font-face {\n"
        f'  font-family: "{FONT_FAMILY}";\n'
        f'  src: url("./{OUTPUT_FONT_NAME}") format("woff2");\n'
        "  font-style: normal;\n"
        f"  font-weight: {FONT_WEIGHT};\n"
        "  font-display: swap;\n"
        "}\n"
    )


def build_fonts() -> Path:
    """准备字体并生成站点静态资源，返回生成的 WOFF2 路径"""
    source = ensure_source_font()
    chars = collect_chars()
    output_dir = SITE_FONT_OUTPUT_DIR
    output = output_dir / OUTPUT_FONT_NAME

    if not MAPLE_LICENSE_PATH.is_file():
        raise FontError(f"缺少 Maple Mono 许可证文件: {relative_path(MAPLE_LICENSE_PATH)}")

    info(f"裁剪站点字体: {relative_path(source)} -> {relative_path(output)}（{len(chars)} 个字符）")
    subset_font(source, chars, output)

    _ = write_if_changed(output_dir / OUTPUT_CSS_NAME, _font_css())
    _ = write_if_changed(
        output_dir / OUTPUT_LICENSE_NAME,
        MAPLE_LICENSE_PATH.read_text(encoding="utf-8"),
    )
    success(f"站点字体已生成: {relative_path(output)}")
    return output

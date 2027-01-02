#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
`Component` 列表 -> 整份 Markdown
"""

from collections import Counter
from collections.abc import Sequence

from .components import Component
from .errors import NoticesError
from .rules import LICENSE_PREFERENCE

HEADER = "<!-- 本文件由 scripts/codegen/licenses 自动生成，依赖变动后运行 just code 更新并提交，请勿手改。 -->\n\n"


def _normalize_anchor(anchor: str) -> str:
    return anchor.lower().replace(".", "")


def _cell(text: str) -> str:
    return " ".join(text.replace("|", "\\|").split())


def _table(components: Sequence[Component]) -> list[str]:
    """渲染一张组件表"""
    rows = ["| 序号 | 组件 | 版本 | 许可证 | 版权 |", "| --- | --- | --- | --- | --- |"]
    for index, component in enumerate(sorted(components, key=lambda item: (item.name, item.version)), start=1):
        licenses = [f"[{license_id}](#{_normalize_anchor(license_id)})" for license_id in component.licenses]
        licenses_line = " + ".join(licenses)
        rows.append(
            f"| {index} | {_cell(component.name)} | {_cell(component.version)} "
            f"| {licenses_line} | {_cell(component.copyright)} |"
        )
    return rows


def _summary(components: Sequence[Component]) -> list[str]:
    """按主要许可证统计组件数"""
    counts = Counter(component.licenses[0] for component in components)
    rows = ["| 许可证 | 组件数 |", "| --- | ---: |"]
    for license_id, count in sorted(counts.items(), key=lambda item: (-item[1], item[0])):
        rows.append(f"| {license_id} | {count} |")
    return rows


def _text_order(used: Sequence[str]) -> list[str]:
    """许可正文的排列"""
    ordered = [license_id for license_id in LICENSE_PREFERENCE if license_id in used]
    ordered.extend(sorted(set(used) - set(ordered)))
    return ordered


def _notices_section(components: Sequence[Component]) -> list[str]:
    """依赖自带的 NOTICE 文本，原样保留"""
    with_notices = [component for component in components if component.notices]
    if not with_notices:
        return []
    lines = [
        "## 组件附加声明（NOTICE）",
        "",
        "以下组件随包附带 NOTICE 文件，按原样保留：",
        "",
    ]
    for component in with_notices:
        lines.extend([f"### {component.name} {component.version}", ""])
        for filename, text in component.notices:
            lines.extend([f"来自 `{filename}`：", "", "```text", text, "```", ""])
    return lines


def _groups(components: Sequence[Component]) -> list[tuple[str, list[Component]]]:
    """按组件所属分组汇总，保持首次出现顺序"""
    grouped: dict[str, list[Component]] = {}
    for component in components:
        grouped.setdefault(component.group, []).append(component)
    return list(grouped.items())


def render(components: Sequence[Component], texts: dict[str, str]) -> str:
    """拼出整份 Markdown

    :raise NoticesError: 某个用到的许可 id 在所有依赖里均找不到正文
    """
    used: list[str] = []
    for component in components:
        for license_id in component.licenses:
            if license_id not in used:
                used.append(license_id)

    inventory: list[str] = []
    for group, members in _groups(components):
        inventory.extend([f"### {group}（{len(members)} 个）", "", *_table(members), ""])

    lines = [
        "# 第三方许可证与声明",
        "",
        "本应用包含下列第三方开源组件，各组件的著作权归其作者所有。",
        "",
        "## 许可类型汇总",
        "",
        *_summary(components),
        "",
        "注：同时适用多个许可证的组件，按其中较宽松的一项计入本表。",
        "",
        "## 组件清单",
        "",
        *inventory,
        "## 许可证内容",
        "",
        "同一许可证的正文只列一次；各组件的版权声明见上方清单。",
        "",
    ]

    for license_id in _text_order(used):
        text = texts.get(license_id)
        if text is None:
            raise NoticesError(
                f"许可证 {license_id!r} 的正文没能在任何依赖中找到；"
                f"请按照 SPDX 向 scripts/codegen/licenses/rules.py 的 SIGNATURES 补一条特征串，再重新生成"
            )
        lines.extend([f"### {license_id}", "", "```text", text, "```", ""])

    lines.extend(_notices_section(components))
    return HEADER + "\n".join(lines).rstrip("\n") + "\n"

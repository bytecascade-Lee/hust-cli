#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
Lint 入口

顺序执行：
    Rust 格式检查 -> Rust lint -> 脚本入口 -> 脚本格式检查 -> 脚本 lint -> 脚本类型
    -> 站点格式检查 -> 站点 lint -> 站点类型

用法:
    uv run ./scripts/lint.py -t x86_64-pc-windows-msvc
    uv run ./scripts/lint.py --target x86_64-pc-windows-msvc
"""

import argparse
import re
import sys
from collections.abc import Callable

from cli import basedpyright, cargo, pnpm, ruff, rustc
from common import support
from common.constant.paths import SCRIPTS_DIR
from common.entity.target import Target, UnsupportedTargetError
from common.enums.action import Action
from common.logger import error, info, success
from util.sigint import graceful_sigint, never_interrupted
from util.str_format import join_repr

MANUAL_TOOL_DIR = SCRIPTS_DIR / "tool"
_ENTRY_POINT_RE = re.compile(r'^if __name__ == ["\']__main__["\']:', re.MULTILINE)


class LintError(Exception):
    """仓库自身的约定被破坏"""


def _check_entry_points() -> None:
    stray = sorted(
        path.relative_to(SCRIPTS_DIR).as_posix()
        for path in SCRIPTS_DIR.rglob("*.py")
        if path.parent not in (SCRIPTS_DIR, MANUAL_TOOL_DIR)
        and _ENTRY_POINT_RE.search(path.read_text(encoding="UTF-8"))
    )
    if stray:
        raise LintError(f"包内出现 __main__: {join_repr(stray)}；包只提供函数，需要手动触发就在根上建入口")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Lint 入口: Rust 格式 / lint，以及脚本检查")
    _ = parser.add_argument("-t", "--target", required=True, metavar="TRIPLE", help="完整 Rust 目标三元组")
    return parser.parse_args()


def main(*, is_interrupted: Callable[[], bool] = never_interrupted) -> int:
    args = parse_args()

    target = Target(rustc.resolve_triple(args.target))
    info(f"当前目标三元组为 {target.triple!r}")

    _ = support.is_supported(target, Action.CHECK)

    info("检查 Rust 格式")
    cargo.check_format()
    if is_interrupted():
        return 0

    info("检查 Rust lint")
    cargo.lint(target)
    if is_interrupted():
        return 0

    info("检查站点格式")
    pnpm.check_format()
    if is_interrupted():
        return 0

    info("检查站点 lint")
    pnpm.lint()
    if is_interrupted():
        return 0

    info("检查站点类型")
    pnpm.typecheck()

    info("检查脚本入口")
    _check_entry_points()
    if is_interrupted():
        return 0

    info("检查脚本格式")
    ruff.check_format()
    if is_interrupted():
        return 0

    info("检查脚本 lint")
    ruff.lint()
    if is_interrupted():
        return 0

    info("检查脚本类型")
    basedpyright.typecheck()
    if is_interrupted():
        return 0

    success("Rust、Python scripts 与 web site 的 lint 通过")
    return 0


if __name__ == "__main__":
    with graceful_sigint() as is_interrupted:
        try:
            sys.exit(main(is_interrupted=is_interrupted))
        except (
            support.SupportedError,
            LintError,
            basedpyright.BasedpyrightError,
            cargo.CargoError,
            pnpm.PnpmError,
            ruff.RuffError,
            rustc.RustcError,
            UnsupportedTargetError,
        ) as e:
            if not is_interrupted():
                error(f"Lint 失败: {e}")
                sys.exit(1)

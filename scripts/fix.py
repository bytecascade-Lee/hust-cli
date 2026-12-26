#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
自动修复入口

顺序执行：
    Rust 编译器建议 -> Rust clippy 建议 -> 脚本 lint 建议

用法:
    uv run ./scripts/fix.py -t x86_64-pc-windows-msvc
    uv run ./scripts/fix.py --target x86_64-pc-windows-msvc
"""

import argparse
import sys
from collections.abc import Callable

from cli import cargo, ruff, rustc
from common import gate
from common.entity.target import Target, UnsupportedTargetError
from common.enums.action import Action
from common.logger import error, info, success
from util.sigint import graceful_sigint, never_interrupted


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="自动修复入口：应用 Rust 与脚本的安全自动修复")
    _ = parser.add_argument("-t", "--target", required=True, metavar="TRIPLE", help="完整 Rust 目标三元组")
    return parser.parse_args()


def main(*, is_interrupted: Callable[[], bool] = never_interrupted) -> int:
    args = parse_args()

    target = Target(rustc.resolve_triple(args.target))
    info(f"当前目标三元组为 {target.triple!r}")

    _ = gate.ensure(target, Action.CHECK, host=rustc.host_target())

    info("修复 Rust 编译器建议")
    cargo.fix(target)
    if is_interrupted():
        return 0

    info("修复 Rust clippy 建议")
    cargo.clippy_fix(target)
    if is_interrupted():
        return 0

    info("修复脚本 lint 建议")
    ruff.fix()

    success("Rust 与脚本自动修复完成")
    return 0


if __name__ == "__main__":
    with graceful_sigint() as is_interrupted:
        try:
            sys.exit(main(is_interrupted=is_interrupted))
        except (
            gate.GateError,
            cargo.CargoError,
            ruff.RuffError,
            rustc.RustcError,
            UnsupportedTargetError,
        ) as e:
            if not is_interrupted():
                error(f"自动修复失败: {e}")
                sys.exit(1)

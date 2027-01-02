#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
Web 站点统一入口

目前将参数原样透传给 web/site 下的 pnpm；dev / build 前会同步准备站点字体。

用法:
    uv run ./scripts/site.py dev
    uv run ./scripts/site.py check
    uv run ./scripts/site.py install
"""

import sys
from collections.abc import Callable, Sequence

from cli import pnpm
from cli.pnpm import PnpmError
from common.logger import error, info
from util.sigint import graceful_sigint, never_interrupted
from website.fonts import FontError, build_fonts

_FONT_COMMANDS = frozenset({"dev", "build"})


def main(args: Sequence[str] | None = None, *, is_interrupted: Callable[[], bool] = never_interrupted) -> int:
    extra = list(sys.argv[1:] if args is None else args)
    if extra and extra[0] in _FONT_COMMANDS:
        _ = build_fonts()
        if is_interrupted():
            return 0

    pnpm.passthrough(extra)
    info(f"站点操作完成: pnpm {' '.join(extra)}".rstrip())
    return 0


if __name__ == "__main__":
    with graceful_sigint() as is_interrupted:
        try:
            sys.exit(main(is_interrupted=is_interrupted))
        except (FontError, PnpmError) as e:
            if not is_interrupted():
                error(f"站点操作失败: {e}")
                sys.exit(1)

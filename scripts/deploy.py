#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
Web 站点构建入口

用法:
    uv run ./scripts/deploy.py
    BASE_PATH=/hust-cli uv run ./scripts/deploy.py
"""

import os
import sys
from collections.abc import Callable

from cli.pnpm import PnpmError
from common.logger import error, info
from util.sigint import graceful_sigint, never_interrupted
from website.deploy import DeployError, build_site
from website.fonts import FontError, build_fonts


def main(*, is_interrupted: Callable[[], bool] = never_interrupted) -> int:
    _ = build_fonts()
    if is_interrupted():
        return 0
    _ = build_site(os.environ.get("BASE_PATH"))
    if is_interrupted():
        return 0
    info("站点构建完成")
    return 0


if __name__ == "__main__":
    with graceful_sigint() as is_interrupted:
        try:
            sys.exit(main(is_interrupted=is_interrupted))
        except (DeployError, PnpmError, FontError) as e:
            if not is_interrupted():
                error(f"站点构建失败: {e}")
                sys.exit(1)

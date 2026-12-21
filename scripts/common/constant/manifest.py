#!/usr/bin/env python3
# -*- coding: UTF-8 -*-

"""
发布清单的契约常量
"""

# 发布清单的 schema_version
MANIFEST_SCHEMA_VERSION = 4

# 发布产物签名对应的验签公钥；与本地 TAURI_SIGNING_PRIVATE_KEY 配对
MANIFEST_PUBKEY = (
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDdEMDAzRjRENkMxRjNEMTQK"
    "UldRVVBSOXNUVDhBZlRFRWlsZTJBVmJpbUcvenRKRjZvSVdKUTZHSXNzaHB5TEdZR3IzcnJYZHoK"
)

# DEVELOP 源：本地联调服务的监听地址
DEVELOP_HOST = "localhost"
DEVELOP_PORT = 14654
DEVELOP_PREFIX = "/hust-cli"
DEVELOP_BASE = f"http://{DEVELOP_HOST}:{DEVELOP_PORT}{DEVELOP_PREFIX}"

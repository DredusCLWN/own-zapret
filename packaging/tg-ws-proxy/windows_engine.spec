# -*- mode: python ; coding: utf-8 -*-
# Headless tg-ws-proxy engine (no system tray). Built by scripts/Build-TgWsProxyEngine.ps1

import os
import sys

block_cipher = None

src_root = os.environ.get("TG_WS_PROXY_SRC")
if not src_root:
    raise SystemExit("TG_WS_PROXY_SRC is not set")

entry = os.path.join(src_root, "proxy", "tg_ws_proxy.py")

a = Analysis(
    [entry],
    pathex=[src_root],
    binaries=[],
    datas=[],
    hiddenimports=[
        "cryptography.hazmat.primitives.ciphers",
        "cryptography.hazmat.primitives.ciphers.algorithms",
        "cryptography.hazmat.primitives.ciphers.modes",
        "cryptography.hazmat.backends.openssl",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.zipfiles,
    a.datas,
    [],
    name=os.environ.get("TG_WS_PROXY_ENGINE_NAME", "TgWsProxy_engine_windows"),
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=True,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)

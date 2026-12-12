<div align="center">

<img src="native/assets/icon.png" width="72" alt="OwnZapret"/>

# OwnZapret

DPI bypass for Windows 10/11.  
A native GUI wrapper over Flowseal (zapret) strategies and a Telegram WS proxy.

[![Version](https://img.shields.io/badge/version-0.3.0-4a5568?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-2b6cb0?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases)
[![Built with Rust](https://img.shields.io/badge/Rust-edition%202024-b7472a?style=flat-square)](https://www.rust-lang.org)
[![Release](https://img.shields.io/badge/release-v0.3.0-553c9a?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases/tag/v0.3.0)

</div>

---

## Overview

OwnZapret is a lightweight native wrapper for managing deep packet inspection (DPI)
bypasses. Built on Rust and Win32, it requires no .NET, WebView, or third-party
runtimes. The interface is implemented with egui in a modern flat style.

## Features

| Area | Description |
|---|---|
| **Profile selection** | Probes target availability and picks the optimal bypass strategy |
| **DPI bypass** | Start and stop the bypass with one click using the selected profile |
| **Telegram proxy** | A dedicated WebSocket proxy for Telegram |
| **Updates** | SHA-256 verification and rollback on a failed Flowseal install |
| **Diagnostics** | TCP/HTTP/CDN availability checks with a clear log view |

## Quick start

1. Download the [v0.3.0](https://github.com/DredusCLWN/own-zapret/releases/tag/v0.3.0) release.
2. Extract the archive and run `ownzapret.exe`.
3. Click **«От администратора»** (Run as administrator) to start the bypass (administrator rights required).
4. Select a profile and enable the bypass.

## Building from source

Requires Rust and MSVC.

```powershell
# Unit tests
cargo test --manifest-path native/Cargo.toml

# Build the distribution into dist/
scripts/Build-OwnZapret-Rust.ps1
```

## Credits

- [Flowseal / zapret](https://github.com/Flowseal/zapret-discord-youtube) — bypass strategies
- [ValdikSS / WinDivert](https://github.com/bol-van/zapret-win-divert) — packet interception

---

<div align="center">

[Русский](README.md) · [Releases](https://github.com/DredusCLWN/own-zapret/releases) · [Issues](https://github.com/DredusCLWN/own-zapret/issues)

</div>

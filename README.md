<div align="center">

<img src="native/assets/icon.png" width="72" alt="OwnZapret"/>

# OwnZapret

Обход DPI-блокировок для Windows 10/11.  
Нативная GUI-оболочка над стратегиями Flowseal (zapret) и Telegram WS-прокси.

[![Version](https://img.shields.io/badge/version-0.3.0-4a5568?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-2b6cb0?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases)
[![Built with Rust](https://img.shields.io/badge/Rust-edition%202024-b7472a?style=flat-square)](https://www.rust-lang.org)
[![Release](https://img.shields.io/badge/release-v0.3.0-553c9a?style=flat-square)](https://github.com/DredusCLWN/own-zapret/releases/tag/v0.3.0)

</div>

---

## Обзор

OwnZapret — лёгкая нативная оболочка для управления обходом глубокой инспекции пакетов
(DPI). Построена на Rust и Win32, не требует .NET, WebView или сторонних рантаймов.
Интерфейс реализован на egui в современном плоском стиле.

## Возможности

| Раздел | Описание |
|---|---|
| **Подбор профиля** | Диагностика доступности целей и выбор оптимальной стратегии обхода |
| **Обход DPI** | Запуск и остановка обхода одним кликом с выбранным профилем |
| **Telegram-прокси** | Отдельный WebSocket-прокси для Telegram |
| **Обновления** | Проверка SHA-256 и откат при неудачной установке Flowseal |
| **Диагностика** | Проверка TCP/HTTP/CDN-доступности с наглядным журналом |

## Быстрый старт

1. Скачайте релиз [v0.3.0](https://github.com/DredusCLWN/own-zapret/releases/tag/v0.3.0).
2. Распакуйте архив и запустите `ownzapret.exe`.
3. Для запуска обхода нажмите **«От администратора»** (требуются права администратора).
4. Выберите профиль и включите обход.

## Сборка из исходников

Требуется Rust и MSVC.

```powershell
# Модульные тесты
cargo test --manifest-path native/Cargo.toml

# Сборка поставки в dist/
scripts/Build-OwnZapret-Rust.ps1
```

## Благодарности

- [Flowseal / zapret](https://github.com/Flowseal/zapret-discord-youtube) — стратегии обхода
- [ValdikSS / WinDivert](https://github.com/bol-van/zapret-win-divert) — перехват трафика

---

<div align="center">

[English](README.en.md) · [Релизы](https://github.com/DredusCLWN/own-zapret/releases) · [Issues](https://github.com/DredusCLWN/own-zapret/issues)

</div>

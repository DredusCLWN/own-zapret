# OwnZapret

Обход блокировок для Windows 10/11 x64: GUI-оболочка над стратегиями
Flowseal (zapret) и отдельный Telegram WS-прокси. Актуальная реализация —
Rust + Win32 (`native/`), без .NET и WebView.

## Запуск и сборка

- Запуск: `Start-OwnZapret.bat` (берёт готовую поставку из `dist/OwnZapret-Rust-UI`,
  при отсутствии собирает её скриптом).
- Сборка поставки: `scripts/Build-OwnZapret-Rust.ps1` (нужен Rust и MSVC;
  суффиксы `-SkipTelegram` / `-OutputSuffix` дают Lite- и альтернативные варианты).
- Тесты: `cargo test --manifest-path native/Cargo.toml`.
- Иконка: `native/assets/icon.ico` (встраивается в exe через `native/build.rs`,
  окно получает её же из `native/assets/icon.png`). Перерисовать:
  `powershell -File scripts/New-OwnZapretIcon.ps1`.
- CLI: `--offline` — без автопроверки обновлений; `--root ПАПКА` — отдельная
  папка данных; `--smoke --root ПАПКА` — проверка конфигов и профилей без сети
  (результат в `smoke-result.json`); `--quit` — завершить запущенный экземпляр.

## Структура

| Каталог | Назначение |
|---|---|
| `native/` | Актуальное приложение: Rust, Win32-контролы, системный TLS. См. `native/README.md`, `native/PLAN.md`. |
| `flowseal/` | Стартовый снимок дистрибутива Flowseal (MIT, bol-van). Используется только как bootstrap; живая копия обновляется из GitHub releases в `%LOCALAPPDATA%\OwnZapret\zapret`. |
| `bundled/tg-ws-proxy/` | Вкоммиченные бинарники Telegram-движка для упаковки. |
| `packaging/` | Spec и лицензии сборки движка Windows. |
| `scripts/` | Сборка и запуск поставок. |
| `dist/` | Готовые поставки (артефакты сборки, в git не входят). |
| `OwnZapret.App`, `OwnZapret.Core` | **Frozen**: легаси C# WPF-версия. Не развивается; исходники сохранены для справки и миграции данных. |

## Данные и обновления

- Папка данных: `%LOCALAPPDATA%/OwnZapret` (config.json, zapret/, logs/).
  Форматы совместимы со старым Flowseal.
- Обновление Flowseal: при запуске (если включена настройка) приложение
  проверяет `Flowseal/zapret-discord-youtube` releases/latest; при более новой
  версии на главной странице появляется «Доступно обновление X.Y.Z» и кнопка
  «Обновить» (установка с проверкой SHA-256 и откатом через `zapret.previous`).
- Обновление приложения (скачивание своей поставки с GitHub) — в планах.

## Проверено / не проверено

- Модульные тесты покрывают конфиги, архивные пути, BAT-парсер, откаты
  обновления и hosts-блок; они не подтверждают работоспособность обхода у всех
  провайдеров — это зависит от сети пользователя.
- Реальные winws/Telegram и изменение системного hosts в автотестах не
  запускаются.
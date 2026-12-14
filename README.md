# ZeroTier GUI

Лёгкий кроссплатформенный клиент для управления сетями **ZeroTier One** на чистом Rust:
Windows, Linux и Android. Без веб-движков, без Electron и без тяжёлых обёрток — только
нативный GPU-ускоренный интерфейс (`egui`/`eframe` + OpenGL) и асинхронный `tokio`+`reqwest`.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│  [ZT]  ZeroTier                          Node ID 89e92ceee5   ● Online       │
├───────────────┬──────────────────────────────────────────────────────────────┤
│  Сети         │  Локальный сервис             ● Online   ZeroTier One 1.14.0│
│  Гайд         │  Токен: /var/lib/zerotier-one/authtoken.secret               │
│  Журнал       │  ────────────────────────────────────────────────────────────│
│  Настройки    │  Подключиться к сети          16 hex-символов                │
│               │  [ 8056c2e21c000001            ]  [ Подключить ]             │
│  ● Локальный  │  ────────────────────────────────────────────────────────────│
│    демон      │  Сети (2)                          обновлено только что      │
│               │  ┌────────────────────────────────────────────────────────┐  │
│               │  │ earth    PUBLIC   ● Подключена              [  on ]   │  │
│               │  │ 8056c2e21c000001  [Копировать]                        │  │
│               │  │ (10.147.20.42/24)                                     │  │
│               │  └────────────────────────────────────────────────────────┘  │
│       v0.1.0  │  ┌────────────────────────────────────────────────────────┐  │
│               │  │ home-lab  PRIVATE  ⚠ Требуется авторизация    [  on ]  │  │
│               │  │ a09acf0233a1b2c3  IP-адрес ещё не выдан               │  │
│               │  │ [Открыть Central] [Инструкция]                        │  │
│               │  └────────────────────────────────────────────────────────┘  │
└───────────────┴──────────────────────────────────────────────────────────────┘
```

## Готовые сборки

Все три платформы собираются и публикуются автоматически в GitHub Actions:
**[releases/latest](https://github.com/artemii14/ZeroTier-One-gui/releases/latest)**

| Платформа | Файл | Запуск |
|---|---|---|
| Linux x86_64 | `zerotier-gui-linux-x86_64.tar.gz` (≈3,7 МБ) | `tar -xzf zerotier-gui-linux-x86_64.tar.gz && ./zerotier-gui` |
| Windows x86_64 | `zerotier-gui-windows-x86_64.exe` (≈4,4 МБ) | двойной клик; SmartScreen → «Подробнее» → «Выполнить в любом случае» |
| Android (arm64-v8a, armeabi-v7a, x86_64) | `zerotier-gui-android.apk` (≈28 МБ) | `adb install -r zerotier-gui-android.apk` |

**Arch Linux (AUR)** — `yay -S zerotier-gui-bin` (готовый бинарник) или
`yay -S zerotier-gui` (сборка из исходников). Пакет зависит от `zerotier-one`, поэтому демон
ZeroTier ставится автоматически — отдельно качать его не нужно.

APK подписан debug-ключом — это сборка «поставить и попробовать», а не Play-релиз,
поэтому Android попросит разрешить установку из неизвестного источника. На телефоне нет
системного демона ZeroTier: управляйте демоном на компьютере через
`adb reverse tcp:9993 tcp:9993`, а токен вставьте в «Настройки → Токен».

## Возможности MVP

- **Статус сервиса**: `Online` / `Offline`, версия демона, Node ID (10 символов) с копированием.
- **Список сетей**: имя, Network ID, тип (PUBLIC/PRIVATE), статус, выданные IP,
  MAC/MTU/маршруты/DNS в раскрывающихся деталях.
- **Connect / Disconnect** одним тумблером (`POST` / `DELETE /network/{id}`).
- **Быстрое подключение** по 16-символьному Network ID с валидацией и понятными ошибками.
- **Интерактивный гайд** (вкладка + модальное окно): от регистрации в ZeroTier Central
  до авторизации устройства в Members и первого `ping`. С отметками прогресса,
  копированием команд и FAQ.
- **Журнал** с фильтрами и автопрокруткой, **диагностический отчёт** для буфера обмена
  (без токена).
- **Демо-режим**: полноценная имитация API, если демон не установлен — интерфейс можно
  изучать и тестировать без ZeroTier.
- **Адаптивная вёрстка**: боковое меню на десктопе, нижняя навигация на телефоне.

## Архитектура и выбор стека

| Компонент | Выбор | Почему |
|---|---|---|
| GUI | `eframe` 0.29 / `egui` | Immediate-mode: нет дерева виджетов, нет аллокаций под каждую карточку, минимум кода. Работает поверх OpenGL 3.3/ES 3.0, есть официальная поддержка Android. |
| Рендер | `glow` (OpenGL) | `wgpu` добавляет ~150 crates и в разы увеличивает время сборки; для 2D-интерфейса это лишние мегабайты и минуты компиляции. `glow` же стартует на любом GPU и в эмуляторе. |
| Асинхронность | `tokio` (2 воркера) | Один рантайм на весь сетевой слой, таймеры и каналы «из коробки». Отдельный поток гарантирует, что HTTP-запрос не задержит кадр. |
| HTTP | `reqwest` + `serde_json`, **без TLS** | Локальный API ZeroTier — обычный HTTP на `127.0.0.1:9993`. Отказ от rustls/openssl убирает системные зависимости (критично для кросс-сборки под Android) и уменьшает бинарник. |
| Ошибки | `thiserror` + поле-подсказка | Каждая ошибка несёт «что делать пользователю» (`ZtError::hint`). |
| Логи | `log` + свой кольцевой буфер | GUI показывает те же записи, что пишет сетевой слой; внешние рантаймы логирования не нужны. |

Почему не `slint` и не `iced`: `slint` компилирует собственный DSL и тянет winit+skia/femtovg
(дольше сборка, больше зависимостей), `iced` по умолчанию использует wgpu (тяжёлая
компиляция) и до сих пор не имеет официальной Android-сборки. `egui` выигрывает по сумме
«время сборки × размер × зрелость Android-поддержки».

Подробнее: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

### Потоки данных

```text
        кадр egui (60 FPS)                поток «zt-service» (tokio)
 ┌──────────────────────────┐        ┌───────────────────────────────────┐
 │ ui/*  ── Command ────────┼───────>│ supervisor: select! {команда|таймер}│
 │                              ▲    │   1. ensure_backend (токен+probe)  │
 │ AppState::apply(Event) ──────┼────┤   2. GET /status, GET /network     │
 │   (редьюсер, чистые данные)  │    │   3. POST/DELETE /network/{id}     │
 └──────────────────────────┘        └───────────────────────────────────┘
             ▲                                        │
             └──────── Event + request_repaint() ─────┘
```

UI **никогда** не ждёт сеть: он только кладёт команду в `unbounded_channel` и раз в кадр
читает готовые события через `try_iter()`. Каждое событие вызывает `Context::request_repaint`,
поэтому интерфейс обновляется мгновенно, а в покое перерисовывается раз в 500 мс (≈0 % CPU).

## Структура проекта

```text
.
├── .github/workflows/ci.yml   # fmt/clippy/test/build на Linux и Windows
├── Cargo.toml                 # зависимости, профили, метаданные APK
├── android/
│   ├── res/values/strings.xml # ресурсы для cargo-apk
│   └── AndroidManifest.xml    # справочный манифест для Gradle-варианта
├── docs/
│   ├── ARCHITECTURE.md        # устройство, тайминги, безопасность
│   └── ANDROID.md             # VpnService/libzt, adb reverse, сборка APK
├── scripts/
│   └── android-apk.sh         # проверка окружения + cargo apk build
└── src/
    ├── main.rs                # точка входа десктопа
    ├── lib.rs                 # модули, run_desktop(), android_main()
    ├── logging.rs             # кольцевой буфер журнала + log-адаптер
    ├── platform/              # пути к токену, шрифты, подсказки (desktop/android)
    ├── zt/                    # бизнес-слой
    │   ├── client.rs          # HTTP-клиент локального API
    │   ├── model.rs           # JSON-модели (camelCase, tolerant)
    │   ├── backend.rs         # Api / Demo / Unavailable
    │   ├── mock.rs            # демо-бэкенд
    │   └── error.rs           # ZtError + hint()
    ├── app/                   # состояние и сервис
    │   ├── actions.rs         # Command / Event
    │   ├── state.rs           # AppState, Settings, редьюсер, валидация
    │   └── service.rs         # поток + tokio + каналы
    └── ui/                    # только отрисовка
        ├── dashboard.rs       # главный экран
        ├── guide.rs           # интерактивный гайд
        ├── guide_content.rs   # текст гайда и FAQ
        ├── settings.rs        # настройки и диагностика
        ├── log_view.rs        # журнал
        ├── md.rs              # мини-рендерер разметки гайда
        ├── theme.rs           # палитра и стиль
        └── widgets.rs         # карточки, плашки, тумблер
```

## Сборка

### Linux

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
    libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
cargo run --release
# готовый бинарник: target/release/zerotier-gui
```

### Windows

Нужен toolchain MSVC (`rustup default stable-msvc` и Build Tools for Visual Studio).
Системных библиотек сверх того не требуется.

```powershell
cargo run --release
# target\release\zerotier-gui.exe
```

### Android (APK)

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-apk          # нужен 0.9.6+
export ANDROID_HOME=$HOME/Android/Sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/26.1.10909125

# --release требует ключ в [package.metadata.android.signing.release];
# для локальной сборки проще debug-профиль:
cargo apk build                  # target/debug/apk/zerotier-gui.apk
cargo apk run --release          # установить на подключённое устройство
```

То же самое с проверкой окружения и установкой всех NDK-таргетов:

```bash
./scripts/android-apk.sh          # release APK
./scripts/android-apk.sh run      # собрать, установить и запустить
```

На Android нет системного демона ZeroTier, поэтому для реального управления сетями
используйте `adb reverse` (демон на компьютере) — подробности и альтернатива через
`libzt` + `VpnService` в [docs/ANDROID.md](docs/ANDROID.md).

### Arch Linux (AUR)

Готовые рецепты лежат в репозитории (`packaging/aur/`), поэтому пакет можно собрать и
проверить локально без публикации (AUR собирает пакет из исходников в вашем репозитории,
поэтому он должен быть публичным):

```bash
cd packaging/aur/zerotier-gui-bin     # готовый бинарник из Releases
makepkg -si                            # или: cd ../zerotier-gui && makepkg -si

yay -S zerotier-gui-bin                # из AUR, когда пакет опубликован
yay -S zerotier-gui                    # вариант «сборка из исходников»
```

Оба варианта объявляют зависимость `zerotier-one` (пакет есть в официальном репозитории
`[extra]`), так что демон ZeroTier ставится автоматически; после установки остаётся включить
сервис — приложение напоминает об этом в сообщении пакета:

```bash
sudo systemctl enable --now zerotier-one
```

Публикация (нужен аккаунт AUR и SSH-ключ в профиле AUR):

```bash
export AUR_SSH_PRIVATE_KEY="$(cat ~/.ssh/id_ed25519)"
./scripts/aur-push.sh
```

В GitHub Actions то же самое делает workflow **AUR**: на каждый коммит в `packaging/**`
пакеты собираются в контейнере `archlinux:latest` (`makepkg -s` — реальная проверка
зависимостей, включая автоматическую установку `zerotier-one`, — и сверка `.SRCINFO`),
а джоб «Публикация в AUR» отправляет пакеты на aur.archlinux.org, если в секретах
репозитория задан `AUR_SSH_PRIVATE_KEY` (без секрета он просто предупреждает и выходит).

## Доступ к локальному API

Приложение ищет токен в таком порядке:

1. поле «Токен» в настройках (не сохраняется на диск);
2. переменная окружения `ZT_API_TOKEN`;
3. файлы платформы:
   - Linux: `/var/lib/zerotier-one/authtoken.secret`, `/var/db/zerotier-one/authtoken.secret`;
   - Windows: `%ProgramData%\ZeroTier\One\authtoken.secret`;
   - macOS: `/Library/Application Support/ZeroTier/One/authtoken.secret`;
   - Android: домашний каталог приложения, пути Termux, `/data/local/tmp`.

Если токен недоступен (обычно нужен root), вставьте его вручную — приложение работает
без повышенных прав. Если демона нет вообще, включите **демо-режим**: интерфейс останется
полностью функциональным, но данные будут имитированными.

## Проверка и отладка

```bash
cargo test          # юнит-тесты: модели, валидация, редьюсер, mock, разметка гайда
cargo clippy --all-targets
cargo fmt --check
```

Те же шаги выполняет GitHub Actions (`.github/workflows/ci.yml`):
* **Linux** — `cargo check`, `cargo fmt --check`, `cargo clippy`, `cargo test`, `cargo build --release`;
* **Windows** — `cargo build --release`;
* **format** — на PR из этой же репозитории CI сам применяет `cargo fmt` и коммитит результат,
  поэтому стиль всегда соответствует `rustfmt.toml` (max_width = 100).
### Статус сборки (реальный прогон CI)

| Проверка | Платформа | Результат |
|---|---|---|
| `cargo check --all-targets` | Linux, rustc 1.100.1 | ✅ без ошибок и предупреждений |
| `cargo clippy --all-targets` | Linux | ✅ 0 предупреждений |
| `cargo test --all-targets` | Linux | ✅ **50 passed; 0 failed** |
| `cargo build --release` | Linux | ✅ бинарник **8.6 МБ** |
| `cargo build --release` | Windows (MSVC) | ✅ (.exe собирается; единственное предупреждение — коллизия `.pdb`, безвредна) |
| `cargo fmt --check` | Linux | ✅ форматирование применяется автоматически |
| `cargo apk build` (debug) | Android, NDK + build-tools | ✅ APK **28 МБ**, 3 ABI, подписан, опубликован в релизе |

CI публикует итоги прогона в PR-комментарий (лог-файлы недоступны из некоторых окружений,
поэтому вывод `cargo` выгружается прямо в обсуждение PR — заодно это удобно для ревью).

Точка входа в API для ручной проверки:

```bash
curl -H "X-ZT1-Auth: $(sudo cat /var/lib/zerotier-one/authtoken.secret)" \
     http://127.0.0.1:9993/status
```

## Ограничения MVP

- Управление работает через локальный HTTP-API; CLI/libzt как альтернативные транспорты
  пока не подключены (точки расширения готовы: `zt::backend::Backend`).
- Android: работа через внешний демон (`adb reverse`); встроенный `libzt` + `VpnService` —
  следующий этап (описан в `docs/ANDROID.md`).
- Нет трея, автозапуска, нескольких профилей и постоянного хранения настроек.
- Токен не шифруется на диске (он вообще не пишется на диск).

## Лицензия

MIT — полный текст в [LICENSE](LICENSE).

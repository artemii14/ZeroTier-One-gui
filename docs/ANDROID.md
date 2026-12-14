# Android: особенности, сборка и дальнейшее развитие

## 1. Почему на Android «просто не работает»

ZeroTier One на десктопе — это демон, который:

* создаёт виртуальный сетевой интерфейс (`zt…` / TUN);
* слушает API на `127.0.0.1:9993` и читает `authtoken.secret`;
* работает под root/администратором.

На Android **нет** ни системного демона, ни root у обычного приложения, ни доступа к `/dev/net/tun`
без `VpnService`. Поэтому «тот же» HTTP-клиент без дополнительных мер получит
`Connection refused` на `127.0.0.1:9993`.

В MVP реализовано два практических сценария (и один задел на будущее).

## 2. Сценарий A — внешний демон через `adb reverse` (работает уже сейчас)

Телефон/эмулятор видит `127.0.0.1:9993`, но этот порт прокинут на компьютер:

```bash
adb reverse tcp:9993 tcp:9993
```

* На компьютере должен быть запущен ZeroTier One (Linux/Windows/macOS).
* Токен компьютера нужно вставить вручную: «Настройки → Токен доступа»
  (`sudo cat /var/lib/zerotier-one/authtoken.secret`).
* Дальше приложение управляет сетями так же, как на десктопе: подключение по Network ID,
  статусы, авторизация через Central — всё работает.

Ограничения: связка живёт, пока подключён USB/ADB; трафик самих устройств не идёт через
телефон. Это отличный способ проверить UI и управлять сетью с телефона.

> `adb reverse` работает и на физическом устройстве, и на эмуляторе. После перезагрузки
> ADB правило нужно выполнить заново.

## 3. Сценарий B — встроенный `libzt` + `VpnService` (следующий этап)

Правильный «мобильный» путь: библиотека ZeroTier (`libzt`) внутри приложения создаёт
виртуальную сеть, а трафик заворачивается в `VpnService` (TUN), который Android разрешает
только приложению с собственным VPN-сервисом.

Как это устроено:

```text
┌────────────────────── Android-приложение ───────────────────────┐
│  Rust UI (egui)                                                 │
│      │                                                          │
│      ├── libzt (Rust-биндинг к zts)  ← in-process ZeroTier      │
│      │        zts_init_from_storage(path)                       │
│      │        zts_start_virtual_network(nwid)                   │
│      │                                                          │
│      └── JNI → Kotlin VpnService                                │
│               ParcelFileDescriptor (TUN fd) ──> zts             │
└─────────────────────────────────────────────────────────────────┘
```

Что понадобится:

1. **Манифест**: `<service android:name=".ZtVpnService" android:permission="android.permission.BIND_VPN_SERVICE">`
   с `intent-filter` на `android.net.VpnService`.
2. **Kotlin-сервис** с `Builder().addAddress(...).addRoute(...)` и `establish()` →
   `ParcelFileDescriptor`. Дескриптор передаётся в Rust (JNI), где `libzt` его использует.
3. **Разрешение**: пользователь подтверждает VPN-подключение системным диалогом
   (`VpnService.prepare()`).
4. **Хранение конфигурации**: приватные ключи узла (`identity.secret`) — в
   `filesDir` приложения (не в бэкапе: `android:allowBackup="false"`).
5. **Жизненный цикл**: при `onRevoke`/сворачивании система может остановить VPN —
   сервис должен корректно завершать `zts`.

Эскиз Rust-обвязки (не входит в текущий MVP):

```rust
// platform/android_vpn.rs (эскиз)
#[cfg(target_os = "android")]
pub fn start_vpn(tun_fd: std::os::fd::RawFd, nwid: &str, storage: &str) -> Result<(), String> {
    // zts_init_from_storage(storage);
    // zts_start_virtual_network(nwid.c_str(), ...);
    // zts_use_tun_fd(tun_fd);            // передаём дескриптор от VpnService
    // Ok(())
}
```

Вызов из Kotlin:

```kotlin
external fun ztStartVpn(fd: Int, nwid: String, storage: String): String
// System.loadLibrary("zerotier_gui")
```

Что нужно поменять в коде: добавить `Backend::Libzt { endpoint: zt_sys::... }` и ветку
в `zt::backend::connect` для `cfg(target_os = "android")`, а настройки дополнить полем
«режим: демон / libzt».

Почему не в MVP: `libzt` (crate `libzt`/`zerotier-sys`) требует NDK-сборки C-части,
а JNI/VpnService-обвязка — Kotlin-модуля. Это отдельный этап, и без него приложение
остаётся полностью работоспособным по сценарию A.

## 4. Сборка APK

### 4.1 Требования

* Rust (stable) и компоненты NDK: `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`
* Android SDK + NDK:
  `export ANDROID_HOME=$HOME/Android/Sdk` и `export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/<версия>`
* `cargo install cargo-apk` (0.9.6 и новее; проверить: `cargo apk --version`)

### 4.2 Быстрая сборка (NativeActivity, без Gradle)

`Cargo.toml` уже содержит секцию `[package.metadata.android]`. Достаточно:

```bash
./scripts/android-apk.sh            # проверяет окружение и собирает release-APK
# или вручную:
cargo apk build --release
# результат: target/release/apk/zerotier-gui.apk
```

Установка и запуск:

```bash
cargo apk run --release
# либо
adb install -r target/release/apk/zerotier-gui.apk
adb shell am start -n dev.zerotier.gui/android.app.NativeActivity
```

Логи:

```bash
adb logcat -s zerotier_gui RustStdoutStderr
```

### 4.3 Вариант с Gradle и GameActivity

Если нужен `GameActivity` (лучше работает с клавиатурой и жизненным циклом) или
тонкая настройка манифеста (например, `networkSecurityConfig`), собирайте `.so`
через `cargo-ndk`, а APK — Gradle:

```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -o app/src/main/jniLibs/ build --release
./gradlew assembleRelease
```

В `Cargo.toml` замените фичу `android-native-activity` на `android-game-activity`
(и в `eframe`, и в `winit`), а в манифесте используйте `com.google.androidgamesdk.GameActivity`.
Справочный манифест лежит в `android/AndroidManifest.xml`.

### 4.4 Параметры манифеста

| Параметр | Значение | Зачем |
|---|---|---|
| `INTERNET` | обязательно | доступ к локальному API/сети |
| `ACCESS_NETWORK_STATE` | рекомендуется | определение смены сети |
| `minSdkVersion` | 24 | OpenGL ES 3.0 + `android-activity` |
| `targetSdkVersion` | 33 | современные требования Play; при необходимости понизить |
| `usesCleartextTraffic` | `true` для `http://127.0.0.1` | снимает вопросы инструментов; нативный сокет и так не подчиняется NetworkSecurityPolicy |

### 4.5 Подпись release

```bash
keytool -genkeypair -v -keystore release.jks -alias ztgui -keyalg RSA -keysize 2048 -validity 10000
```

В `Cargo.toml`:

```toml
[package.metadata.android.signing.release]
path = "release.jks"
keystore_password = "..."
```

## 5. Мобильный UI

* Компоновка переключается по ширине окна (`< 760 dp`): нижняя навигация вместо боковой панели.
* Шрифты: подхватывается `Roboto-Regular.ttf` как fallback, размеры подобраны под тач
  (`interact_size.y = 28`), переключатели — 42×24.
* Клавиатура: `TextEdit` использует системный IME; поле Network ID ограничено 24 символами.
* Приостановка приложения (сворачивание) не ломает состояние: сетевой поток продолжает
  работать, UI просто перестаёт перерисовываться.

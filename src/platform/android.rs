//! Android.
//!
//! Важное отличие от настольных систем: в Android **нет общесистемного демона**
//! ZeroTier One и нет `authtoken.secret` в известном месте. Поэтому клиент
//! поддерживает два способа работы:
//!
//! 1. **Внешний демон по `adb reverse`** (работает уже сейчас). На компьютере
//!    запущен ZeroTier One, а на телефоне выполняется
//!    `adb reverse tcp:9993 tcp:9993`. Тогда `127.0.0.1:9993` внутри приложения
//!    указывает на демон компьютера, а токен вставляется вручную в настройках.
//! 2. **Встроенный `libzt` + `VpnService`** (запланировано; см. `docs/ANDROID.md`).
//!    Требует JNI-обвязки, разрешения `BIND_VPN_SERVICE` и собственного TUN-устройства.
//!
//! Пути ниже покрывают второй сценарий частично: Termux-установки и файл,
//! положенный в домашний каталог приложения.

use std::path::PathBuf;

pub const FONTS: &[(&str, &str)] = &[
    ("sans", "/system/fonts/Roboto-Regular.ttf"),
    ("sans", "/system/fonts/NotoSans-Regular.ttf"),
    ("mono", "/system/fonts/DroidSansMono.ttf"),
    ("mono", "/system/fonts/RobotoMono-Regular.ttf"),
];

pub fn fonts() -> &'static [(&'static str, &'static str)] {
    FONTS
}

pub fn token_files() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();

    if let Some(home) = std::env::var_os("HOME") {
        paths.push(PathBuf::from(home).join("authtoken.secret"));
    }
    // Termux-установка ZeroTier One (требует root, но иногда используется энтузиастами).
    paths.push(PathBuf::from(
        "/data/data/com.termux/files/home/authtoken.secret",
    ));
    paths.push(PathBuf::from(
        "/data/data/com.termux/files/usr/var/lib/zerotier-one/authtoken.secret",
    ));
    paths.push(PathBuf::from("/data/local/tmp/authtoken.secret"));

    paths
}

pub const DAEMON_HINT: &str =
    "На Android нет системной службы ZeroTier. Подключите телефон к демону на компьютере: \
     `adb reverse tcp:9993 tcp:9993`, затем вставьте токен компьютера в «Настройки → Токен». \
     Второй вариант — встроенный libzt через VpnService (см. docs/ANDROID.md).";

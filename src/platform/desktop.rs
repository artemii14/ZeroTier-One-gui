//! Настольные платформы: Windows, Linux, macOS.

use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub const FONTS_LINUX: &[(&str, &str)] = &[
    ("sans", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ("sans", "/usr/share/fonts/TTF/DejaVuSans.ttf"),
    (
        "sans",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    ),
    (
        "sans",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ),
    (
        "mono",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ),
    (
        "mono",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
    ),
];

#[cfg(target_os = "windows")]
pub const FONTS_WINDOWS: &[(&str, &str)] = &[
    ("sans", r"C:\Windows\Fonts\segoeui.ttf"),
    ("sans", r"C:\Windows\Fonts\tahoma.ttf"),
    ("mono", r"C:\Windows\Fonts\consola.ttf"),
];

#[cfg(target_os = "macos")]
pub const FONTS_MACOS: &[(&str, &str)] = &[
    ("sans", "/System/Library/Fonts/SFNS.ttf"),
    ("mono", "/System/Library/Fonts/SFNSMono.ttf"),
];

/// Список шрифтов для текущей ОС (пустой, если список не задан).
pub fn fonts() -> &'static [(&'static str, &'static str)] {
    #[cfg(target_os = "linux")]
    {
        FONTS_LINUX
    }
    #[cfg(target_os = "windows")]
    {
        FONTS_WINDOWS
    }
    #[cfg(target_os = "macos")]
    {
        FONTS_MACOS
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        &[]
    }
}

/// Кандидаты на файл токена в порядке приоритета.
pub fn token_files() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        paths.push(PathBuf::from("/var/lib/zerotier-one/authtoken.secret"));
        paths.push(PathBuf::from("/var/db/zerotier-one/authtoken.secret"));
        paths.push(PathBuf::from(
            "/var/snap/zerotier/current/zerotier-one/authtoken.secret",
        ));
        if let Some(home) = home_dir() {
            paths.push(home.join(".zeroTierOneAuthToken"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(program_data) = std::env::var_os("ProgramData") {
            paths.push(
                PathBuf::from(program_data)
                    .join("ZeroTier")
                    .join("One")
                    .join("authtoken.secret"),
            );
        }
        paths.push(PathBuf::from(
            r"C:\ProgramData\ZeroTier\One\authtoken.secret",
        ));
        if let Some(app_data) = std::env::var_os("APPDATA") {
            paths.push(
                PathBuf::from(app_data)
                    .join("ZeroTier")
                    .join("One")
                    .join("authtoken.secret"),
            );
        }
        if let Some(home) = home_dir() {
            paths.push(home.join(".zeroTierOneAuthToken"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from(
            "/Library/Application Support/ZeroTier/One/authtoken.secret",
        ));
        if let Some(home) = home_dir() {
            paths.push(home.join("Library/Application Support/ZeroTier/One/authtoken.secret"));
        }
    }

    paths
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub const DAEMON_HINT: &str =
    "Служба ZeroTier One должна быть запущена: на Linux — `sudo systemctl start zerotier-one`, \
     на Windows — служба «ZeroTier One» в services.msc, на macOS — приложение ZeroTier из меню. \
     Токен читается из authtoken.secret и обычно требует прав администратора.";

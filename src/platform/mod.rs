//! Платформозависимые детали: где искать токен, какие шрифты подхватить,
//! какие подсказки показать пользователю.
//!
//! Верхний уровень модуля не содержит `cfg`-ветвлений в логике: всё различие
//! спрятано в двух реализациях — [`desktop`] и [`android`].

use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android as imp;

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(not(target_os = "android"))]
use desktop as imp;

/// Найденный токен и человекочитаемое описание источника.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    pub token: String,
    pub source: String,
}

/// Пытается найти токен доступа к локальному API.
///
/// Порядок: переменная окружения `ZT_API_TOKEN`, затем платформенные файлы
/// `authtoken.secret`. Файлы читаются только на чтение; содержимое не логируется.
pub fn discover_token() -> Option<TokenInfo> {
    if let Some(info) = token_from_env() {
        return Some(info);
    }

    for path in imp::token_files() {
        if let Some(info) = read_token_file(&path) {
            log::debug!(target: "token", "токен прочитан из {}", path.display());
            return Some(info);
        }
    }
    None
}

/// Проверка переменной окружения (удобно для CI и запуска из скриптов).
pub fn token_from_env() -> Option<TokenInfo> {
    let value = std::env::var("ZT_API_TOKEN").ok()?;
    let token = value.trim();
    if token.len() >= 8 {
        Some(TokenInfo {
            token: token.to_owned(),
            source: "переменная окружения ZT_API_TOKEN".to_owned(),
        })
    } else {
        None
    }
}

/// Читает и валидирует файл токена. Выделено отдельно, чтобы покрыть тестами.
pub fn read_token_file(path: &Path) -> Option<TokenInfo> {
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            let token = raw.trim();
            // Реальные токены ZeroTier — 24 символа base64url; берём запас в 8.
            if token.len() >= 8 && token.chars().all(|c| !c.is_whitespace()) {
                Some(TokenInfo {
                    token: token.to_owned(),
                    source: path.display().to_string(),
                })
            } else {
                log::debug!(target: "token", "файл {} не похож на токен", path.display());
                None
            }
        }
        Err(err) => {
            log::trace!(target: "token", "{}: {err}", path.display());
            None
        }
    }
}

/// Все пути, которые проверяются на текущей платформе.
pub fn token_candidates() -> Vec<PathBuf> {
    imp::token_files()
}

/// Строка для диагностики: «проверено: a, b, c».
pub fn token_candidate_summary() -> String {
    let paths = token_candidates();
    if paths.is_empty() {
        return "список путей пуст".to_owned();
    }
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Дополнительные шрифты (fallback), если они есть в системе.
///
/// Возвращает пары `(уникальный_ключ, путь)`. Отсутствующие файлы просто
/// игнорируются — встроенные шрифты egui остаются основными.
pub fn system_fonts() -> &'static [(&'static str, &'static str)] {
    imp::fonts()
}

/// Подсказка «как поднять сервис» для текущей платформы.
pub fn daemon_hint() -> &'static str {
    imp::DAEMON_HINT
}

/// Имя платформы для диагностического отчёта.
pub fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

/// `true` для мобильных сборок (влияет на компоновку и тексты).
pub fn is_mobile() -> bool {
    cfg!(target_os = "android")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let unique = format!(
            "zt-gui-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        std::env::temp_dir().join(unique)
    }

    #[test]
    fn reads_trimmed_token() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("authtoken.secret");
        std::fs::write(&path, "  abcdefghijklmnopqrstuvwx\n").expect("write");
        let info = read_token_file(&path).expect("token");
        assert_eq!(info.token, "abcdefghijklmnopqrstuvwx");
        assert!(info.source.contains("authtoken.secret"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_short_or_multiline_token() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("bad.secret");
        std::fs::write(&path, "short").expect("write");
        assert!(read_token_file(&path).is_none());
        std::fs::write(&path, "abcdefgh\nijklmnop").expect("write");
        assert!(read_token_file(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_none() {
        assert!(read_token_file(Path::new("/nonexistent/authtoken.secret")).is_none());
    }

    #[test]
    fn platform_name_is_known() {
        assert!(!platform_name().is_empty());
    }
}

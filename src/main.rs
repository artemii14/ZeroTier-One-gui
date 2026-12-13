//! Точка входа настольных сборок (Windows / Linux / macOS).
//!
//! На Android эта функция не используется: NativeActivity вызывает символ
//! `android_main` из библиотеки (`src/lib.rs`).

// Не открывать консольное окно рядом с GUI на Windows в release-сборке.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    zerotier_gui::run_desktop()
}

#[cfg(target_os = "android")]
fn main() {
    // cargo-apk собирает библиотеку и запускает `android_main`; бинарник существует
    // только для того, чтобы `cargo build` вёл себя предсказуемо на всех платформах.
    eprintln!("Android: используйте `cargo apk run` — точка входа находится в android_main.");
}

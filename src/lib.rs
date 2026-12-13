//! # ZeroTier GUI
//!
//! Лёгкий кроссплатформенный клиент для управления сетями ZeroTier One.
//!
//! Архитектура разделена на три независимых слоя:
//!
//! ```text
//! ui   (egui, только отрисовка)  ->  app (состояние, команды, события)
//!                                       |
//!                                       v
//!                                   zt (HTTP-клиент, модели, mock)
//!                                       ^
//!                                  platform (пути к токену, шрифты, подсказки)
//! ```
//!
//! Слой `ui` никогда не выполняет сетевых вызовов: он складывает [`app::Command`]
//! в очередь и читает [`app::Event`] из канала. Всё сетевое ввода-вывода живёт
//! в отдельном потоке с tokio-рантаймом, поэтому интерфейс не блокируется.
//!
//! Пример запуска на настольной платформе: [`run_desktop`].

// Запрет unsafe на весь крейт. Единственное исключение — FFI-точка входа Android
// (`android_main`): она требует атрибута `#[unsafe(no_mangle)]` и вынесена
// в отдельный модуль с локальным `#[allow(unsafe_code)]`.
#![deny(unsafe_code)]

pub mod app;
pub mod logging;
pub mod platform;
pub mod ui;
pub mod zt;

pub use ui::ZeroTierApp;

/// Запуск настольного приложения (Windows / Linux / macOS).
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ZeroTier — управление сетями")
            .with_app_id("zerotier-gui")
            .with_inner_size([1060.0, 720.0])
            .with_min_inner_size([400.0, 560.0]),
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "ZeroTier",
        options,
        Box::new(|cc| Ok(Box::new(ZeroTierApp::new(cc)))),
    )
}

/// Точка входа Android-сборки (NativeActivity вызывает этот символ из `.so`).
///
/// `AndroidApp` передаётся в winit через `event_loop_builder`: eframe 0.29 не хранит
/// ссылку на Activity глобально, её нужно передать явно при создании event loop.
///
/// Модуль вынесен отдельно, чтобы единственное в крейте использование
/// `#[unsafe(no_mangle)]` (требование FFI, начиная с Rust 1.82 атрибут обязан
/// быть «unsafe») было локализовано одним `#[allow(unsafe_code)]`.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android_entry {
    use winit::platform::android::activity::AndroidApp;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    use crate::ZeroTierApp;

    #[unsafe(no_mangle)]
    pub fn android_main(app: AndroidApp) {
        let options = eframe::NativeOptions {
            event_loop_builder: Some(Box::new(move |builder| {
                builder.with_android_app(app);
            })),
            viewport: eframe::egui::ViewportBuilder::default().with_title("ZeroTier"),
            ..Default::default()
        };

        if let Err(err) = eframe::run_native(
            "ZeroTier",
            options,
            Box::new(|cc| Ok(Box::new(ZeroTierApp::new(cc)))),
        ) {
            log::error!(target: "android", "eframe остановился: {err}");
        }
    }
}

#[cfg(target_os = "android")]
pub use android_entry::android_main;

//! Подключение системных шрифтов как fallback к встроенным.
//!
//! egui несёт собственные шрифты (Ubuntu-Light с кириллицей, Hack, NotoEmoji),
//! поэтому приложение работает «из коробки». Дополнительно мы аккуратно
//! подхватываем системный шрифт, если он есть: это улучшает отрисовку
//! национальных символов и делает интерфейс ближе к нативному.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

/// Устанавливает шрифты в контекст. Отсутствующие файлы игнорируются.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut loaded = 0usize;

    for (key, path) in crate::platform::system_fonts() {
        match std::fs::read(path) {
            Ok(bytes) => {
                let name = format!("sys-{key}-{loaded}");
                fonts
                    .font_data
                    .insert(name.clone(), FontData::from_owned(bytes));
                let family = if key.starts_with("mono") {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                };
                if let Some(list) = fonts.families.get_mut(&family) {
                    list.push(name);
                    loaded += 1;
                }
            }
            Err(err) => log::trace!(target: "fonts", "{path}: {err}"),
        }
    }

    if loaded > 0 {
        log::info!(target: "fonts", "дополнительных шрифтов подключено: {loaded}");
    }
    ctx.set_fonts(fonts);
}

//! Вкладка «Журнал»: то же, что пишется в кольцевой буфер.

use eframe::egui::{self, Color32, RichText, Ui};

use super::theme::{palette, Palette};
use super::widgets::{card_with, empty_state, hint, right_aligned};
use crate::app::state::{AppState, LogFilter};
use crate::logging::{Entry, Level};

/// Отрисовка вкладки «Журнал».
pub fn show(ui: &mut Ui, st: &mut AppState) {
    let p = *palette(ui.visuals().dark_mode);

    ui.horizontal(|ui| {
        ui.label(RichText::new("Журнал").size(17.0).strong().color(p.text));
        ui.label(
            RichText::new(format!("{} из {}", st.filtered_log().len(), st.log.len()))
                .size(12.0)
                .color(p.muted),
        );
        right_aligned(ui, |ui| {
            egui::ComboBox::from_id_salt("log-filter")
                .selected_text(st.log_filter.label())
                .width(160.0)
                .show_ui(ui, |ui| {
                    for filter in [LogFilter::All, LogFilter::Info, LogFilter::Problems] {
                        ui.selectable_value(&mut st.log_filter, filter, filter.label());
                    }
                });
            ui.checkbox(&mut st.log_follow, "Автопрокрутка");
            if ui.small_button("Очистить").clicked() {
                st.log.clear();
            }
        });
    });

    ui.add_space(8.0);

    let entries = st.filtered_log();
    if entries.is_empty() {
        card_with(ui, &p, |ui| {
            empty_state(
                ui,
                "Журнал пуст",
                "Здесь появятся запросы к локальному API и ошибки подключения.",
            );
        });
        return;
    }

    card_with(ui, &p, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("log-scroll")
            .auto_shrink([false, true])
            .max_height(420.0)
            .stick_to_bottom(st.log_follow)
            .show(ui, |ui| {
                for entry in &entries {
                    log_row(ui, entry, &p);
                }
            });
    });

    hint(
        ui,
        "Хранятся последние записи; старые вытесняются автоматически.",
    );
}

fn log_row(ui: &mut Ui, entry: &Entry, p: &Palette) {
    let color = level_color(entry.level, p);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(entry.time.as_str())
                .monospace()
                .size(11.5)
                .color(p.muted),
        );
        ui.label(
            RichText::new(entry.level.tag())
                .monospace()
                .size(11.5)
                .color(color),
        );
        ui.label(
            RichText::new(entry.message.as_str())
                .size(12.5)
                .color(p.text),
        );
    });
}

fn level_color(level: Level, p: &Palette) -> Color32 {
    match level {
        Level::Error => p.danger,
        Level::Warn => p.warning,
        Level::Info => p.accent,
        Level::Debug | Level::Trace => p.muted,
    }
}

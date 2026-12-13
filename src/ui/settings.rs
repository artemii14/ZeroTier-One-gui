//! Вкладка «Настройки»: доступ к API, обновление, тема, диагностика.

use eframe::egui::{self, Color32, RichText, Ui};

use super::theme::{palette, Palette};
use super::widgets::{card_with, hint, kv_row, section_header};
use crate::app::state::{Tab, Tone, POLL_MAX, POLL_MIN};
use crate::app::AppState;

/// Отрисовка вкладки «Настройки».
pub fn show(ui: &mut Ui, st: &mut AppState) {
    let p = *palette(ui.visuals().dark_mode);
    connection_card(ui, st, &p);
    ui.add_space(12.0);
    update_card(ui, st, &p);
    ui.add_space(12.0);
    interface_card(ui, st, &p);
    ui.add_space(12.0);
    diagnostics_card(ui, st, &p);
    ui.add_space(12.0);
    about_card(ui, &p);
}

fn connection_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    card_with(ui, p, |ui| {
        section_header(
            ui,
            "Подключение к API",
            Some("Локальный демон ZeroTier One слушает http://127.0.0.1:9993."),
        );
        ui.add_space(8.0);

        ui.label(RichText::new("Базовый адрес").size(12.0).color(p.muted));
        ui.add(
            egui::TextEdit::singleline(&mut st.draft.base_url)
                .font(egui::TextStyle::Monospace)
                .desired_width(360.0)
                .hint_text("http://127.0.0.1:9993"),
        );

        ui.add_space(8.0);
        ui.label(
            RichText::new("Токен доступа (authtoken.secret)")
                .size(12.0)
                .color(p.muted),
        );
        ui.add(
            egui::TextEdit::singleline(&mut st.draft.token_override)
                .password(true)
                .font(egui::TextStyle::Monospace)
                .desired_width(360.0)
                .hint_text("вставьте токен, чтобы не требовать root"),
        );
        hint(
            ui,
            "Пустое поле — токен ищется в файлах системы (список ниже) или в ZT_API_TOKEN. \
             Токен не сохраняется на диск и не попадает в журнал.",
        );

        ui.add_space(10.0);
        ui.checkbox(
            &mut st.draft.demo_mode,
            "Демо-режим (имитация API, без обращения к демону)",
        );

        ui.add_space(10.0);
        ui.label(
            RichText::new("Проверяемые файлы токена")
                .size(12.0)
                .color(p.muted),
        );
        for path in crate::platform::token_candidates().iter().take(5) {
            let exists = path.exists();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if exists { "найден" } else { "нет" })
                        .size(11.0)
                        .color(if exists { p.success } else { p.muted }),
                );
                ui.label(
                    RichText::new(path.display().to_string())
                        .monospace()
                        .size(11.0)
                        .color(if exists { p.text } else { p.muted }),
                );
            });
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let dirty = st.settings_dirty();
            let apply = egui::Button::new(
                RichText::new("Применить")
                    .size(13.5)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(p.accent)
            .rounding(egui::Rounding::same(8.0));

            if ui.add_enabled(dirty, apply).clicked() {
                st.apply_draft();
            }
            if ui
                .add_enabled(dirty, egui::Button::new("Отменить изменения"))
                .clicked()
            {
                st.reset_draft();
            }
            if ui.button("Проверить соединение").clicked() {
                st.refresh();
            }
        });

        if !st.settings_dirty() {
            hint(ui, "Настройки совпадают с активными.");
        }
    });
}

fn update_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    card_with(ui, p, |ui| {
        section_header(
            ui,
            "Обновление данных",
            Some("Опрос локального API — единственная регулярная нагрузка клиента."),
        );
        ui.add_space(8.0);
        ui.checkbox(&mut st.draft.auto_refresh, "Автообновление");
        ui.add(
            egui::Slider::new(&mut st.draft.poll_secs, POLL_MIN..=POLL_MAX)
                .text("период, с")
                .clamping(egui::SliderClamping::Always),
        );
        hint(
            ui,
            format!(
                "Сейчас: {}",
                if st.settings.auto_refresh {
                    format!("каждые {} с", st.settings.poll_secs)
                } else {
                    "только по кнопке «Обновить»".to_owned()
                }
            ),
        );
        hint(
            ui,
            "Период 1–2 с удобен при отладке, 5–10 с — для повседневной работы.",
        );
    });
}

fn interface_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    card_with(ui, p, |ui| {
        section_header(ui, "Интерфейс", None);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Тема").size(12.5).color(p.muted));
            let dark = st.settings.dark;
            if ui.selectable_label(dark, "Тёмная").clicked() {
                st.set_dark(true);
            }
            if ui.selectable_label(!dark, "Светлая").clicked() {
                st.set_dark(false);
            }
        });
        ui.add_space(4.0);
        hint(
            ui,
            format!(
                "Платформа: {} · журнал хранит {} записей",
                crate::platform::platform_name(),
                crate::logging::CAPACITY
            ),
        );
    });
}

fn diagnostics_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    card_with(ui, p, |ui| {
        section_header(
            ui,
            "Диагностика",
            Some("Отчёт не содержит токен — его можно безопасно переслать."),
        );
        ui.add_space(8.0);

        let backend = st
            .backend
            .as_ref()
            .map(|info| format!("{} — {}", info.kind.label_ru(), info.detail))
            .unwrap_or_else(|| "ещё не определён".to_owned());
        kv_row(ui, "Источник данных", &backend, false);
        kv_row(ui, "Адрес API", &st.settings.base_url, true);
        kv_row(
            ui,
            "Токен вручную",
            if st.settings.has_manual_token() {
                "да (приоритетнее файлов)"
            } else {
                "нет"
            },
            false,
        );
        kv_row(ui, "Записей в журнале", &st.log.len().to_string(), false);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("Скопировать отчёт").clicked() {
                let report = st.diagnostics();
                ui.ctx().copy_text(report);
                st.toast("Диагностический отчёт скопирован", Tone::Info);
            }
            if ui.button("Открыть журнал").clicked() {
                st.tab = Tab::Log;
            }
            if ui.button("Очистить журнал").clicked() {
                st.log.clear();
            }
        });
    });
}

fn about_card(ui: &mut Ui, p: &Palette) {
    card_with(ui, p, |ui| {
        section_header(ui, "О приложении", None);
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!(
                "ZeroTier GUI {} · Rust + egui (glow)",
                env!("CARGO_PKG_VERSION")
            ))
            .size(12.5)
            .color(p.text),
        );
        hint(
            ui,
            "Клиент не содержит телеметрии, работает только с локальным API и не хранит токены.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.link("ZeroTier Central").clicked() {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab("https://my.zerotier.com"));
            }
            if ui.link("Документация ZeroTier").clicked() {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab("https://docs.zerotier.com"));
            }
            if ui.link("Исходный код").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/artemii14/ZeroTier-One-gui",
                ));
            }
        });
    });
}

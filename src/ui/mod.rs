//! Слой отрисовки (egui).
//!
//! Правила слоя:
//! * никаких сетевых вызовов — только `AppState` и отправка [`crate::app::Command`];
//! * никакой бизнес-логики — только чтение состояния и вызов его методов;
//! * всё, что может «подвиснуть», живёт в сервисе (см. [`crate::app::service`]).

mod dashboard;
mod fonts;
mod guide;
pub mod guide_content;
mod log_view;
mod md;
mod settings;
mod theme;
mod widgets;

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, Layout, RichText};
use theme::Palette;

use crate::app::service::{ServiceHandle, WakeFn};
use crate::app::state::{AppState, Tab, Tone};
use crate::zt::backend::BackendKind;
use widgets::{brand_mark, copy_button, hint, notice, status_pill};

/// Корневой объект приложения (реализация [`eframe::App`]).
pub struct ZeroTierApp {
    state: AppState,
    service: Option<ServiceHandle>,
    /// Для какой темы уже применён стиль (чтобы не пересобирать его каждый кадр).
    styled_for: Option<bool>,
}

impl ZeroTierApp {
    /// Создание приложения. Все ошибки инициализации показываются в UI, паники нет.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::logging::init(!cfg!(target_os = "android"));
        fonts::install(&cc.egui_ctx);

        let log = crate::logging::buffer();
        let mut state = AppState::new(log, guide_content::STEPS.len());

        let wake: WakeFn = {
            let ctx = cc.egui_ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };

        let service = match ServiceHandle::spawn(state.settings.clone(), wake) {
            Ok(service) => Some(service),
            Err(err) => {
                state.fatal = Some(err);
                None
            }
        };

        state.refresh();

        log::info!(
            target: "ui",
            "ZeroTier GUI {} запущен (платформа: {})",
            env!("CARGO_PKG_VERSION"),
            crate::platform::platform_name()
        );

        Self {
            state,
            service,
            styled_for: None,
        }
    }

    fn pump_events(&mut self) {
        let events: Vec<crate::app::Event> = match &self.service {
            Some(service) => service.drain().collect(),
            None => Vec::new(),
        };
        for event in events {
            self.state.apply(event);
        }
    }

    fn flush_commands(&mut self) {
        let commands = self.state.take_commands();
        if commands.is_empty() {
            return;
        }
        match &self.service {
            Some(service) => {
                for command in commands {
                    service.send(command);
                }
            }
            None => log::warn!(target: "ui", "сервис не запущен, команды отброшены"),
        }
    }

    fn header(&mut self, ctx: &egui::Context) {
        let p = *theme::palette(self.state.settings.dark);
        let compact = is_compact(ctx);
        let (label, color) = status_summary(&self.state, &p);

        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::none()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    brand_mark(ui, &p);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ZeroTier").size(16.5).strong().color(p.text));
                        if !compact {
                            ui.label(
                                RichText::new("панель управления сетями")
                                    .size(11.0)
                                    .color(p.muted),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        status_pill(ui, label, color);
                        if ui.small_button("Обновить").clicked() {
                            self.state.refresh();
                        }
                        let dark = self.state.settings.dark;
                        let theme_button = if dark { "Светлая тема" } else { "Тёмная тема" };
                        if ui.small_button(theme_button).clicked() {
                            self.state.set_dark(!dark);
                        }
                        if let Some(address) = self
                            .state
                            .status
                            .data
                            .as_ref()
                            .map(|status| status.address.clone())
                        {
                            if !address.is_empty() {
                                if copy_button(ui, &address) {
                                    self.state.toast("Node ID скопирован", Tone::Info);
                                }
                                let text = if compact {
                                    format!("ID {address}")
                                } else {
                                    format!("Node ID {address}")
                                };
                                ui.label(
                                    RichText::new(text).monospace().size(12.0).color(p.muted),
                                );
                            }
                        }
                    });
                });
            });
    }

    fn navigation(&mut self, ctx: &egui::Context) {
        let p = *theme::palette(self.state.settings.dark);
        let compact = is_compact(ctx);

        if compact {
            egui::TopBottomPanel::bottom("bottom-nav")
                .frame(
                    egui::Frame::none()
                        .fill(p.panel)
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
                )
                .show(ctx, |ui| {
                    let total = ui.available_width();
                    let width = ((total - 3.0 * 6.0) / 4.0).max(60.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for tab in Tab::ALL {
                            let selected = self.state.tab == tab;
                            if ui
                                .add_sized(
                                    [width, 30.0],
                                    egui::SelectableLabel::new(
                                        selected,
                                        RichText::new(tab.title()).size(12.5),
                                    ),
                                )
                                .clicked()
                            {
                                self.state.tab = tab;
                            }
                        }
                    });
                });
        } else {
            egui::SidePanel::left("side-nav")
                .resizable(false)
                .exact_width(190.0)
                .frame(
                    egui::Frame::none()
                        .fill(p.panel)
                        .inner_margin(egui::Margin::symmetric(12.0, 14.0)),
                )
                .show(ctx, |ui| {
                    for tab in Tab::ALL {
                        let selected = self.state.tab == tab;
                        let width = ui.available_width();
                        if ui
                            .add_sized(
                                [width, 34.0],
                                egui::SelectableLabel::new(
                                    selected,
                                    RichText::new(tab.title()).size(14.0),
                                ),
                            )
                            .clicked()
                        {
                            self.state.tab = tab;
                        }
                        ui.add_space(4.0);
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    backend_summary(ui, &self.state, &p);

                    ui.with_layout(Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "v{} · {}",
                                env!("CARGO_PKG_VERSION"),
                                crate::platform::platform_name()
                            ))
                            .size(10.5)
                            .color(p.muted),
                        );
                    });
                });
        }
    }

    fn content(&mut self, ctx: &egui::Context) {
        let p = *theme::palette(self.state.settings.dark);
        let margin_x = if is_compact(ctx) { 14.0 } else { 24.0 };

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(margin_x, 16.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("content")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(message) = self.state.fatal.clone() {
                            notice(ui, p.danger, "Сервис не запустился", &message);
                            ui.add_space(12.0);
                        }

                        match self.state.tab {
                            Tab::Networks => dashboard::show(ui, &mut self.state),
                            Tab::Guide => guide::show(ui, &mut self.state),
                            Tab::Log => log_view::show(ui, &mut self.state),
                            Tab::Settings => settings::show(ui, &mut self.state),
                        }
                        ui.add_space(24.0);
                    });
            });
    }

    fn toast_area(&self, ctx: &egui::Context) {
        let Some(toast) = &self.state.toast else {
            return;
        };
        let p = *theme::palette(self.state.settings.dark);
        let color = match toast.tone {
            Tone::Info => p.accent,
            Tone::Success => p.success,
            Tone::Warn => p.warning,
            Tone::Error => p.danger,
        };

        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -28.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.card)
                    .stroke(egui::Stroke::new(1.0_f32, color))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .shadow(egui::epaint::Shadow {
                        offset: egui::vec2(0.0, 6.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 80),
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(toast.text.as_str()).size(13.0).color(p.text));
                    });
            });
    }
}

impl eframe::App for ZeroTierApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.styled_for != Some(self.state.settings.dark) {
            theme::apply(ctx, self.state.settings.dark);
            self.styled_for = Some(self.state.settings.dark);
        }

        self.pump_events();
        self.state.tick();

        self.header(ctx);
        self.navigation(ctx);
        self.content(ctx);
        guide::render_modal(ctx, &mut self.state);
        self.toast_area(ctx);

        self.flush_commands();

        // Пока идёт запрос — перерисовываемся часто (плавные спиннеры), в покое —
        // два раза в секунду, этого достаточно для счётчика «обновлено N с назад».
        let delay = if self.state.is_busy() { 120 } else { 500 };
        ctx.request_repaint_after(Duration::from_millis(delay));
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let p = theme::palette(visuals.dark_mode);
        let [r, g, b, _] = p.bg.to_array();
        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            1.0,
        ]
    }
}

fn is_compact(ctx: &egui::Context) -> bool {
    ctx.screen_rect().width() < 760.0
}

/// Текст и цвет плашки статуса.
fn status_summary(st: &AppState, p: &Palette) -> (&'static str, Color32) {
    match st.backend_kind() {
        Some(BackendKind::Api) => match st.status.data.as_ref() {
            Some(status) if status.online => ("Online", p.success),
            Some(_) => ("Offline", p.warning),
            None => ("Проверка…", p.muted),
        },
        Some(BackendKind::Demo) => ("Демо", p.accent),
        Some(BackendKind::Unavailable) => ("Нет связи", p.danger),
        None => ("Запуск…", p.muted),
    }
}

fn backend_summary(ui: &mut egui::Ui, st: &AppState, p: &Palette) {
    let kind = st.backend_kind();
    let (label, color) = match kind {
        Some(BackendKind::Api) => ("Локальный демон", p.success),
        Some(BackendKind::Demo) => ("Демо-режим", p.accent),
        Some(BackendKind::Unavailable) => ("Нет связи", p.danger),
        None => ("Запуск…", p.muted),
    };

    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, color);
        ui.label(RichText::new(label).size(12.0).color(color));
    });

    if let Some(info) = &st.backend {
        if kind != Some(BackendKind::Unavailable) {
            ui.label(
                RichText::new(info.detail.as_str())
                    .size(10.5)
                    .color(p.muted),
            );
        }
    } else {
        hint(ui, "определяю источник данных…");
    }
}

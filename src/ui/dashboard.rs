//! Главный экран: состояние сервиса, быстрое подключение и список сетей.

use eframe::egui::{self, Color32, RichText, Ui};

use super::guide_content::{CENTRAL_URL, STEP_AUTHORIZE};
use super::theme::{palette, Palette};
use super::widgets::{
    badge, card_with, chip, copy_button, empty_state, error_note, hint, kv_row, notice,
    right_aligned, status_pill, time_ago, toggle_switch,
};
use crate::app::state::{Tab, Tone};
use crate::app::AppState;
use crate::zt::backend::BackendKind;
use crate::zt::model::{Network, NetworkStatus};

/// Отрисовка вкладки «Сети».
pub fn show(ui: &mut Ui, st: &mut AppState) {
    let p = *palette(ui.visuals().dark_mode);
    ui.add_space(2.0);
    service_card(ui, st, &p);
    ui.add_space(12.0);
    join_card(ui, st, &p);
    ui.add_space(12.0);
    networks_section(ui, st, &p);
}

fn service_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    let (label, color) = super::status_summary(st, p);

    card_with(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Локальный сервис")
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
            status_pill(ui, label, color);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(status) = &st.status.data {
                    hint(ui, format!("ZeroTier One {}", status.version_or_dash()));
                }
            });
            right_aligned(ui, |ui| {
                if ui.small_button("Гайд").clicked() {
                    st.open_guide(None);
                }
                if ui.small_button("Обновить").clicked() {
                    st.refresh();
                }
            });
        });

        ui.add_space(6.0);

        let kind = st.backend_kind();
        match kind {
            Some(BackendKind::Unavailable) => {
                let detail = st
                    .backend
                    .as_ref()
                    .map(|info| info.detail.clone())
                    .unwrap_or_else(|| "сервис не найден".to_owned());
                notice(ui, p.danger, "Сервис недоступен", &detail);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(crate::platform::daemon_hint())
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Повторить").clicked() {
                        st.refresh();
                    }
                    if ui.button("Включить демо-режим").clicked() {
                        st.enable_demo();
                    }
                    if ui.button("Настройки").clicked() {
                        st.tab = Tab::Settings;
                    }
                });
            }
            Some(BackendKind::Demo) => {
                notice(
                    ui,
                    p.accent,
                    "Демо-режим",
                    "Данные сгенерированы внутри приложения, реальные сети не затрагиваются. \
                     Отключите демо-режим в настройках, чтобы управлять ZeroTier.",
                );
                ui.add_space(6.0);
                details_lines(ui, st, p);
            }
            Some(BackendKind::Api) => details_lines(ui, st, p),
            None => hint(ui, "Определяю источник данных…"),
        }

        if st.status.has_data() {
            if let Some(error) = &st.status.error {
                ui.add_space(6.0);
                error_note(ui, error);
            }
        }
    });
}

fn details_lines(ui: &mut Ui, st: &AppState, p: &Palette) {
    let Some(info) = &st.backend else {
        return;
    };
    if let Some(source) = &info.token_source {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Токен:").size(12.0).color(p.muted));
            ui.label(
                RichText::new(source.as_str())
                    .monospace()
                    .size(12.0)
                    .color(p.text),
            );
        });
    }
    if let Some(address) = st.status.data.as_ref().map(|status| status.address.clone()) {
        if !address.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Node ID:").size(12.0).color(p.muted));
                ui.label(
                    RichText::new(address.as_str())
                        .monospace()
                        .size(12.5)
                        .color(p.text),
                );
                let _ = copy_button(ui, &address);
            });
        }
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("Обновлено:").size(12.0).color(p.muted));
        ui.label(
            RichText::new(time_ago(st.last_cycle))
                .size(12.0)
                .color(p.text),
        );
        if st.networks.loading {
            ui.spinner();
        }
    });
}

fn join_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    card_with(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Подключиться к сети")
                        .size(16.0)
                        .strong()
                        .color(p.text),
                );
                hint(
                    ui,
                    "Вставьте Network ID из ZeroTier Central: 16 символов 0-9, a-f.",
                );
            });
            right_aligned(ui, |ui| {
                if ui
                    .link(RichText::new("ZeroTier Central").size(12.0))
                    .clicked()
                {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(CENTRAL_URL));
                }
            });
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            let available = ui.available_width();
            let input_width = if available > 430.0 {
                280.0
            } else {
                (available - 120.0).max(120.0)
            };

            let input = ui.add(
                egui::TextEdit::singleline(&mut st.join_input)
                    .hint_text("8056c2e21c000001")
                    .font(egui::TextStyle::Monospace)
                    .desired_width(input_width)
                    .char_limit(24),
            );
            let submitted = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let can_join = !st.join_input.trim().is_empty();

            let button = egui::Button::new(
                RichText::new("Подключить")
                    .size(13.5)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(p.accent)
            .rounding(egui::Rounding::same(8.0));

            if ui.add_enabled(can_join, button).clicked() || (submitted && can_join) {
                st.join_current();
            }
        });

        if let Some(error) = &st.join_error {
            ui.add_space(4.0);
            ui.label(RichText::new(error).size(12.5).color(p.danger));
        }
    });
}

#[derive(Default)]
struct CardActions {
    toggle: Option<bool>,
    open_guide: bool,
    copied: bool,
}

fn networks_section(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    let mut networks: Vec<Network> = st.networks.data.clone().unwrap_or_default();
    networks.sort_by_key(|network| network.display_name().to_lowercase());

    ui.horizontal(|ui| {
        ui.label(RichText::new("Сети").size(17.0).strong().color(p.text));
        ui.label(
            RichText::new(format!("{}", networks.len()))
                .size(12.0)
                .color(p.muted),
        );
        right_aligned(ui, |ui| {
            hint(ui, format!("обновлено {}", time_ago(st.last_cycle)));
            if st.networks.loading {
                ui.spinner();
            }
            if ui.small_button("Обновить").clicked() {
                st.refresh();
            }
        });
    });
    ui.add_space(8.0);

    if networks.is_empty() {
        let mut open_guide = false;
        card_with(ui, p, |ui| {
            empty_state(
                ui,
                "Пока нет подключённых сетей",
                "Вставьте Network ID в поле выше — устройство подключится за пару секунд.",
            );
            ui.horizontal(|ui| {
                if ui.button("Как создать свою сеть").clicked() {
                    open_guide = true;
                }
            });
        });
        if open_guide {
            st.open_guide(Some(1));
        }
        return;
    }

    if let Some(error) = &st.networks.error {
        let text = error.to_string();
        notice(ui, p.warning, "Список сетей мог устареть", &text);
        ui.add_space(8.0);
    }

    let mut toggles: Vec<(String, bool)> = Vec::new();
    let mut open_guide = false;
    let mut copied = false;

    for network in &networks {
        let pending = st.pending.contains(network.nwid());
        let actions = network_card(ui, p, network, pending);
        if let Some(enable) = actions.toggle {
            toggles.push((network.nwid().to_owned(), enable));
        }
        open_guide |= actions.open_guide;
        copied |= actions.copied;
        ui.add_space(10.0);
    }

    for (nwid, enable) in toggles {
        st.toggle_network(&nwid, enable);
    }
    if open_guide {
        st.open_guide(Some(STEP_AUTHORIZE));
    }
    if copied {
        st.toast("Network ID скопирован в буфер обмена", Tone::Info);
    }
}

fn network_card(ui: &mut Ui, p: &Palette, network: &Network, pending: bool) -> CardActions {
    let status = network.status_kind();
    let accent = status_color(status, p);
    let mut actions = CardActions::default();

    card_with(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(network.display_name())
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
            let kind_color = if network.kind_label() == "PUBLIC" {
                p.accent
            } else {
                p.muted
            };
            badge(ui, network.kind_label(), kind_color);
            status_pill(ui, status.label_ru(), accent);
            right_aligned(ui, |ui| {
                if pending {
                    ui.spinner();
                    hint(ui, "выполняется…");
                } else if toggle_switch(ui, true)
                    .on_hover_text("Отключиться от сети")
                    .clicked()
                {
                    actions.toggle = Some(false);
                }
            });
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(network.nwid())
                    .monospace()
                    .size(12.5)
                    .color(p.muted),
            );
            if copy_button(ui, network.nwid()) {
                actions.copied = true;
            }
        });

        ui.add_space(6.0);
        if network.assigned_addresses.is_empty() {
            ui.horizontal(|ui| {
                hint(ui, "IP-адрес ещё не выдан");
                if ui.small_button("Как авторизовать").clicked() {
                    actions.open_guide = true;
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for address in &network.assigned_addresses {
                    chip(ui, address);
                }
            });
        }

        match status {
            NetworkStatus::AccessDenied | NetworkStatus::AuthRequired => {
                ui.add_space(8.0);
                notice(
                    ui,
                    p.warning,
                    "Устройство не авторизовано",
                    "Откройте ZeroTier Central → Members, найдите устройство по Node ID и \
                     включите Auth. Без этого IP-адрес не выдаётся.",
                );
                ui.horizontal(|ui| {
                    if ui
                        .link(RichText::new("Открыть Central").size(12.0))
                        .clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(CENTRAL_URL));
                    }
                    if ui.small_button("Инструкция").clicked() {
                        actions.open_guide = true;
                    }
                });
            }
            NetworkStatus::Requesting => {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    hint(ui, "Ждём конфигурацию от контроллера…");
                });
            }
            NetworkStatus::NotFound => {
                ui.add_space(8.0);
                notice(
                    ui,
                    p.danger,
                    "Сеть не найдена",
                    "Проверьте Network ID или создайте сеть в ZeroTier Central.",
                );
            }
            NetworkStatus::PortError | NetworkStatus::ClientTooOld => {
                ui.add_space(8.0);
                notice(
                    ui,
                    p.danger,
                    "Проблема на устройстве",
                    "Проверьте журнал приложения и версию ZeroTier One.",
                );
            }
            _ => {}
        }

        ui.add_space(2.0);
        egui::CollapsingHeader::new(RichText::new("Детали").size(12.5).color(p.muted))
            .id_salt(network.nwid())
            .show(ui, |ui| details_grid(ui, network));
    });

    actions
}

fn details_grid(ui: &mut Ui, network: &Network) {
    let mac = if network.mac.is_empty() {
        "—"
    } else {
        network.mac.as_str()
    };
    kv_row(ui, "MAC", mac, true);
    kv_row(ui, "MTU", &network.mtu.to_string(), true);

    let device = if network.port_device_name.is_empty() {
        "—"
    } else {
        network.port_device_name.as_str()
    };
    kv_row(ui, "Интерфейс", device, true);
    kv_row(
        ui,
        "Ревизия конфигурации",
        &network.netconf_revision.to_string(),
        false,
    );

    let flags: Vec<&str> = network
        .allow_flags()
        .iter()
        .filter(|(_, enabled)| *enabled)
        .map(|(name, _)| *name)
        .collect();
    let flags_text = if flags.is_empty() {
        "ничего".to_owned()
    } else {
        flags.join(", ")
    };
    kv_row(ui, "Разрешено", &flags_text, false);

    if !network.routes.is_empty() {
        let routes = network
            .routes
            .iter()
            .map(|route| route.target.clone())
            .collect::<Vec<_>>()
            .join(", ");
        kv_row(ui, "Маршруты", &routes, true);
    }

    if let Some(dns) = &network.dns {
        if !dns.servers.is_empty() {
            kv_row(ui, "DNS", &dns.servers.join(", "), true);
        }
    }
}

fn status_color(status: NetworkStatus, p: &Palette) -> Color32 {
    match status {
        NetworkStatus::Ok => p.success,
        NetworkStatus::Requesting | NetworkStatus::Offline => p.warning,
        NetworkStatus::AccessDenied | NetworkStatus::AuthRequired => p.warning,
        NetworkStatus::NotFound | NetworkStatus::PortError | NetworkStatus::ClientTooOld => {
            p.danger
        }
        NetworkStatus::Unknown => p.muted,
    }
}

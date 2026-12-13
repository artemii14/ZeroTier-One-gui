//! Небольшие переиспользуемые виджеты: карточки, плашки статусов, переключатель,
//! кнопки копирования. Никакой бизнес-логики здесь нет.

use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Margin, Response, RichText, Rounding, Sense,
    Stroke, Ui,
};

use super::theme::{mix, palette, tint, Palette};

/// Карточка: фон, рамка, скругление, внутренние отступы.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_with(ui, palette(ui.visuals().dark_mode), add)
}

/// Карточка с явно заданной палитрой (когда `ui.visuals()` недоступен заранее).
pub fn card_with<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, add)
        .inner
}

/// Плашка статуса с цветной точкой.
pub fn status_pill(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    let text = text.into();
    egui::Frame::none()
        .fill(tint(color, 0.16))
        .stroke(Stroke::new(1.0_f32, tint(color, 0.35)))
        .rounding(Rounding::same(999.0))
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, color);
                ui.label(RichText::new(text).size(12.0).color(color));
            });
        });
}

/// Маленький «бейдж» в рамке (PUBLIC / PRIVATE и т.п.).
pub fn badge(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    egui::Frame::none()
        .stroke(Stroke::new(1.0_f32, tint(color, 0.45)))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text.into()).size(10.5).color(color));
        });
}

/// Чип с моноширинным текстом (IP-адрес, MAC).
pub fn chip(ui: &mut Ui, text: &str) {
    let p = palette(ui.visuals().dark_mode);
    egui::Frame::none()
        .fill(p.input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).monospace().size(12.0).color(p.text));
        });
}

/// Кнопка «Копировать». Возвращает `true`, если нажали.
pub fn copy_button(ui: &mut Ui, payload: &str) -> bool {
    let clicked = ui
        .add(egui::Button::new(RichText::new("Копировать").size(11.5)).small())
        .on_hover_text("Скопировать в буфер обмена")
        .clicked();
    if clicked {
        ui.ctx().copy_text(payload.to_owned());
    }
    clicked
}

/// Переключатель в стиле «тумблер»: 42×24, анимированный.
pub fn toggle_switch(ui: &mut Ui, on: bool) -> Response {
    let desired = egui::vec2(42.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let p = palette(ui.visuals().dark_mode);

    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(response.id, on);
        let radius = rect.height() / 2.0;
        let track = mix(p.border, p.accent, t);
        ui.painter().rect_filled(rect, Rounding::same(radius), track);

        let knob_radius = radius - 3.0;
        let left = rect.left() + radius;
        let right = rect.right() - radius;
        let center_x = egui::lerp(left..=right, t);
        ui.painter().circle_filled(
            egui::pos2(center_x, rect.center().y),
            knob_radius,
            Color32::WHITE,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Логотип-квадрат с буквами ZT.
pub fn brand_mark(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(9.0), p.accent);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "ZT",
        FontId::proportional(13.0),
        Color32::WHITE,
    );
}

/// Заголовок секции с подписью.
pub fn section_header(ui: &mut Ui, title: &str, subtitle: Option<&str>) {
    let p = palette(ui.visuals().dark_mode);
    ui.label(RichText::new(title).size(17.0).strong().color(p.text));
    if let Some(subtitle) = subtitle {
        ui.label(RichText::new(subtitle).size(12.5).color(p.muted));
    }
}

/// Приглушённая подпись.
pub fn hint(ui: &mut Ui, text: impl Into<String>) {
    let p = palette(ui.visuals().dark_mode);
    ui.label(RichText::new(text.into()).size(12.0).color(p.muted));
}

/// Ошибка с подсказкой «что делать».
pub fn error_note(ui: &mut Ui, error: &crate::zt::ZtError) {
    let p = palette(ui.visuals().dark_mode);
    ui.label(RichText::new(error.to_string()).size(13.0).color(p.danger));
    ui.label(RichText::new(error.hint()).size(12.0).color(p.muted));
}

/// Цветной блок-предупреждение.
pub fn notice(ui: &mut Ui, color: Color32, title: &str, body: &str) {
    let p = palette(ui.visuals().dark_mode);
    egui::Frame::none()
        .fill(tint(color, 0.10))
        .stroke(Stroke::new(1.0_f32, tint(color, 0.35)))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(13.0).strong().color(color));
                ui.label(RichText::new(body).size(12.5).color(p.muted));
            });
        });
}

/// Строка «ключ — значение» с фиксированной шириной колонки ключа.
pub fn kv_row(ui: &mut Ui, key: &str, value: &str, mono: bool) {
    let p = palette(ui.visuals().dark_mode);
    ui.horizontal(|ui| {
        ui.add_sized(
            [132.0, 18.0],
            egui::Label::new(RichText::new(key).size(12.5).color(p.muted)),
        );
        let text = if mono {
            RichText::new(value).monospace().size(12.5)
        } else {
            RichText::new(value).size(12.5).color(p.text)
        };
        ui.label(text);
    });
}

/// Строка «пусто» с иконкой-точкой.
pub fn empty_state(ui: &mut Ui, title: &str, body: &str) {
    let p = palette(ui.visuals().dark_mode);
    ui.vertical_centered(|ui| {
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(15.0).strong().color(p.text));
        ui.label(RichText::new(body).size(12.5).color(p.muted));
        ui.add_space(6.0);
    });
}

/// «5 секунд назад», «2 мин назад».
pub fn time_ago(at: Option<Instant>) -> String {
    let Some(at) = at else {
        return "ещё не обновлялось".to_owned();
    };
    let secs = at.elapsed().as_secs();
    match secs {
        0..=2 => "только что".to_owned(),
        3..=59 => format!("{secs} с назад"),
        60..=3599 => format!("{} мин назад", secs / 60),
        _ => format!("{} ч назад", secs / 3600),
    }
}

/// Горизонтальный ряд кнопок с выравниванием по правому краю.
pub fn right_aligned<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), add).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_ago_handles_none() {
        assert_eq!(time_ago(None), "ещё не обновлялось");
    }

    #[test]
    fn time_ago_handles_now() {
        assert_eq!(time_ago(Some(Instant::now())), "только что");
    }
}

//! Вкладка и модальное окно «Гайд».

use eframe::egui::{self, Align2, Margin, RichText, Rounding, Stroke, Ui};

use super::guide_content::{self, FAQ, STEPS};
use super::md;
use super::theme::{palette, tint, Palette};
use super::widgets::{card_with, hint, right_aligned};
use crate::app::AppState;

/// Содержимое вкладки «Гайд».
pub fn show(ui: &mut Ui, st: &mut AppState) {
    let p = *palette(ui.visuals().dark_mode);
    progress_card(ui, st, &p);
    ui.add_space(12.0);

    for (index, step) in STEPS.iter().enumerate() {
        step_card(ui, st, &p, index, step);
        ui.add_space(10.0);
    }

    faq_card(ui, &p);
}

/// Модальное окно с тем же содержимым (открывается с карточек сетей).
pub fn render_modal(ctx: &egui::Context, st: &mut AppState) {
    if !st.guide.open_modal {
        return;
    }

    let mut open = true;
    egui::Window::new("Гайд: своя сеть за 5 минут")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(680.0)
        .default_height(620.0)
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("guide-modal")
                .auto_shrink([false, false])
                .show(ui, |ui| show(ui, st));
        });

    if !open {
        st.guide.open_modal = false;
        st.guide.highlight = None;
    }
}

fn progress_card(ui: &mut Ui, st: &mut AppState, p: &Palette) {
    let total = st.guide.done.len();
    let completed = st.guide.completed();
    let progress = st.guide.progress();
    let mut reset = false;
    let width = ui.available_width();

    card_with(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Своя сеть за 5 минут")
                        .size(18.0)
                        .strong()
                        .color(p.text),
                );
                hint(
                    ui,
                    "Пошаговая инструкция: от регистрации в ZeroTier Central до первого ping.",
                );
            });
            right_aligned(ui, |ui| {
                if ui
                    .link(RichText::new("Открыть Central").size(12.5))
                    .clicked()
                {
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(guide_content::CENTRAL_URL));
                }
            });
        });

        ui.add_space(10.0);
        ui.add(
            egui::ProgressBar::new(progress)
                .desired_width((width - 32.0).max(120.0))
                .text(format!("{completed} из {total} шагов")),
        );

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    completed > 0,
                    egui::Button::new("Сбросить прогресс").small(),
                )
                .clicked()
            {
                reset = true;
            }
            hint(ui, "Отметки хранятся только в памяти приложения.");
        });
    });

    if reset {
        st.guide.reset();
    }
}

fn step_card(
    ui: &mut Ui,
    st: &mut AppState,
    p: &Palette,
    index: usize,
    step: &guide_content::Step,
) {
    let mut done = st.guide.done.get(index).copied().unwrap_or(false);
    let highlighted = st.guide.highlight == Some(index);
    let border = if highlighted { p.accent } else { p.border };

    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                step_badge(ui, index + 1, done, p);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(step.title).size(15.5).strong().color(p.text));
                    hint(ui, step.summary);
                });
                right_aligned(ui, |ui| {
                    ui.checkbox(&mut done, RichText::new("Готово").size(12.5));
                });
            });

            ui.add_space(8.0);
            md::render(ui, step.body);
        });

    if let Some(flag) = st.guide.done.get_mut(index) {
        *flag = done;
    }
}

fn step_badge(ui: &mut Ui, number: usize, done: bool, p: &Palette) {
    let color = if done { p.success } else { p.accent };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
    let center = rect.center();

    ui.painter().circle_filled(center, 13.0, tint(color, 0.18));
    ui.painter()
        .circle_stroke(center, 13.0, Stroke::new(1.0_f32, tint(color, 0.6)));

    if done {
        // Галочка нарисована вручную: не зависит от наличия символа в шрифте.
        let stroke = Stroke::new(2.0_f32, color);
        ui.painter().line_segment(
            [
                egui::pos2(center.x - 5.0, center.y),
                egui::pos2(center.x - 1.5, center.y + 3.5),
            ],
            stroke,
        );
        ui.painter().line_segment(
            [
                egui::pos2(center.x - 1.5, center.y + 3.5),
                egui::pos2(center.x + 5.5, center.y - 4.0),
            ],
            stroke,
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            number,
            egui::FontId::proportional(13.0),
            color,
        );
    }
}

fn faq_card(ui: &mut Ui, p: &Palette) {
    card_with(ui, p, |ui| {
        ui.label(
            RichText::new("Если что-то не работает")
                .size(16.0)
                .strong()
                .color(p.text),
        );
        hint(ui, "Частые ситуации и что проверить.");
        ui.add_space(6.0);

        for (question, answer) in FAQ {
            egui::CollapsingHeader::new(RichText::new(*question).size(13.5).color(p.text))
                .id_salt(question)
                .show(ui, |ui| {
                    md::render(ui, answer);
                });
        }
    });
}

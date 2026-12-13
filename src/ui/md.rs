//! Минимальный рендерер разметки для гайда.
//!
//! Поддерживается ровно то, что нужно тексту инструкции: заголовки `#/##/###`,
//! списки `- `, цитаты `> `, блоки кода в ``` ```, инлайн-код в обратных
//! кавычках, **жирный** и ссылки `[текст](https://…)`.
//!
//! Свой парсер (≈150 строк) выбран осознанно: полноценный Markdown-движок
//! (pulldown-cmark и т.п.) добавил бы зависимость и вес ради возможностей,
//! которые в гайде не нужны.

use eframe::egui::{self, Align, Layout, Margin, RichText, Rounding, Stroke, Ui};

use super::theme::palette;

/// Фрагмент строки.
#[derive(Debug, PartialEq, Eq)]
pub enum Segment<'a> {
    Text(&'a str),
    Strong(&'a str),
    Code(&'a str),
    Link(&'a str, &'a str),
}

/// Рендерит многострочный текст.
pub fn render(ui: &mut Ui, text: &str) {
    let mut code_lines: Vec<String> = Vec::new();
    let mut in_code = false;

    for line in text.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim_start().starts_with("```") {
            if in_code {
                render_code(ui, &code_lines);
                code_lines.clear();
                in_code = false;
            } else {
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_lines.push(trimmed.to_owned());
            continue;
        }
        render_line(ui, trimmed);
    }

    if in_code && !code_lines.is_empty() {
        render_code(ui, &code_lines);
    }
}

fn render_line(ui: &mut Ui, line: &str) {
    let p = palette(ui.visuals().dark_mode);

    if line.trim().is_empty() {
        ui.add_space(4.0);
        return;
    }

    if let Some(rest) = line.strip_prefix("### ") {
        ui.label(RichText::new(rest).size(14.5).strong().color(p.text));
        return;
    }
    if let Some(rest) = line.strip_prefix("## ") {
        ui.label(RichText::new(rest).size(16.5).strong().color(p.text));
        return;
    }
    if let Some(rest) = line.strip_prefix("# ") {
        ui.label(RichText::new(rest).size(19.0).strong().color(p.text));
        return;
    }
    if let Some(rest) = line.strip_prefix("> ") {
        egui::Frame::none()
            .fill(p.input)
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| inline(ui, rest));
            });
        return;
    }
    if let Some(rest) = line.strip_prefix("- ") {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("•").size(13.0).color(p.muted));
            inline(ui, rest);
        });
        return;
    }

    ui.horizontal_wrapped(|ui| inline(ui, line));
}

fn render_code(ui: &mut Ui, lines: &[String]) {
    let p = palette(ui.visuals().dark_mode);
    let code = lines.join("\n");

    egui::Frame::none()
        .fill(p.input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(code.as_str())
                        .monospace()
                        .size(12.5)
                        .color(p.text),
                );
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("копировать").clicked() {
                            ui.ctx().copy_text(code.clone());
                        }
                    });
                });
            });
        });
}

fn inline(ui: &mut Ui, text: &str) {
    let p = palette(ui.visuals().dark_mode);
    for segment in parse_inline(text) {
        match segment {
            Segment::Text(chunk) => {
                if !chunk.is_empty() {
                    ui.label(RichText::new(chunk).size(14.0).color(p.text));
                }
            }
            Segment::Strong(chunk) => {
                ui.label(RichText::new(chunk).size(14.0).strong().color(p.text));
            }
            Segment::Code(chunk) => {
                ui.label(
                    RichText::new(chunk)
                        .monospace()
                        .size(13.0)
                        .color(p.accent),
                );
            }
            Segment::Link(label, url) => {
                ui.hyperlink_to(RichText::new(label).size(14.0).color(p.accent), url);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Strong,
    Code,
    Link,
}

/// Разбирает строку на фрагменты разметки.
pub fn parse_inline(input: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut rest = input;

    while let Some((index, marker)) = next_marker(rest) {
        if index > 0 {
            segments.push(Segment::Text(&rest[..index]));
        }

        let tail = &rest[index..];
        match marker {
            Marker::Strong => {
                if tail.len() > 4 {
                    if let Some(end) = tail[2..].find("**") {
                        segments.push(Segment::Strong(&tail[2..2 + end]));
                        rest = &tail[2 + end + 2..];
                        continue;
                    }
                }
                segments.push(Segment::Text(&tail[..2]));
                rest = &tail[2..];
            }
            Marker::Code => {
                if let Some(end) = tail[1..].find('`') {
                    segments.push(Segment::Code(&tail[1..1 + end]));
                    rest = &tail[1 + end + 1..];
                } else {
                    segments.push(Segment::Text(&tail[..1]));
                    rest = &tail[1..];
                }
            }
            Marker::Link => {
                if let Some((label, url, consumed)) = parse_link(tail) {
                    segments.push(Segment::Link(label, url));
                    rest = &tail[consumed..];
                } else {
                    segments.push(Segment::Text(&tail[..1]));
                    rest = &tail[1..];
                }
            }
        }
    }

    if !rest.is_empty() {
        segments.push(Segment::Text(rest));
    }
    segments
}

fn next_marker(input: &str) -> Option<(usize, Marker)> {
    let bytes = input.as_bytes();
    let mut best: Option<(usize, Marker)> = None;

    for (index, byte) in bytes.iter().enumerate() {
        let marker = match byte {
            b'*' if bytes.get(index + 1) == Some(&b'*') => Marker::Strong,
            b'`' => Marker::Code,
            b'[' => Marker::Link,
            _ => continue,
        };
        let replace = match best {
            Some((best_index, _)) => index < best_index,
            None => true,
        };
        if replace {
            best = Some((index, marker));
        }
    }

    best
}

fn parse_link(text: &str) -> Option<(&str, &str, usize)> {
    let text = text.strip_prefix('[')?;
    let close = text.find(']')?;
    let label = &text[..close];
    let after = text.get(close + 1..)?.strip_prefix('(')?;
    let url_end = after.find(')')?;
    let url = &after[..url_end];

    if label.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }

    Some((label, url, 1 + close + 1 + 1 + url_end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_single_segment() {
        assert_eq!(
            parse_inline("просто текст"),
            vec![Segment::Text("просто текст")]
        );
    }

    #[test]
    fn parses_strong_and_code() {
        assert_eq!(
            parse_inline("нажмите **Auth** и `ping`"),
            vec![
                Segment::Text("нажмите "),
                Segment::Strong("Auth"),
                Segment::Text(" и "),
                Segment::Code("ping")
            ]
        );
    }

    #[test]
    fn parses_link() {
        assert_eq!(
            parse_inline("[Central](https://my.zerotier.com)"),
            vec![Segment::Link("Central", "https://my.zerotier.com")]
        );
    }

    #[test]
    fn broken_markup_falls_back_to_text() {
        assert_eq!(parse_inline("**незакрытый"), {
            let mut expected = vec![Segment::Text("**")];
            expected.push(Segment::Text("незакрытый"));
            expected
        });
        assert_eq!(
            parse_inline("[без ссылки]"),
            vec![Segment::Text("["), Segment::Text("без ссылки]")]
        );
    }

    #[test]
    fn unclosed_code_is_text() {
        assert_eq!(
            parse_inline("`abc"),
            vec![Segment::Text("`"), Segment::Text("abc")]
        );
    }

    #[test]
    fn cyrillic_indices_are_safe() {
        let segments = parse_inline("привет **мир**");
        assert_eq!(
            segments,
            vec![Segment::Text("привет "), Segment::Strong("мир")]
        );
    }
}

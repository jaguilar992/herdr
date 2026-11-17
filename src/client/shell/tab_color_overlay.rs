use super::*;
use crate::client::shell::tab_colors::{ClientTabColorOverlay, TAB_COLOR_PRESETS};

pub(super) fn render_tab_color_overlay(
    b: &mut Buffer,
    picker: &ClientTabColorOverlay,
    p: &Palette,
) -> Option<OverlayRender> {
    let height = if picker.custom {
        10
    } else {
        TAB_COLOR_PRESETS.len() as u16 + 7
    };
    let q = popup(b.area, 56, height)?;
    let i = panel(b, q, p.accent, p.panel_bg)?;
    if i.width < 12 || i.height < 7 {
        return None;
    }
    let base = Style::default().fg(p.text).bg(p.panel_bg);
    put_text(
        b,
        i.x,
        i.y,
        i.width,
        "tab color",
        base.add_modifier(Modifier::BOLD),
    );
    let mut result = OverlayRender {
        area: q,
        ..OverlayRender::default()
    };
    if picker.custom {
        put_text(b, i.x, i.y + 1, i.width, "Hex color (#RRGGBB)", base);
        let input = Rect::new(i.x, i.y + 3, i.width.saturating_sub(6), 1);
        b.set_style(input, Style::default().fg(p.text).bg(p.surface0));
        result.cursor = text_editor::render(
            b,
            input,
            &picker.input,
            Style::default().fg(p.text).bg(p.surface0),
        );
        if let Ok(color) = picker.input.trim().parse::<crate::tab_color::TabColor>() {
            put_text(
                b,
                input.right() + 1,
                input.y,
                3,
                "   ",
                Style::default().bg(color.background()),
            );
        }
        if let Some(error) = &picker.error {
            put_text(b, i.x, i.y + 4, i.width, error, base);
        }
        let buttons = row(i, &[10, 12], 2, 6);
        let [save, cancel] = buttons.as_slice() else {
            return None;
        };
        button(
            b,
            *save,
            " ↵ apply ",
            Style::default().fg(p.accent_foreground()).bg(p.accent),
        );
        button(
            b,
            *cancel,
            " esc cancel ",
            Style::default().fg(p.text).bg(p.surface0),
        );
        result.primary = *save;
        result.cancel = *cancel;
    } else {
        let visible_rows = usize::from(i.height.saturating_sub(3));
        let first = picker
            .highlighted
            .saturating_sub(visible_rows.saturating_sub(1));
        for index in first..(TAB_COLOR_PRESETS.len() + 2).min(first + visible_rows) {
            let y = i.y + 2 + (index - first) as u16;
            if y >= i.bottom().saturating_sub(1) {
                break;
            }
            let rect = Rect::new(i.x, y, i.width, 1);
            let selected = index == picker.highlighted;
            let style = if selected {
                Style::default().fg(p.accent_foreground()).bg(p.accent)
            } else {
                base
            };
            b.set_style(rect, style);
            if let Some((name, color)) = TAB_COLOR_PRESETS.get(index) {
                put_text(
                    b,
                    rect.x + 1,
                    y,
                    2,
                    "  ",
                    Style::default().bg(color.background()),
                );
                let mark = if picker.current == Some(*color) {
                    " ✓"
                } else {
                    ""
                };
                put_text(
                    b,
                    rect.x + 4,
                    y,
                    rect.width.saturating_sub(4),
                    &format!("{name:<10} {color}{mark}"),
                    style,
                );
            } else {
                let label = if index == TAB_COLOR_PRESETS.len() {
                    match picker.current.filter(|current| {
                        !TAB_COLOR_PRESETS.iter().any(|(_, color)| color == current)
                    }) {
                        Some(color) => format!("Custom hex… {color} ✓"),
                        None => "Custom hex…".into(),
                    }
                } else if picker.current.is_none() {
                    "Remove color ✓".into()
                } else {
                    "Remove color".into()
                };
                put_text(
                    b,
                    rect.x + 1,
                    y,
                    rect.width.saturating_sub(1),
                    &label,
                    style,
                );
            }
            result.tab_color_rows.push((rect, index));
        }
        let cancel = Rect::new(i.x, i.bottom().saturating_sub(1), 12.min(i.width), 1);
        button(
            b,
            cancel,
            " esc cancel ",
            Style::default().fg(p.text).bg(p.surface0),
        );
        result.cancel = cancel;
    }
    Some(result)
}

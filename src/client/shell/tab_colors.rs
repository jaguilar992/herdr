use super::*;
use crate::tab_color::TabColor;
use crossterm::event::{MouseButton, MouseEventKind};

pub(super) const TAB_COLOR_PRESETS: &[(&str, TabColor)] = &[
    ("Blue", TabColor(0x00, 0x7F, 0xFF)),
    ("Green", TabColor(0x21, 0x57, 0x32)),
    ("Yellow", TabColor(0xF9, 0xE6, 0x4F)),
    ("Orange", TabColor(0xFF, 0x3D, 0x00)),
    ("Red", TabColor(0xDD, 0x05, 0x31)),
    ("Purple", TabColor(0x83, 0x25, 0x61)),
    ("Cyan", TabColor(0x61, 0xDA, 0xFB)),
    ("Mint", TabColor(0x42, 0xB8, 0x83)),
];

#[derive(Debug)]
pub(super) struct ClientTabColorOverlay {
    pub(super) tab_id: String,
    pub(super) highlighted: usize,
    pub(super) current: Option<TabColor>,
    pub(super) custom: bool,
    pub(super) input: TextEditor,
    pub(super) error: Option<String>,
}

impl ClientShellState {
    pub(super) fn request_tab_color_overlay(
        &mut self,
        tab_id: String,
        outcome: &mut ClientShellInput,
    ) {
        let method =
            crate::api::schema::Method::TabColorSet(crate::api::schema::TabColorSetParams {
                tab_id: tab_id.clone(),
                color: None,
            });
        if self.supports_endpoint_method(&method) {
            self.open_tab_color_overlay(tab_id);
        } else {
            self.push_endpoint_method(method, outcome);
        }
        outcome.repaint = true;
    }

    pub(super) fn open_tab_color_overlay(&mut self, tab_id: String) {
        let current = self
            .endpoints
            .iter()
            .find(|endpoint| endpoint.endpoint_id == self.active_endpoint_id)
            .and_then(|endpoint| {
                self.snapshot
                    .as_deref()
                    .and_then(|snapshot| endpoint.tab_colors(snapshot))
            })
            .and_then(|colors| colors.get(&tab_id))
            .copied();
        let highlighted = current
            .and_then(|current| {
                TAB_COLOR_PRESETS
                    .iter()
                    .position(|(_, color)| *color == current)
            })
            .unwrap_or(0);
        self.overlay = Some(ClientShellOverlay::TabColor(ClientTabColorOverlay {
            tab_id,
            highlighted,
            current,
            custom: false,
            input: TextEditor::new(
                &current
                    .map(|color| color.to_string())
                    .unwrap_or_else(|| "#".into()),
                true,
            ),
            error: None,
        }));
    }

    pub(super) fn accept_tab_color_selection(&mut self, outcome: &mut ClientShellInput) {
        let Some(ClientShellOverlay::TabColor(picker)) = self.overlay.as_mut() else {
            return;
        };
        let color = if picker.custom {
            match picker.input.trim().parse::<TabColor>() {
                Ok(color) => Some(color),
                Err(error) => {
                    picker.error = Some(error);
                    outcome.repaint = true;
                    return;
                }
            }
        } else if let Some((_, color)) = TAB_COLOR_PRESETS.get(picker.highlighted) {
            Some(*color)
        } else if picker.highlighted == TAB_COLOR_PRESETS.len() {
            picker.custom = true;
            outcome.repaint = true;
            return;
        } else {
            None
        };
        let tab_id = picker.tab_id.clone();
        self.overlay = None;
        self.push_endpoint_method(
            crate::api::schema::Method::TabColorSet(crate::api::schema::TabColorSetParams {
                tab_id,
                color,
            }),
            outcome,
        );
        outcome.repaint = true;
    }

    pub(super) fn route_tab_color_key(
        &mut self,
        key: &crate::input::TerminalKey,
        outcome: &mut ClientShellInput,
    ) {
        if key.code == KeyCode::Esc {
            self.overlay = None;
            outcome.repaint = true;
            return;
        }
        if key.code == KeyCode::Enter {
            self.accept_tab_color_selection(outcome);
            return;
        }
        let Some(ClientShellOverlay::TabColor(picker)) = self.overlay.as_mut() else {
            return;
        };
        if picker.custom {
            if picker.input.handle_key(key).is_some() {
                picker.error = None;
                outcome.repaint = true;
            }
        } else {
            let count = TAB_COLOR_PRESETS.len() + 2;
            match key.code {
                KeyCode::Up | KeyCode::BackTab => {
                    picker.highlighted = (picker.highlighted + count - 1) % count
                }
                KeyCode::Down | KeyCode::Tab => {
                    picker.highlighted = (picker.highlighted + 1) % count
                }
                KeyCode::Home => picker.highlighted = 0,
                KeyCode::End => picker.highlighted = count - 1,
                _ => return,
            }
            outcome.repaint = true;
        }
    }

    pub(super) fn handle_tab_color_mouse(
        &mut self,
        mouse: &crossterm::event::MouseEvent,
        outcome: &mut ClientShellInput,
    ) {
        let point = (mouse.column, mouse.row);
        if matches!(
            mouse.kind,
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        ) {
            let code = if mouse.kind == MouseEventKind::ScrollUp {
                KeyCode::Up
            } else {
                KeyCode::Down
            };
            self.route_tab_color_key(
                &crate::input::TerminalKey::new(code, crossterm::event::KeyModifiers::NONE),
                outcome,
            );
            return;
        }
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        if !super::contains(self.hits.tab_color_popup, point)
            || super::contains(self.hits.overlay_cancel, point)
        {
            self.overlay = None;
        } else if super::contains(self.hits.overlay_primary, point) {
            self.accept_tab_color_selection(outcome);
        } else if let Some((_, index)) = self
            .hits
            .tab_color_rows
            .iter()
            .find(|(rect, _)| super::contains(*rect, point))
        {
            if let Some(ClientShellOverlay::TabColor(picker)) = self.overlay.as_mut() {
                picker.highlighted = *index;
            }
            self.accept_tab_color_selection(outcome);
        }
        outcome.repaint = true;
    }
}

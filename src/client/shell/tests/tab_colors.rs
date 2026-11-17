use super::*;
use crate::api::schema::{Method, TabColorSetParams};
use crate::input::TerminalKey;
use crate::protocol::endpoint::EndpointTabColors;

fn endpoint_requests(outcome: &ClientShellInput) -> Vec<&crate::api::schema::Request> {
    outcome
        .actions
        .iter()
        .filter_map(|action| match action {
            ClientShellAction::Endpoint { request, .. } => Some(request.as_ref()),
            _ => None,
        })
        .collect()
}

#[test]
fn active_tab_has_a_white_left_corner_with_and_without_custom_color() {
    let config = ClientShellConfig::from_config(&Config::default());
    let area = Rect::new(0, 0, 80, 1);
    let colors = [("tab_1".into(), "#34699A".parse().unwrap())]
        .into_iter()
        .collect();
    for colors in [None, Some(&colors)] {
        for focused in [0, 1] {
            let mut snapshot = snapshot();
            let mut second = snapshot.tabs[0].clone();
            second.tab_id = "tab_2".into();
            second.number = 2;
            snapshot.tabs.push(second);
            for (index, tab) in snapshot.tabs.iter_mut().enumerate() {
                tab.focused = index == focused;
            }
            let mut buffer = Buffer::empty(area);
            let mut hits = ShellHitMap::default();
            render::render_tab_bar(
                &mut buffer,
                area,
                &snapshot,
                &config,
                colors,
                &mut 0,
                &mut false,
                None,
                &mut hits,
            );
            for (index, (rect, _)) in hits.tabs.iter().enumerate() {
                let cell = &buffer[(rect.x, rect.y)];
                if index == focused {
                    assert_eq!(cell.symbol(), "◤");
                    assert_eq!(cell.fg, ratatui::style::Color::Rgb(255, 255, 255));
                    assert_eq!(cell.bg, buffer[(rect.x + 1, rect.y)].bg);
                } else {
                    assert_ne!(cell.symbol(), "◤");
                }
            }
        }
    }
}

#[test]
fn active_tab_corner_remains_visible_when_tabs_scroll() {
    for mouse_capture in [false, true] {
        let mut config = ClientShellConfig::from_config(&Config::default());
        config.mouse_capture = mouse_capture;
        let mut snapshot = snapshot();
        snapshot.tabs[0].label = "long-tab-label".into();
        snapshot.tabs[0].focused = false;
        for number in [2, 3] {
            let mut tab = snapshot.tabs[0].clone();
            tab.tab_id = format!("tab_{number}");
            tab.number = number;
            tab.focused = number == 2;
            snapshot.tabs.push(tab);
        }
        let area = Rect::new(0, 0, 24, 1);
        let mut buffer = Buffer::empty(area);
        let mut hits = ShellHitMap::default();
        render::render_tab_bar(
            &mut buffer,
            area,
            &snapshot,
            &config,
            None,
            &mut 1,
            &mut false,
            None,
            &mut hits,
        );
        let (rect, tab_id) = &hits.tabs[0];
        assert_eq!(tab_id, "tab_2");
        assert_eq!(buffer[(rect.x, rect.y)].symbol(), "◤");
        assert_eq!(
            buffer[(rect.x, rect.y)].fg,
            ratatui::style::Color::Rgb(255, 255, 255)
        );
    }
}

#[test]
fn tab_color_render_preserves_legacy_styles_and_geometry() {
    let snapshot = snapshot();
    let config = ClientShellConfig::from_config(&Config::default());
    let area = Rect::new(0, 0, 80, 1);
    let mut legacy = Buffer::empty(area);
    let mut colored = Buffer::empty(area);
    let mut old_hits = ShellHitMap::default();
    let mut new_hits = ShellHitMap::default();
    let colors = [("tab_1".to_owned(), "#FFFFFF".parse().unwrap())]
        .into_iter()
        .collect();
    render::render_tab_bar(
        &mut legacy,
        area,
        &snapshot,
        &config,
        None,
        &mut 0,
        &mut false,
        None,
        &mut old_hits,
    );
    render::render_tab_bar(
        &mut colored,
        area,
        &snapshot,
        &config,
        Some(&colors),
        &mut 0,
        &mut false,
        None,
        &mut new_hits,
    );
    assert_eq!(old_hits.tabs, new_hits.tabs);
    let rect = new_hits.tabs[0].0;
    for x in rect.x..rect.right() {
        assert_eq!(
            colored[(x, 0)].bg,
            ratatui::style::Color::Rgb(255, 255, 255)
        );
        assert_eq!(
            colored[(x, 0)].fg,
            if x == rect.x {
                ratatui::style::Color::Rgb(255, 255, 255)
            } else {
                ratatui::style::Color::Black
            }
        );
        assert!(colored[(x, 0)]
            .modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED));
    }
    assert_eq!(legacy[(rect.x, 0)].bg, config.palette.accent);
    let mut unchanged = Buffer::empty(area);
    render::render_tab_bar(
        &mut unchanged,
        area,
        &snapshot,
        &config,
        Some(&Default::default()),
        &mut 0,
        &mut false,
        None,
        &mut ShellHitMap::default(),
    );
    assert_eq!(legacy, unchanged);
}

#[test]
fn tab_color_inactive_background_and_text_are_independent_of_focus_and_label() {
    let mut projected = snapshot();
    projected.tabs[0].focused = false;
    projected.tabs[0].custom_label = true;
    let config = ClientShellConfig::from_config(&Config::default());
    let area = Rect::new(0, 0, 80, 1);
    for hex in ["#000000", "#FFFFFF", "#FF0000"] {
        let color: crate::tab_color::TabColor = hex.parse().unwrap();
        let colors = [("tab_1".into(), color)].into_iter().collect();
        let mut buffer = Buffer::empty(area);
        let mut hits = ShellHitMap::default();
        render::render_tab_bar(
            &mut buffer,
            area,
            &projected,
            &config,
            Some(&colors),
            &mut 0,
            &mut false,
            None,
            &mut hits,
        );
        let cell = &buffer[(hits.tabs[0].0.x, 0)];
        assert_eq!(cell.bg, color.background());
        assert_eq!(cell.fg, color.foreground());
        assert!(!cell
            .modifier
            .intersects(Modifier::BOLD | Modifier::UNDERLINED));
    }
}

#[test]
fn tab_color_projection_is_scoped_to_snapshot_and_connection_generation() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    let colors = [("tab_1".to_owned(), "#123456".parse().unwrap())]
        .into_iter()
        .collect();
    let projection = EndpointTabColors {
        boot_id: "boot-1".into(),
        revision: 1,
        colors,
    };
    state.set_endpoint_tab_colors(&ClientEndpointId::Local, 4, projection.clone());
    let endpoint = &mut state.endpoints[0];
    endpoint.snapshot_generation = Some(4);
    assert!(endpoint.tab_colors(&snapshot()).is_some());
    endpoint.snapshot_generation = Some(5);
    assert!(endpoint.tab_colors(&snapshot()).is_none());
    endpoint.snapshot_generation = Some(4);
    let mut newer = snapshot();
    newer.revision = 2;
    assert!(endpoint.tab_colors(&newer).is_none());
    newer.revision = 1;
    newer.boot_id = "another-boot".into();
    assert!(endpoint.tab_colors(&newer).is_none());
    let cleared = EndpointTabColors {
        colors: Default::default(),
        ..projection
    };
    state.set_endpoint_tab_colors(&ClientEndpointId::Local, 4, cleared.clone());
    state.set_endpoint_tab_colors(
        &ClientEndpointId::Local,
        3,
        EndpointTabColors {
            revision: 99,
            ..cleared
        },
    );
    assert!(state.endpoints[0]
        .tab_colors(&snapshot())
        .unwrap()
        .is_empty());
}

#[test]
fn tab_color_picker_targets_clicked_tab_and_cancel_is_side_effect_free() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    let mut projected = snapshot();
    let mut other = projected.tabs[0].clone();
    other.tab_id = "tab_2".into();
    other.focused = false;
    projected.tabs.push(other);
    state.set_snapshot(Box::new(projected));
    state.open_tab_context_menu("tab_2".into(), 0, 0);
    let Some(ClientShellOverlay::ContextMenu(menu)) = state.overlay.as_ref() else {
        panic!("menu")
    };
    let color_index = menu
        .items()
        .iter()
        .position(|item| item.action == ClientContextMenuAction::TabColor)
        .unwrap();
    let mut outcome = ClientShellInput::default();
    state.activate_context_menu_item(color_index, &mut outcome);
    assert!(
        outcome.actions.is_empty(),
        "opening colors must not focus the clicked tab"
    );
    state.accept_tab_color_selection(&mut outcome);
    let requests = endpoint_requests(&outcome);
    assert_eq!(requests.len(), 1);
    assert!(
        matches!(&requests[0].method, Method::TabColorSet(TabColorSetParams { tab_id, color: Some(_) }) if tab_id == "tab_2")
    );
    assert_eq!(
        state.snapshot.as_ref().unwrap().focused_tab_id.as_deref(),
        Some("tab_1")
    );
    state.open_tab_color_overlay("tab_2".into());
    let mut outcome = ClientShellInput::default();
    state.route_tab_color_key(
        &crate::input::TerminalKey::new(KeyCode::Esc, KeyModifiers::NONE),
        &mut outcome,
    );
    assert!(endpoint_requests(&outcome).is_empty());
    assert!(state.overlay.is_none());
}

#[test]
fn tab_color_prefix_shortcut_opens_selector_and_keeps_lowercase_new_tab() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.set_pane_surface(surface());
    let press = |code, modifiers| RawInputEvent::Key(TerminalKey::new(code, modifiers));
    let result = state.handle_raw_events(vec![
        press(KeyCode::Char('b'), KeyModifiers::CONTROL),
        press(KeyCode::Char('C'), KeyModifiers::SHIFT),
    ]);
    assert!(result.actions.is_empty());
    assert!(
        matches!(&state.overlay, Some(ClientShellOverlay::TabColor(picker)) if picker.tab_id == "tab_1")
    );
    state.overlay = None;
    state.handle_raw_events(crate::raw_input::parse_framed_input(b"\x02C"));
    assert!(matches!(
        state.overlay,
        Some(ClientShellOverlay::TabColor(_))
    ));
    state.overlay = None;
    state.handle_raw_events(vec![
        press(KeyCode::Char('b'), KeyModifiers::CONTROL),
        press(KeyCode::Char('c'), KeyModifiers::NONE),
    ]);
    assert!(matches!(
        state.overlay,
        Some(ClientShellOverlay::Rename(ClientRenameOverlay {
            target: ClientRenameTarget::NewTab { .. },
            ..
        }))
    ));
}

#[test]
fn tab_color_prefix_shortcut_respects_rebinding_and_server_capabilities() {
    let config: Config = toml::from_str("[keys]\ntab_color = 'prefix+t'\n").unwrap();
    let profile = config.local_keybindings_profile_toml().unwrap();
    assert!(profile.contains("tab_color = \"prefix+t\""));
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
    state.set_snapshot(Box::new(snapshot()));
    let press = |code, modifiers| RawInputEvent::Key(TerminalKey::new(code, modifiers));
    state.handle_raw_events(vec![
        press(KeyCode::Char('b'), KeyModifiers::CONTROL),
        press(KeyCode::Char('t'), KeyModifiers::NONE),
    ]);
    assert!(matches!(
        state.overlay,
        Some(ClientShellOverlay::TabColor(_))
    ));
    state.overlay = None;
    state.set_endpoint_methods(Some(vec!["tab.focus".into()]));
    let result = state.handle_raw_events(vec![
        press(KeyCode::Char('b'), KeyModifiers::CONTROL),
        press(KeyCode::Char('t'), KeyModifiers::NONE),
    ]);
    assert!(state.overlay.is_none());
    assert!(endpoint_requests(&result).is_empty());
}

#[test]
fn tab_color_menu_opens_from_a_terminal_right_click_report() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.set_pane_surface(surface());
    state.compose(106, 30).unwrap();
    let rect = state.hits.tabs[0].0;
    let report = format!("\x1b[<2;{};{}M", rect.x + 2, rect.y + 1);
    let result = state.handle_raw_events(crate::raw_input::parse_framed_input(report.as_bytes()));
    assert!(result.repaint);
    let Some(ClientShellOverlay::ContextMenu(menu)) = state.overlay.as_ref() else {
        panic!("right-click must open tab menu")
    };
    assert!(
        matches!(&menu.target, ClientContextMenuTarget::Tab { tab_id, .. } if tab_id == "tab_1")
    );
    assert!(menu
        .items()
        .iter()
        .any(|item| item.action == ClientContextMenuAction::TabColor));
    assert!(state.compose(106, 30).is_some());
}

#[test]
fn tab_color_picker_mouse_and_paste_submit_custom_hex() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.set_pane_surface(surface());
    state.open_tab_color_overlay("tab_1".into());
    state.compose(106, 30).unwrap();
    let row = state
        .hits
        .tab_color_rows
        .iter()
        .find(|(_, index)| *index == super::super::tab_colors::TAB_COLOR_PRESETS.len())
        .unwrap()
        .0;
    let click = |rect: Rect| {
        RawInputEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        })
    };
    let result = state.handle_raw_events(vec![click(row)]);
    assert!(endpoint_requests(&result).is_empty());
    assert!(state.insert_overlay_text("#123456"));
    state.compose(106, 30).unwrap();
    let result = state.handle_raw_events(vec![click(state.hits.overlay_primary)]);
    assert!(
        matches!(&endpoint_requests(&result)[0].method, Method::TabColorSet(TabColorSetParams { color: Some(color), .. }) if color.to_string() == "#123456")
    );
}

#[test]
fn tab_color_menu_on_older_server_is_a_local_unsupported_action() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.set_endpoint_methods(Some(vec!["tab.focus".into()]));
    state.open_tab_context_menu("tab_1".into(), 0, 0);
    let Some(ClientShellOverlay::ContextMenu(menu)) = state.overlay.as_ref() else {
        panic!("menu")
    };
    let index = menu
        .items()
        .iter()
        .position(|item| item.action == ClientContextMenuAction::TabColor)
        .unwrap();
    let mut outcome = ClientShellInput::default();
    state.activate_context_menu_item(index, &mut outcome);
    assert!(endpoint_requests(&outcome).is_empty());
    assert!(state.overlay.is_none());
    assert!(state.endpoints[0].snapshot.is_some());
}

#[test]
fn tab_color_custom_input_rejects_invalid_values_and_supports_clear() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    state.set_snapshot(Box::new(snapshot()));
    state.open_tab_color_overlay("tab_1".into());
    let Some(ClientShellOverlay::TabColor(picker)) = state.overlay.as_mut() else {
        panic!("picker")
    };
    picker.custom = true;
    picker.input = TextEditor::new("#XYZ", false);
    let mut outcome = ClientShellInput::default();
    state.accept_tab_color_selection(&mut outcome);
    assert!(endpoint_requests(&outcome).is_empty());
    assert!(
        matches!(&state.overlay, Some(ClientShellOverlay::TabColor(picker)) if picker.error.is_some())
    );
    let Some(ClientShellOverlay::TabColor(picker)) = state.overlay.as_mut() else {
        panic!("picker")
    };
    picker.input = TextEditor::new("#ab12ef", false);
    state.accept_tab_color_selection(&mut outcome);
    assert!(
        matches!(&endpoint_requests(&outcome)[0].method, Method::TabColorSet(TabColorSetParams { color: Some(color), .. }) if color.to_string() == "#AB12EF")
    );
    state.open_tab_color_overlay("tab_1".into());
    let Some(ClientShellOverlay::TabColor(picker)) = state.overlay.as_mut() else {
        panic!("picker")
    };
    picker.highlighted = super::super::tab_colors::TAB_COLOR_PRESETS.len() + 1;
    let mut outcome = ClientShellInput::default();
    state.accept_tab_color_selection(&mut outcome);
    assert!(matches!(
        &endpoint_requests(&outcome)[0].method,
        Method::TabColorSet(TabColorSetParams { color: None, .. })
    ));
}

use super::*;
use crate::terminal_theme::HostAppearance;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ThemeChoice {
    FollowSystem,
    Fixed(&'static str),
}

impl ThemeChoice {
    pub(super) fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::FollowSystem)
            .filter(|_| crate::platform::SYSTEM_APPEARANCE_SUPPORTED)
            .chain(crate::config::THEME_NAMES.iter().copied().map(Self::Fixed))
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::FollowSystem => "follow system",
            Self::Fixed(name) => name,
        }
    }
}

impl ClientShellState {
    fn follows_system_theme(&self) -> bool {
        self.config.theme_runtime.follows_system()
    }

    pub(crate) fn system_appearance(&self) -> Option<HostAppearance> {
        self.system_appearance
    }

    pub(super) fn configured_theme_choice(&self) -> ThemeChoice {
        if crate::platform::SYSTEM_APPEARANCE_SUPPORTED && self.follows_system_theme() {
            ThemeChoice::FollowSystem
        } else {
            ThemeChoice::Fixed(
                crate::config::canonical_theme_name(&self.config.theme_runtime.manual_name)
                    .unwrap_or("catppuccin"),
            )
        }
    }

    pub(super) fn previewed_theme(&self) -> Option<ThemeChoice> {
        match self.overlay.as_ref() {
            Some(ClientShellOverlay::Settings(settings)) => settings.preview_theme,
            _ => None,
        }
    }

    pub(super) fn refresh_theme_palette(&mut self) -> bool {
        let runtime = &self.config.theme_runtime;
        let host = &self.host_theme;
        // `theme_name` is the Settings name (preview or manual), not the resolved light/dark name.
        let (palette, name) = match self.previewed_theme() {
            Some(ThemeChoice::Fixed(name)) => (
                crate::app::client_palette_for_theme(runtime, name, host),
                name.to_owned(),
            ),
            Some(ThemeChoice::FollowSystem) => (
                crate::app::theme_for_appearance(
                    runtime,
                    self.system_appearance.or(self.host_appearance),
                    Some(host),
                )
                .0,
                runtime.manual_name.clone(),
            ),
            None => {
                let appearance = runtime.appearance(self.system_appearance, self.host_appearance);
                (
                    crate::app::resolve_effective_theme(runtime, appearance, Some(host)).0,
                    runtime.manual_name.clone(),
                )
            }
        };
        if self.config.theme_name == name && self.config.palette == palette {
            return false;
        }
        self.config.theme_name = name;
        self.config.palette = palette;
        true
    }

    pub(crate) fn set_system_appearance(&mut self, appearance: Option<HostAppearance>) -> bool {
        if self.system_appearance == appearance {
            return false;
        }
        self.system_appearance = appearance;
        match self.previewed_theme() {
            Some(ThemeChoice::FollowSystem) => self.refresh_theme_palette(),
            Some(ThemeChoice::Fixed(_)) => false,
            None => self.follows_system_theme() && self.refresh_theme_palette(),
        }
    }

    pub(crate) fn poll_system_appearance(&mut self, now: Instant) -> bool {
        if !crate::platform::SYSTEM_APPEARANCE_SUPPORTED
            || (!self.follows_system_theme()
                && self.previewed_theme() != Some(ThemeChoice::FollowSystem))
        {
            self.next_system_appearance_check = None;
            // Drop the last reading so neither this client nor the server keeps a stale one.
            return self.set_system_appearance(None);
        }
        if self
            .next_system_appearance_check
            .is_some_and(|next| now < next)
        {
            return false;
        }
        self.next_system_appearance_check = Some(now + Duration::from_secs(1));
        self.set_system_appearance(crate::platform::read_system_appearance())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ThemeAutoSwitchSource;
    use crate::raw_input::RawInputEvent;

    fn system_theme_config() -> Config {
        toml::from_str(
            r##"
[theme]
name = "tokyo-night"
auto_switch = true
auto_switch_source = "system"

[theme.custom.light]
accent = "#123456"
"##,
        )
        .unwrap()
    }

    fn shows(state: &ClientShellState, appearance: HostAppearance) -> bool {
        let runtime = &state.config.theme_runtime;
        state.config.palette
            == crate::app::theme_for_appearance(runtime, Some(appearance), Some(&state.host_theme))
                .0
    }

    #[test]
    fn system_appearance_switches_the_client_despite_opposite_terminal_reports() {
        let config = system_theme_config();
        let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
        state.set_system_appearance(Some(HostAppearance::Dark));
        assert!(shows(&state, HostAppearance::Dark));

        let light_report = state.handle_raw_events(vec![RawInputEvent::HostColorSchemeChanged(
            HostAppearance::Light,
        )]);
        assert!(!light_report.repaint);
        assert_eq!(light_report.requests.len(), 1);
        assert!(shows(&state, HostAppearance::Dark));

        assert!(state.set_system_appearance(Some(HostAppearance::Light)));
        assert!(shows(&state, HostAppearance::Light));
        assert_eq!(
            state.config.palette.accent,
            ratatui::style::Color::Rgb(18, 52, 86)
        );
        assert!(!state.set_system_appearance(Some(HostAppearance::Light)));
        let dark_report = state.handle_raw_events(vec![RawInputEvent::HostColorSchemeChanged(
            HostAppearance::Dark,
        )]);
        assert!(!dark_report.repaint);
        assert!(shows(&state, HostAppearance::Light));
        assert!(state.set_system_appearance(Some(HostAppearance::Dark)));
        assert!(shows(&state, HostAppearance::Dark));
    }

    #[test]
    fn cleared_system_appearance_falls_back_to_the_terminal() {
        let config = system_theme_config();
        let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
        state.set_system_appearance(Some(HostAppearance::Dark));
        state.handle_raw_events(vec![RawInputEvent::HostColorSchemeChanged(
            HostAppearance::Light,
        )]);
        assert!(shows(&state, HostAppearance::Dark));

        assert!(state.set_system_appearance(None));
        assert!(shows(&state, HostAppearance::Light));
    }

    #[test]
    fn canceled_manual_preview_restores_the_current_system_theme() {
        let config = system_theme_config();
        let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
        state.set_system_appearance(Some(HostAppearance::Light));
        state.open_settings_overlay();
        let manual = ThemeChoice::all().position(|choice| choice == ThemeChoice::Fixed("dracula"));
        state.select_settings_choice(manual.unwrap());
        assert_eq!(state.config.theme_name, "dracula");

        assert!(!state.set_system_appearance(Some(HostAppearance::Dark)));
        assert_eq!(state.config.theme_name, "dracula");
        state.cancel_settings_overlay();
        assert!(shows(&state, HostAppearance::Dark));
    }

    #[test]
    fn other_modes_ignore_system_appearance() {
        let mut config = system_theme_config();
        config.theme.auto_switch_source = ThemeAutoSwitchSource::Terminal;
        for auto_switch in [true, false] {
            config.theme.auto_switch = auto_switch;
            let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
            state.handle_raw_events(vec![RawInputEvent::HostColorSchemeChanged(
                HostAppearance::Dark,
            )]);
            assert!(!state.set_system_appearance(Some(HostAppearance::Light)));
            assert!(shows(&state, HostAppearance::Dark));
        }
    }
}

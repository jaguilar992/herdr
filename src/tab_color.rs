use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// Validated sRGB tab metadata; persisted and exposed as canonical #RRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TabColor(pub(crate) u8, pub(crate) u8, pub(crate) u8);

impl schemars::JsonSchema for TabColor {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TabColor".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^#[0-9A-Fa-f]{6}$",
            "examples": ["#007FFF"]
        })
    }
}

impl FromStr for TabColor {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.len() != 7
            || !value.starts_with('#')
            || !value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err("color must be #RRGGBB".into());
        }
        let component = |start| {
            u8::from_str_radix(&value[start..start + 2], 16)
                .map_err(|_| "color must be #RRGGBB".to_owned())
        };
        Ok(Self(component(1)?, component(3)?, component(5)?))
    }
}

impl TryFrom<String> for TabColor {
    type Error = String;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<TabColor> for String {
    fn from(value: TabColor) -> Self {
        value.to_string()
    }
}

impl fmt::Display for TabColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }
}

impl TabColor {
    pub(crate) fn background(self) -> ratatui::style::Color {
        ratatui::style::Color::Rgb(self.0, self.1, self.2)
    }

    /// Blend toward `base` so inactive colored tabs keep their identity while
    /// the active tab stays the most prominent. Non-RGB bases blend toward black.
    pub(crate) fn muted(self, base: ratatui::style::Color) -> Self {
        const AMOUNT: u16 = 45;
        let (r, g, b) = match base {
            ratatui::style::Color::Rgb(r, g, b) => (r, g, b),
            _ => (0, 0, 0),
        };
        let mix = |color: u8, base: u8| {
            ((u16::from(color) * AMOUNT + u16::from(base) * (100 - AMOUNT) + 50) / 100) as u8
        };
        Self(mix(self.0, r), mix(self.1, g), mix(self.2, b))
    }

    pub(crate) fn foreground(self) -> ratatui::style::Color {
        let linear = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let luminance = 0.2126 * linear(self.0) + 0.7152 * linear(self.1) + 0.0722 * linear(self.2);
        if (luminance + 0.05) / 0.05 >= 1.05 / (luminance + 0.05) {
            ratatui::style::Color::Black
        } else {
            ratatui::style::Color::White
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_color_hex_is_strict_and_canonical() {
        let color: TabColor = "#aB12Ef".parse().unwrap();
        assert_eq!(color.to_string(), "#AB12EF");
        assert_eq!(serde_json::to_string(&color).unwrap(), "\"#AB12EF\"");
        assert_eq!(
            serde_json::from_str::<TabColor>("\"#ab12ef\"").unwrap(),
            color
        );
        for invalid in [
            "",
            "red",
            "#abc",
            "123456",
            "#GG0000",
            "#12345678",
            " #123456",
            "#é1234",
        ] {
            assert!(invalid.parse::<TabColor>().is_err(), "{invalid}");
            assert!(serde_json::from_value::<TabColor>(serde_json::json!(invalid)).is_err());
        }
    }

    #[test]
    fn muted_tab_color_blends_toward_the_base() {
        let color: TabColor = "#FF0000".parse().unwrap();
        assert_eq!(
            color.muted(ratatui::style::Color::Rgb(0, 0, 0)),
            TabColor(115, 0, 0)
        );
        assert_eq!(
            color.muted(ratatui::style::Color::Rgb(255, 255, 255)),
            TabColor(255, 140, 140)
        );
        assert_eq!(
            color.muted(ratatui::style::Color::Reset),
            TabColor(115, 0, 0)
        );
    }

    #[test]
    fn tab_color_text_uses_the_higher_contrast_of_black_and_white() {
        use ratatui::style::Color;
        assert_eq!(
            "#000000".parse::<TabColor>().unwrap().foreground(),
            Color::White
        );
        assert_eq!(
            "#FFFFFF".parse::<TabColor>().unwrap().foreground(),
            Color::Black
        );
        assert_eq!(
            "#FF0000".parse::<TabColor>().unwrap().foreground(),
            Color::Black
        );
        assert_eq!(
            "#007FFF".parse::<TabColor>().unwrap().foreground(),
            Color::Black
        );
    }
}

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// A color shared by rudof's visualization backends: a name from a small palette, or `#rrggbb`.
///
/// # Notes
/// - The names must stay in sync with the colors supported by PlantUML.
/// - See: <https://github.com/qywx/PlantUML-colors>
#[derive(Serialize, Deserialize, PartialEq, Eq, Debug, Clone, Copy, Default, Hash)]
#[serde(try_from = "String", into = "String")]
pub enum Color {
    White,
    #[default]
    Black,
    Cyan,
    Gray,
    Red,
    Green,
    Blue,
    Yellow,
    LightBlue,
    LightGreen,
    LightCoral,
    LightGray,
    /// The amounts of red, green and blue.
    Rgb(u8, u8, u8),
}

/// The names of the palette in the configuration files.
const PALETTE: [(&str, Color); 12] = [
    ("white", Color::White),
    ("black", Color::Black),
    ("cyan", Color::Cyan),
    ("gray", Color::Gray),
    ("red", Color::Red),
    ("green", Color::Green),
    ("blue", Color::Blue),
    ("yellow", Color::Yellow),
    ("light_blue", Color::LightBlue),
    ("light_green", Color::LightGreen),
    ("light_coral", Color::LightCoral),
    ("light_gray", Color::LightGray),
];

impl Color {
    /// Returns the canonical (PascalCase) name of the color, or `#RRGGBB`, as understood by every
    /// backend.
    pub fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Color::White => "White",
            Color::Black => "Black",
            Color::Cyan => "Cyan",
            Color::Gray => "Gray",
            Color::Red => "Red",
            Color::Green => "Green",
            Color::Blue => "Blue",
            Color::Yellow => "Yellow",
            Color::LightBlue => "LightBlue",
            Color::LightGreen => "LightGreen",
            Color::LightCoral => "LightCoral",
            Color::LightGray => "LightGray",
            Color::Rgb(r, g, b) => return Cow::Owned(format!("#{r:02X}{g:02X}{b:02X}")),
        })
    }
}

impl Color {
    /// The color of a text that is easy to read on this color: black or white.
    #[must_use]
    pub fn contrast(self) -> Color {
        let (r, g, b) = match self {
            Color::Rgb(r, g, b) => (r, g, b),
            Color::Black | Color::Red | Color::Green | Color::Blue => return Color::White,
            _ => return Color::Black,
        };
        // How bright the eye sees each color
        let brightness = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
        if brightness < 128 { Color::White } else { Color::Black }
    }
}

/// The text is not a color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownColor(String);

impl std::error::Error for UnknownColor {}

impl Display for UnknownColor {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let names = PALETTE.map(|(name, _)| name).join(", ");
        write!(f, "unknown color '{}', expected #rrggbb or one of {names}", self.0)
    }
}

impl FromStr for Color {
    type Err = UnknownColor;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some((_, color)) = PALETTE.iter().find(|(name, _)| *name == s) {
            return Ok(*color);
        }
        let hex = s.strip_prefix('#').filter(|hex| hex.len() == 6);
        let hex = hex.filter(|hex| hex.chars().all(|c| c.is_ascii_hexdigit()));
        let number = hex.and_then(|hex| u32::from_str_radix(hex, 16).ok());
        let [_, r, g, b] = number.ok_or_else(|| UnknownColor(s.to_owned()))?.to_be_bytes();
        Ok(Color::Rgb(r, g, b))
    }
}

impl TryFrom<String> for Color {
    type Error = UnknownColor;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        match PALETTE.iter().find(|(_, c)| *c == color) {
            Some((name, _)) => (*name).to_owned(),
            None => color.name().into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn default_is_black() {
        assert_eq!(Color::default(), Color::Black);
    }

    #[test]
    fn name_is_pascal_case() {
        assert_eq!(Color::LightCoral.name(), "LightCoral");
        assert_eq!(Color::Red.name(), "Red");
        assert_eq!(Color::LightGray.name(), "LightGray");
    }

    #[test]
    fn a_color_is_a_name_or_a_number() {
        for (text, color) in [
            ("light_blue", Color::LightBlue),
            ("#E97132", Color::Rgb(0xE9, 0x71, 0x32)),
        ] {
            assert_eq!(text.parse(), Ok(color));
            assert_eq!(String::from(color), text);
        }
        assert_eq!(Color::Rgb(0, 10, 255).name(), "#000AFF");
        for wrong in ["orange", "#12", "#é1234", "123456"] {
            let error = wrong.parse::<Color>().unwrap_err().to_string();
            assert!(error.contains(wrong), "{error}");
        }
    }

    #[test]
    fn the_contrast_is_white_for_dark_colors() {
        for dark in [Color::Black, Color::Blue, Color::Rgb(0x15, 0x60, 0x82)] {
            assert_eq!(dark.contrast(), Color::White, "{dark:?}");
        }
        for light in [Color::White, Color::Cyan, Color::Yellow, Color::LightBlue, Color::Gray] {
            assert_eq!(light.contrast(), Color::Black, "{light:?}");
        }
    }
}

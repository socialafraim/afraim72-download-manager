//! Ported from Afraim72.Core/ThemePalette.cs — Midnight Blue identity tokens.
//! Single source of the approved design tokens (02-DESIGN-TOKENS.md, accent #2FA8F5).

pub const ACCENT: &str = "#2FA8F5";
pub const BG_DARK: &str = "#0A0E14";
pub const BG_LIGHT: &str = "#F4F6F9";
pub const SURFACE_DARK: &str = "#12161D";
pub const SURFACE_LIGHT: &str = "#FFFFFF";
pub const TEXT_DARK: &str = "#EDEFF7";
pub const TEXT_LIGHT: &str = "#0A1E41";
pub const SUCCESS: &str = "#189A54";
pub const WARNING: &str = "#D9820B";
pub const DANGER: &str = "#D64545";
pub const HIGHLIGHT: &str = "#1B70DB";

pub struct Palette {
    pub bg: &'static str,
    pub surface: &'static str,
    pub text: &'static str,
}

pub fn palette(theme: &str) -> Palette {
    if theme.eq_ignore_ascii_case("light") {
        Palette {
            bg: BG_LIGHT,
            surface: SURFACE_LIGHT,
            text: TEXT_LIGHT,
        }
    } else {
        Palette {
            bg: BG_DARK,
            surface: SURFACE_DARK,
            text: TEXT_DARK,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn accent_is_the_approved_token() {
        assert_eq!(super::ACCENT, "#2FA8F5");
    }
}

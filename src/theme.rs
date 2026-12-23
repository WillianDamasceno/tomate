use gpui::WindowAppearance;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, clap::ValueEnum, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    #[default]
    System,
    Light,
    Dark,
}

impl ColorScheme {
    pub const OPTIONS: [(Self, &'static str); 3] = [
        (Self::System, "System"),
        (Self::Light, "Light"),
        (Self::Dark, "Dark"),
    ];

    pub fn palette(self, appearance: WindowAppearance) -> &'static Palette {
        match self {
            Self::Dark => &DARK,
            Self::System
                if matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                ) =>
            {
                &DARK
            }
            _ => &LIGHT,
        }
    }
}

pub struct Palette {
    pub background: u32,
    pub header: u32,
    pub surface: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
    pub control: u32,
    pub hover: u32,
    pub pressed: u32,
    pub track: u32,
    pub selected: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub highlight: u32,
    pub switch_off: u32,
    pub error: u32,
}

const LIGHT: Palette = Palette {
    background: 0xf7f7f7,
    header: 0xfafafa,
    surface: 0xffffff,
    text: 0x202020,
    muted: 0x535353,
    border: 0xdcdcdc,
    control: 0xe5e5e5,
    hover: 0xdadada,
    pressed: 0xcacaca,
    track: 0xdadada,
    selected: 0xeaf2fc,
    accent: 0x3078d4,
    accent_hover: 0x2569bd,
    highlight: 0x276bc4,
    switch_off: 0xbdbdbd,
    error: 0xb3261e,
};

const DARK: Palette = Palette {
    background: 0x242424,
    header: 0x303030,
    surface: 0x383838,
    text: 0xf7f7f7,
    muted: 0xc4c4c4,
    border: 0x474747,
    control: 0x434343,
    hover: 0x505050,
    pressed: 0x606060,
    track: 0x494949,
    selected: 0x344e6d,
    accent: 0x3078d4,
    accent_hover: 0x3584e4,
    highlight: 0x86baff,
    switch_off: 0x686868,
    error: 0xff8976,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_tracks_appearance_and_manual_choices_override_it() {
        use WindowAppearance::*;
        for appearance in [Light, VibrantLight, Dark, VibrantDark] {
            let expected = if matches!(appearance, Dark | VibrantDark) {
                DARK.background
            } else {
                LIGHT.background
            };
            assert_eq!(ColorScheme::System.palette(appearance).background, expected);
            assert_eq!(
                ColorScheme::Light.palette(appearance).background,
                LIGHT.background
            );
            assert_eq!(
                ColorScheme::Dark.palette(appearance).background,
                DARK.background
            );
        }
    }
}

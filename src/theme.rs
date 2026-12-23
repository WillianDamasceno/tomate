use gpui::WindowAppearance;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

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

    pub fn palette(self, appearance: WindowAppearance) -> Palette {
        let dark = matches!(self, Self::Dark)
            || (matches!(self, Self::System)
                && matches!(
                    appearance,
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                ));
        let base = if dark { DARK } else { LIGHT };
        match current_accent() {
            Some(accent) => with_accent(base, accent, dark),
            None => base,
        }
    }
}

#[derive(Clone, Copy)]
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

const UNSET: u32 = u32::MAX;
const NONE_ACCENT: u32 = u32::MAX - 1;
static ACCENT: AtomicU32 = AtomicU32::new(UNSET);

fn current_accent() -> Option<u32> {
    let mut cached = ACCENT.load(Ordering::Relaxed);
    if cached == UNSET {
        cached = system_accent_color().unwrap_or(NONE_ACCENT);
        ACCENT.store(cached, Ordering::Relaxed);
    }
    (cached != NONE_ACCENT).then_some(cached)
}

pub fn refresh_accent() -> bool {
    let next = system_accent_color().unwrap_or(NONE_ACCENT);
    ACCENT.swap(next, Ordering::Relaxed) != next
}

pub fn watch_accent() -> async_channel::Receiver<()> {
    let (tx, rx) = async_channel::unbounded();
    let portal_tx = tx.clone();
    std::thread::spawn(move || {
        let Ok(mut child) = Command::new("gdbus")
            .args([
                "monitor",
                "--session",
                "--dest",
                "org.freedesktop.portal.Desktop",
                "--object-path",
                "/org/freedesktop/portal/desktop",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            return;
        };
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.contains("accent-color")
                && refresh_accent()
                && portal_tx.try_send(()).is_err()
            {
                break;
            }
        }
        let _ = child.kill();
    });
    std::thread::spawn(move || {
        let Ok(mut child) = Command::new("gsettings")
            .args(["monitor", "org.gnome.desktop.interface"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            return;
        };
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if (line.starts_with("gtk-theme:") || line.starts_with("accent-color:"))
                && refresh_accent()
                && tx.try_send(()).is_err()
            {
                break;
            }
        }
        let _ = child.kill();
    });
    rx
}

fn blend(a: u32, b: u32, t: f32) -> u32 {
    let mix = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        (ca + (cb - ca) * t).round().clamp(0., 255.) as u32
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

fn with_accent(mut palette: Palette, accent: u32, dark: bool) -> Palette {
    palette.accent = accent;
    if dark {
        palette.accent_hover = blend(accent, 0xffffff, 0.14);
        palette.highlight = blend(accent, 0xffffff, 0.48);
        palette.selected = blend(palette.surface, accent, 0.28);
    } else {
        palette.accent_hover = blend(accent, 0x000000, 0.14);
        palette.highlight = blend(accent, 0x000000, 0.10);
        palette.selected = blend(palette.surface, accent, 0.12);
    }
    palette
}

fn run_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_portal_accent(output: &str) -> Option<u32> {
    // Expected gdbus format: "(<<(0.2, 0.5, 0.9)>>,)"
    let start = output.rfind('(')?;
    let end = output[start..].find(')')? + start;
    let mut parts = output[start + 1..end]
        .split(',')
        .filter_map(|s| s.trim().parse::<f64>().ok());
    let (r, g, b) = (parts.next()?, parts.next()?, parts.next()?);
    if !((0.0..=1.0).contains(&r) && (0.0..=1.0).contains(&g) && (0.0..=1.0).contains(&b)) {
        return None;
    }
    let to_u8 = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u32;
    Some((to_u8(r) << 16) | (to_u8(g) << 8) | to_u8(b))
}

fn parse_named_accent(raw: &str) -> Option<u32> {
    let lower = raw.trim().trim_matches('\'').to_ascii_lowercase();
    let table: [(&str, u32); 10] = [
        ("blue", 0x3584e4),
        ("teal", 0x2190a4),
        ("green", 0x3a944a),
        ("yellow", 0xc88800),
        ("orange", 0xed5b00),
        ("red", 0xe62d42),
        ("pink", 0xd56199),
        ("purple", 0x9141ac),
        ("slate", 0x6f8396),
        ("grey", 0x6f8396),
    ];
    table
        .into_iter()
        .find(|(name, _)| lower.contains(name))
        .map(|(_, rgb)| rgb)
}

fn parse_hex_color(raw: &str) -> Option<u32> {
    let hex = raw.trim().trim_end_matches(';').strip_prefix('#')?;
    if hex.len() == 6 {
        u32::from_str_radix(hex, 16).ok()
    } else {
        None
    }
}

fn parse_gtk_css_accent(css: &str) -> Option<u32> {
    let mut fallback = None;
    for line in css.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("@define-color ") {
            let mut parts = rest.split_whitespace();
            let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
                continue;
            };
            if name == "accent_bg_color"
                && let Some(rgb) = parse_hex_color(value)
            {
                return Some(rgb);
            }
            if name == "theme_selected_bg_color"
                && fallback.is_none()
                && let Some(rgb) = parse_hex_color(value)
            {
                fallback = Some(rgb);
            }
        }
    }
    fallback
}

fn read_gtk_theme_accent(theme_name: &str) -> Option<u32> {
    let name = theme_name.trim().trim_matches('\'');
    if name.is_empty() {
        return None;
    }
    let mut roots = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".themes"));
    }
    if let Some(data) = dirs::data_local_dir() {
        roots.push(data.join("themes"));
    }
    roots.push(PathBuf::from("/usr/share/themes"));

    for root in roots {
        for sub in ["gtk-4.0/gtk.css", "gtk-3.0/gtk.css"] {
            if let Ok(css) = fs::read_to_string(root.join(name).join(sub))
                && let Some(rgb) = parse_gtk_css_accent(&css)
            {
                return Some(rgb);
            }
        }
    }
    None
}

fn system_accent_color() -> Option<u32> {
    if let Some(out) = run_output(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "accent-color",
        ],
    ) && let Some(rgb) = parse_portal_accent(&out)
    {
        return Some(rgb);
    }
    if let Some(out) = run_output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "gtk-theme"],
    ) && let Some(rgb) = read_gtk_theme_accent(&out)
    {
        return Some(rgb);
    }
    if let Some(out) = run_output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "accent-color"],
    ) && let Some(rgb) = parse_named_accent(&out)
    {
        return Some(rgb);
    }
    None
}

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

    #[test]
    fn parses_portal_and_named_system_accents() {
        assert_eq!(
            parse_portal_accent("(<<(0.2, 0.5, 1.0)>>,)"),
            Some(0x3380ff)
        );
        assert_eq!(parse_named_accent("'ZorinGreen-Dark'"), Some(0x3a944a));
        assert_eq!(parse_named_accent("'purple'"), Some(0x9141ac));
        assert_eq!(parse_named_accent("'Adwaita'"), None);
        assert_eq!(
            parse_gtk_css_accent("@define-color theme_selected_bg_color #a26b4e;"),
            Some(0xa26b4e)
        );
        assert_eq!(
            parse_gtk_css_accent(
                "@define-color theme_selected_bg_color #111111;\n@define-color accent_bg_color #c0ffee;"
            ),
            Some(0xc0ffee)
        );
    }
}

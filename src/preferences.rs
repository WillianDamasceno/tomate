use crate::Tomate;
use crate::chime::ChimeSound;
use crate::theme::ColorScheme;
use gpui::{
    Context, FocusHandle, FontWeight, MouseButton, Role, WeakEntity, Window, div, prelude::*, px,
    rgb, size, svg,
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const DEFAULT_MINUTES: [u8; 3] = [25, 5, 15];
pub const DEFAULT_SESSIONS: u8 = 4;
pub const DEFAULT_CHIME_VOLUME: u8 = 100;
const MODES: [&str; 3] = ["Focus", "Short break", "Long break"];
const PLAY_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const RESET_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 4V10H9 M3 10A9 9 0 1 1 4 17" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub key: String,
    #[serde(default)]
    pub control: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
}

impl Shortcut {
    pub fn new(key: &str, control: bool, alt: bool, shift: bool) -> Self {
        Self {
            key: key.to_string(),
            control,
            alt,
            shift,
        }
    }

    pub fn matches(&self, keystroke: &gpui::Keystroke) -> bool {
        keystroke.key == self.key
            && keystroke.modifiers.control == self.control
            && keystroke.modifiers.alt == self.alt
            && keystroke.modifiers.shift == self.shift
            && !keystroke.modifiers.platform
            && !keystroke.modifiers.function
    }

    pub fn from_keystroke(keystroke: &gpui::Keystroke) -> Option<Self> {
        let key = keystroke.key.as_str();
        if matches!(
            key,
            "control" | "shift" | "alt" | "platform" | "function" | "super" | "meta" | "caps_lock"
        ) {
            return None;
        }
        Some(Self::new(
            key,
            keystroke.modifiers.control,
            keystroke.modifiers.alt,
            keystroke.modifiers.shift,
        ))
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.control {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        let key = match self.key.as_str() {
            "space" => "Space".to_string(),
            "enter" => "Enter".to_string(),
            "escape" => "Esc".to_string(),
            "tab" => "Tab".to_string(),
            "backspace" => "Backspace".to_string(),
            k if k.len() == 1 => k.to_uppercase(),
            k => {
                let mut chars = k.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        };
        parts.push(key);
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub toggle: Shortcut,
    pub reset: Shortcut,
    pub skip: Shortcut,
    pub preferences: Shortcut,
    pub close: Shortcut,
    pub quit: Shortcut,
    pub dev_mode: Shortcut,
    pub save_preferences: Shortcut,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            toggle: Shortcut::new("space", false, false, false),
            reset: Shortcut::new("r", false, false, false),
            skip: Shortcut::new("s", false, false, false),
            preferences: Shortcut::new(",", true, false, false),
            close: Shortcut::new("w", true, false, false),
            quit: Shortcut::new("q", true, false, false),
            dev_mode: Shortcut::new("d", true, false, false),
            save_preferences: Shortcut::new("s", true, false, false),
        }
    }
}

const SHORTCUT_LABELS: [&str; 8] = [
    "Start / Pause",
    "Reset timer",
    "Skip session",
    "Open Preferences",
    "Close window",
    "Quit",
    "Toggle Dev Mode",
    "Save Preferences",
];

impl Shortcuts {
    fn get(&self, index: usize) -> &Shortcut {
        match index {
            0 => &self.toggle,
            1 => &self.reset,
            2 => &self.skip,
            3 => &self.preferences,
            4 => &self.close,
            5 => &self.quit,
            6 => &self.dev_mode,
            7 => &self.save_preferences,
            _ => unreachable!(),
        }
    }

    fn set(&mut self, index: usize, shortcut: Shortcut) {
        match index {
            0 => self.toggle = shortcut,
            1 => self.reset = shortcut,
            2 => self.skip = shortcut,
            3 => self.preferences = shortcut,
            4 => self.close = shortcut,
            5 => self.quit = shortcut,
            6 => self.dev_mode = shortcut,
            7 => self.save_preferences = shortcut,
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub color_scheme: ColorScheme,
    pub minutes: [u8; 3],
    pub sessions_before_long_break: u8,
    pub chime: bool,
    pub chime_sound: ChimeSound,
    pub chime_volume: u8,
    pub notifications: bool,
    pub show_on_completion: bool,
    pub keep_running_in_background: bool,
    pub auto_transition: bool,
    pub persist_timer: bool,
    pub shortcuts: Shortcuts,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            color_scheme: ColorScheme::System,
            minutes: DEFAULT_MINUTES,
            sessions_before_long_break: DEFAULT_SESSIONS,
            chime: true,
            chime_sound: ChimeSound::Chime,
            chime_volume: DEFAULT_CHIME_VOLUME,
            notifications: false,
            show_on_completion: true,
            keep_running_in_background: false,
            auto_transition: false,
            persist_timer: false,
            shortcuts: Shortcuts::default(),
        }
    }
}

impl Preferences {
    fn path() -> io::Result<PathBuf> {
        dirs::config_dir()
            .map(|dir| dir.join("tomate/preferences.json"))
            .ok_or_else(|| io::Error::other("No configuration directory"))
    }

    fn read(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        let mut settings: Self = serde_json::from_slice(&bytes)?;
        for (value, default) in settings.minutes.iter_mut().zip(DEFAULT_MINUTES) {
            if !(1..=99).contains(value) {
                *value = default;
            }
        }
        if !(1..=12).contains(&settings.sessions_before_long_break) {
            settings.sessions_before_long_break = DEFAULT_SESSIONS;
        }
        if settings.chime_volume > 100 {
            settings.chime_volume = DEFAULT_CHIME_VOLUME;
        }
        Ok(settings)
    }

    pub fn save(&self) -> io::Result<()> {
        self.write(&Self::path()?)
    }

    pub fn try_load() -> io::Result<Self> {
        Self::read(&Self::path()?)
    }

    pub fn load() -> Self {
        Self::try_load().unwrap_or_else(|error| {
            eprintln!("Could not load preferences, using defaults: {error}");
            Self::default()
        })
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let dir = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing settings directory"))?;
        fs::create_dir_all(dir)?;
        let file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(file.as_file(), self)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

struct Tooltip {
    text: &'static str,
    theme: crate::theme::Palette,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(rgb(self.theme.header))
            .border_1()
            .border_color(rgb(self.theme.border))
            .shadow_md()
            .font_family("Noto Sans")
            .text_size(px(12.))
            .text_color(rgb(self.theme.text))
            .child(self.text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Shortcuts,
    Cli,
}

struct Editor {
    app: WeakEntity<Tomate>,
    draft: Preferences,
    focus: FocusHandle,
    tab: Tab,
    selected: usize,
    recording: Option<usize>,
    copied: Option<&'static str>,
    config_prefix: Option<&'static str>,
    failed: bool,
}

impl Tomate {
    pub fn apply_preferences(&mut self, prefs: Preferences, cx: &mut Context<Self>) {
        let restore =
            self.preferences.keep_running_in_background && !prefs.keep_running_in_background;
        self.preferences = prefs;
        self.timer.set_minutes(self.preferences.minutes);
        self.timer
            .set_sessions_before_long_break(self.preferences.sessions_before_long_break);
        if self.preferences.persist_timer {
            if let Err(error) = self.timer.save(std::time::Instant::now()) {
                eprintln!("Could not save timer state: {error}");
            }
        } else if let Err(error) = crate::countdown::Countdown::clear_saved() {
            eprintln!("Could not clear saved timer state: {error}");
        }
        if self.preferences.auto_transition && self.timer.complete() {
            self.act(crate::countdown::Action::Confirm, cx);
        } else {
            self.sync_tray();
        }
        if restore {
            self.return_to_background = false;
            if self.main_window.is_none() {
                self.show_timer(cx);
            }
        }
        cx.notify();
    }

    pub fn patch_editor(&self, patch: &crate::cli::Patch, cx: &mut Context<Self>) {
        if let Some(handle) = cx.windows().iter().find_map(|h| h.downcast::<Editor>()) {
            let _ = handle.update(cx, |editor, _, cx| {
                patch.apply(&mut editor.draft);
                cx.notify();
            });
        }
    }

    pub fn open_preferences(&self, cx: &mut Context<Self>) {
        if let Some(handle) = cx.windows().iter().find_map(|h| h.downcast::<Editor>()) {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
            return;
        }
        let app = cx.weak_entity();
        let draft = self.preferences.clone();
        let dimensions = size(px(410.), px(640.));
        let options = crate::window_frame::options(cx, dimensions, dimensions);
        let task = cx.open_window(options, move |window, cx| {
            window.set_window_title("Tomate Preferences");
            cx.new(|cx| {
                cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                    .detach();
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                Editor {
                    app,
                    draft,
                    focus,
                    tab: Tab::General,
                    selected: 0,
                    recording: None,
                    copied: None,
                    config_prefix: None,
                    failed: false,
                }
            })
        });
        cx.spawn(async move |_, _| {
            if let Err(error) = task.await {
                eprintln!("Could not open preferences: {error}");
            }
        })
        .detach();
    }
}

impl Editor {
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = self.draft.save() {
            eprintln!("Could not save preferences: {error}");
            self.failed = true;
            cx.notify();
            return;
        }
        let _ = self.app.update(cx, |app, cx| {
            app.apply_preferences(self.draft.clone(), cx);
        });
        window.remove_window();
    }

    fn change(&mut self, row: usize, delta: i8, cx: &mut Context<Self>) {
        self.selected = row;
        match row {
            0..=2 => {
                let value = &mut self.draft.minutes[row];
                *value = value.saturating_add_signed(delta).clamp(1, 99);
            }
            3 => {
                let value = &mut self.draft.sessions_before_long_break;
                *value = value.saturating_add_signed(delta).clamp(1, 12);
            }
            4 => self.draft.notifications = !self.draft.notifications,
            5 => self.draft.show_on_completion = !self.draft.show_on_completion,
            6 => self.draft.keep_running_in_background = !self.draft.keep_running_in_background,
            7 => self.draft.auto_transition = !self.draft.auto_transition,
            8 => self.draft.persist_timer = !self.draft.persist_timer,
            9 => self.draft.chime = !self.draft.chime,
            10 => {
                let value = &mut self.draft.chime_volume;
                *value = value.saturating_add_signed(delta).min(100);
            }
            _ => unreachable!(),
        }
        cx.notify();
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.draft.color_scheme.palette(window.appearance());
        let frame = crate::window_frame::WindowFrame::new(window, theme);
        let row = |i: usize| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(46.))
                .px(px(12.))
                .rounded(px(9.))
                .when(self.selected == i, |d| d.bg(rgb(theme.selected)))
        };
        let group = || {
            div()
                .bg(rgb(theme.surface))
                .rounded(px(12.))
                .p(px(4.))
                .border_1()
                .border_color(rgb(theme.border))
        };
        let button = |label: &'static str| {
            div()
                .id(label)
                .role(Role::Button)
                .aria_label(label)
                .rounded_full()
                .px(px(16.))
                .h(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .child(label)
        };
        let defaults = Preferences::default();
        let durations_default = self.draft.minutes == defaults.minutes
            && self.draft.sessions_before_long_break == defaults.sessions_before_long_break;
        let behavior_default = self.draft.notifications == defaults.notifications
            && self.draft.show_on_completion == defaults.show_on_completion
            && self.draft.keep_running_in_background == defaults.keep_running_in_background
            && self.draft.auto_transition == defaults.auto_transition
            && self.draft.persist_timer == defaults.persist_timer;
        let chime_default = self.draft.chime == defaults.chime
            && self.draft.chime_sound == defaults.chime_sound
            && self.draft.chime_volume == defaults.chime_volume;
        let appearance_default = self.draft.color_scheme == defaults.color_scheme;
        let section_header = |id: &'static str,
                              title: &'static str,
                              tooltip: &'static str,
                              is_default: bool,
                              reset: fn(&mut Preferences)| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .id(id)
                        .role(Role::Button)
                        .aria_label(tooltip)
                        .tooltip(move |_, cx| {
                            cx.new(move |_| Tooltip {
                                text: tooltip,
                                theme,
                            })
                            .into()
                        })
                        .size(px(24.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_default, |d| d.opacity(0.35))
                        .when(!is_default, |d| {
                            d.cursor_pointer()
                                .hover(move |d| d.bg(rgb(theme.hover)))
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    reset(&mut editor.draft);
                                    cx.notify();
                                }))
                        })
                        .child(
                            svg()
                                .data(RESET_ICON.as_bytes())
                                .text_color(rgb(theme.text))
                                .size(px(14.)),
                        ),
                )
        };
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .font_family("Noto Sans")
            .text_size(px(14.))
            .text_color(rgb(theme.text))
            .id("preferences")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|editor, e: &gpui::KeyDownEvent, window, cx| {
                if let Some(index) = editor.recording {
                    if e.is_held {
                        return;
                    }
                    if e.keystroke.key == "escape" && e.keystroke.modifiers == gpui::Modifiers::none()
                    {
                        editor.recording = None;
                        cx.notify();
                        return;
                    }
                    if let Some(shortcut) = Shortcut::from_keystroke(&e.keystroke) {
                        editor.draft.shortcuts.set(index, shortcut);
                        editor.recording = None;
                        cx.notify();
                    }
                    return;
                }
                if !e.is_held && editor.draft.shortcuts.save_preferences.matches(&e.keystroke) {
                    editor.save(window, cx);
                    return;
                }
                if editor.tab != Tab::General {
                    match e.keystroke.key.as_str() {
                        "escape" => window.remove_window(),
                        "enter" if !e.is_held => editor.save(window, cx),
                        _ => {}
                    }
                    return;
                }
                let i = editor.selected;
                match e.keystroke.key.as_str() {
                    "escape" => window.remove_window(),
                    "enter" if !e.is_held => editor.save(window, cx),
                    "up" => editor.selected = (i + 11) % 12,
                    "down" | "tab" => editor.selected = (i + 1) % 12,
                    "left" | "right" | "space" if i == 11 && !e.is_held => {
                        let options = ColorScheme::OPTIONS;
                        let index = options
                            .iter()
                            .position(|(scheme, _)| *scheme == editor.draft.color_scheme)
                            .unwrap();
                        let offset = if e.keystroke.key == "left" { 2 } else { 1 };
                        editor.draft.color_scheme = options[(index + offset) % options.len()].0;
                    }
                    "left" if i < 4 => editor.change(i, -1, cx),
                    "right" if i < 4 => editor.change(i, 1, cx),
                    "left" if i == 10 => editor.change(10, -10, cx),
                    "right" if i == 10 => editor.change(10, 10, cx),
                    "space" if (4..=9).contains(&i) && !e.is_held => editor.change(i, 0, cx),
                    _ => return,
                }
                cx.notify();
            }))
            .child(
                frame
                    .header(px(54.))
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .justify_center()
                            .items_center()
                            .font_weight(FontWeight::BOLD)
                            .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                            .child("Preferences"),
                    )
                    .child(
                        button("Cancel")
                            .absolute()
                            .left(px(10.))
                            .top(px(10.))
                            .bg(rgb(theme.control))
                            .hover(move |d| d.bg(rgb(theme.hover)))
                            .on_click(|_, w, _| w.remove_window()),
                    )
                    .child(
                        button("Save")
                            .absolute()
                            .right(px(10.))
                            .top(px(10.))
                            .bg(rgb(theme.accent))
                            .hover(move |d| d.bg(rgb(theme.accent_hover)))
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|editor, _, w, cx| editor.save(w, cx))),
                    ),
            )
            .child(
                div()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(10.))
                    .child(
                        group()
                            .flex()
                            .gap(px(4.))
                            .children(
                                [
                                    (Tab::General, "General"),
                                    (Tab::Shortcuts, "Shortcuts"),
                                    (Tab::Cli, "CLI"),
                                ]
                                .map(|(tab, label)| {
                                    let active = self.tab == tab;
                                    div()
                                        .id(label)
                                        .role(Role::Tab)
                                        .aria_label(label)
                                        .aria_toggled(active.into())
                                        .flex()
                                        .flex_1()
                                        .items_center()
                                        .justify_center()
                                        .h(px(34.))
                                        .rounded(px(8.))
                                        .cursor_pointer()
                                        .when(active, |d| {
                                            d.bg(rgb(theme.selected))
                                                .text_color(rgb(theme.highlight))
                                                .font_weight(FontWeight::SEMIBOLD)
                                        })
                                        .when(!active, |d| d.hover(move |d| d.bg(rgb(theme.hover))))
                                        .on_click(cx.listener(move |editor, _, _, cx| {
                                            editor.tab = tab;
                                            editor.recording = None;
                                            editor.copied = None;
                                            editor.config_prefix = None;
                                            cx.notify();
                                        }))
                                        .child(label)
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("preferences-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .when(self.tab == Tab::General, |body| {
                        body.child(section_header(
                            "reset-durations",
                            "Timer durations",
                            "Reset timer durations",
                            durations_default,
                            |prefs| {
                                prefs.minutes = DEFAULT_MINUTES;
                                prefs.sessions_before_long_break = DEFAULT_SESSIONS;
                            },
                        ))
                    .child(
                        group()
                            .children(MODES.into_iter().enumerate().map(|(i, label)| {
                                let step = |delta: i8, symbol: &'static str| {
                                    div()
                                        .id((symbol, i))
                                        .role(Role::Button)
                                        .aria_label(format!("{label} {symbol}"))
                                        .size(px(30.))
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(18.))
                                        .bg(rgb(theme.control))
                                        .hover(move |d| d.bg(rgb(theme.hover)))
                                        .on_click(cx.listener(move |editor, _, _, cx| {
                                            editor.change(i, delta, cx)
                                        }))
                                        .child(symbol)
                                };
                                row(i).child(label).child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(step(-1, "−"))
                                        .child(
                                            div()
                                                .w(px(72.))
                                                .text_center()
                                                .child(format!("{} min", self.draft.minutes[i])),
                                        )
                                        .child(step(1, "+")),
                                )
                            }))
                            .child({
                                let label = "Sessions before long break";
                                let step = |delta: i8, symbol: &'static str| {
                                    div()
                                        .id((symbol, 3usize))
                                        .role(Role::Button)
                                        .aria_label(format!("{label} {symbol}"))
                                        .size(px(30.))
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(18.))
                                        .bg(rgb(theme.control))
                                        .hover(move |d| d.bg(rgb(theme.hover)))
                                        .on_click(cx.listener(move |editor, _, _, cx| {
                                            editor.change(3, delta, cx)
                                        }))
                                        .child(symbol)
                                };
                                row(3).child(label).child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(step(-1, "−"))
                                        .child(
                                            div().w(px(72.)).text_center().child(format!(
                                                "{}",
                                                self.draft.sessions_before_long_break
                                            )),
                                        )
                                        .child(step(1, "+")),
                                )
                            }),
                    )
                    .child(
                        section_header(
                            "reset-behavior",
                            "Behavior",
                            "Reset behavior",
                            behavior_default,
                            |prefs| {
                                let d = Preferences::default();
                                prefs.notifications = d.notifications;
                                prefs.show_on_completion = d.show_on_completion;
                                prefs.keep_running_in_background = d.keep_running_in_background;
                                prefs.auto_transition = d.auto_transition;
                                prefs.persist_timer = d.persist_timer;
                            },
                        )
                        .mt(px(4.)),
                    )
                    .child(
                        group().children(
                            [
                                ("Desktop notifications", self.draft.notifications),
                                ("Show timer on completion", self.draft.show_on_completion),
                                (
                                    "Keep running in background",
                                    self.draft.keep_running_in_background,
                                ),
                                (
                                    "Automatically start next session",
                                    self.draft.auto_transition,
                                ),
                                (
                                    "Persist timer across restarts",
                                    self.draft.persist_timer,
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (label, on))| {
                                row(i + 4)
                                    .id(label)
                                    .role(Role::Switch)
                                    .aria_label(label)
                                    .aria_toggled(on.into())
                                    .on_click(cx.listener(move |editor, _, _, cx| {
                                        editor.change(i + 4, 0, cx)
                                    }))
                                    .child(label)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .when(i == 0, |d| {
                                                d.child(
                                                    div()
                                                        .id("test-notification")
                                                        .occlude()
                                                        .role(Role::Button)
                                                        .aria_label("Test notification")
                                                        .tooltip(move |_, cx| {
                                                            cx.new(move |_| Tooltip {
                                                                text: "Test notification",
                                                                theme,
                                                            })
                                                            .into()
                                                        })
                                                        .size(px(28.))
                                                        .rounded_full()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .bg(rgb(theme.control))
                                                        .hover(move |d| d.bg(rgb(theme.hover)))
                                                        .on_click(|_, _, cx| {
                                                            cx.stop_propagation();
                                                            crate::notification::spawn(
                                                                "Tomate test notification".into(),
                                                                "This is how Tomate will notify you when a session ends.".into(),
                                                            );
                                                        })
                                                        .child(
                                                            svg()
                                                                .data(PLAY_ICON.as_bytes())
                                                                .text_color(rgb(theme.text))
                                                                .size(px(13.)),
                                                        ),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .w(px(42.))
                                                    .h(px(24.))
                                                    .p(px(3.))
                                                    .rounded_full()
                                                    .bg(rgb(theme.switch_off))
                                                    .when(on, |d| {
                                                        d.justify_end().bg(rgb(theme.accent))
                                                    })
                                                    .child(
                                                        div()
                                                            .rounded_full()
                                                            .size(px(18.))
                                                            .bg(rgb(0xffffff)),
                                                    ),
                                            ),
                                    )
                            }),
                        ),
                    )
                    .child(
                        section_header(
                            "reset-chime",
                            "Chime",
                            "Reset chime",
                            chime_default,
                            |prefs| {
                                let d = Preferences::default();
                                prefs.chime = d.chime;
                                prefs.chime_sound = d.chime_sound;
                                prefs.chime_volume = d.chime_volume;
                            },
                        )
                        .mt(px(4.)),
                    )
                    .child(
                        group()
                            .child(
                                row(9)
                                    .id("Play a chime")
                                    .role(Role::Switch)
                                    .aria_label("Play a chime")
                                    .aria_toggled(self.draft.chime.into())
                                    .on_click(cx.listener(|editor, _, _, cx| {
                                        editor.change(9, 0, cx)
                                    }))
                                    .child("Play a chime")
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(
                                                div()
                                                    .id("test-chime")
                                                    .occlude()
                                                    .role(Role::Button)
                                                    .aria_label("Test chime")
                                                    .tooltip(move |_, cx| {
                                                        cx.new(move |_| Tooltip {
                                                            text: "Test chime",
                                                            theme,
                                                        })
                                                        .into()
                                                    })
                                                    .size(px(28.))
                                                    .rounded_full()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .bg(rgb(theme.control))
                                                    .hover(move |d| d.bg(rgb(theme.hover)))
                                                    .on_click(cx.listener(
                                                        |editor, _, _, cx| {
                                                            cx.stop_propagation();
                                                            let sound = editor.draft.chime_sound;
                                                            let volume = editor.draft.chime_volume;
                                                            cx.background_executor()
                                                                .spawn(async move {
                                                                    if let Err(error) =
                                                                        crate::chime::play(
                                                                            sound, volume,
                                                                        )
                                                                    {
                                                                        eprintln!(
                                                                            "Could not play completion chime: {error}"
                                                                        );
                                                                    }
                                                                })
                                                                .detach();
                                                        },
                                                    ))
                                                    .child(
                                                        svg()
                                                            .data(PLAY_ICON.as_bytes())
                                                            .text_color(rgb(theme.text))
                                                            .size(px(13.)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .w(px(42.))
                                                    .h(px(24.))
                                                    .p(px(3.))
                                                    .rounded_full()
                                                    .bg(rgb(theme.switch_off))
                                                    .when(self.draft.chime, |d| {
                                                        d.justify_end().bg(rgb(theme.accent))
                                                    })
                                                    .child(
                                                        div()
                                                            .rounded_full()
                                                            .size(px(18.))
                                                            .bg(rgb(0xffffff)),
                                                    ),
                                            ),
                                    ),
                            )
                            .child({
                                let step = |delta: i8, symbol: &'static str| {
                                    div()
                                        .id((symbol, 10usize))
                                        .role(Role::Button)
                                        .aria_label(format!("Volume {symbol}"))
                                        .size(px(30.))
                                        .rounded_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(18.))
                                        .bg(rgb(theme.control))
                                        .hover(move |d| d.bg(rgb(theme.hover)))
                                        .on_click(cx.listener(move |editor, _, _, cx| {
                                            editor.change(10, delta, cx);
                                            let sound = editor.draft.chime_sound;
                                            let volume = editor.draft.chime_volume;
                                            cx.background_executor()
                                                .spawn(async move {
                                                    if let Err(error) =
                                                        crate::chime::play(sound, volume)
                                                    {
                                                        eprintln!(
                                                            "Could not play completion chime: {error}"
                                                        );
                                                    }
                                                })
                                                .detach();
                                        }))
                                        .child(symbol)
                                };
                                row(10).child("Volume").child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(step(-10, "−"))
                                        .child(
                                            div()
                                                .w(px(72.))
                                                .text_center()
                                                .child(format!("{}%", self.draft.chime_volume)),
                                        )
                                        .child(step(10, "+")),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.))
                                    .mt(px(6.))
                                    .px(px(4.))
                                    .pb(px(4.))
                                    .children(ChimeSound::OPTIONS.map(|(sound, label)| {
                                        let active = self.draft.chime_sound == sound;
                                        div()
                                            .id(("chime-sound", sound as usize))
                                            .role(Role::RadioButton)
                                            .aria_label(label)
                                            .aria_toggled(active.into())
                                            .flex()
                                            .flex_1()
                                            .items_center()
                                            .justify_center()
                                            .h(px(32.))
                                            .rounded(px(7.))
                                            .text_size(px(12.))
                                            .cursor_pointer()
                                            .when(active, |d| {
                                                d.bg(rgb(theme.selected))
                                                    .text_color(rgb(theme.highlight))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                            })
                                            .when(!active, |d| {
                                                d.hover(move |d| d.bg(rgb(theme.hover)))
                                            })
                                            .on_click(cx.listener(move |editor, _, _, cx| {
                                                editor.draft.chime_sound = sound;
                                                let volume = editor.draft.chime_volume;
                                                cx.notify();
                                                cx.background_executor()
                                                    .spawn(async move {
                                                        if let Err(error) =
                                                            crate::chime::play(sound, volume)
                                                        {
                                                            eprintln!(
                                                                "Could not play completion chime: {error}"
                                                            );
                                                        }
                                                    })
                                                    .detach();
                                            }))
                                            .child(label)
                                    })),
                            ),
                    )
                    .child(
                        section_header(
                            "reset-appearance",
                            "Appearance",
                            "Reset appearance",
                            appearance_default,
                            |prefs| prefs.color_scheme = Preferences::default().color_scheme,
                        )
                        .mt(px(4.)),
                    )
                    .child(
                        group()
                            .flex()
                            .gap(px(4.))
                            .when(self.selected == 11, |d| d.border_color(rgb(theme.highlight)))
                            .children(ColorScheme::OPTIONS.map(|(scheme, label)| {
                                let active = self.draft.color_scheme == scheme;
                                div()
                                    .id(label)
                                    .role(Role::RadioButton)
                                    .aria_label(label)
                                    .aria_toggled(active.into())
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .justify_center()
                                    .h(px(36.))
                                    .rounded(px(8.))
                                    .when(active, |d| {
                                        d.bg(rgb(theme.selected))
                                            .text_color(rgb(theme.highlight))
                                            .font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .when(!active, |d| d.hover(move |d| d.bg(rgb(theme.hover))))
                                    .on_click(cx.listener(move |editor, _, _, cx| {
                                        editor.selected = 11;
                                        editor.draft.color_scheme = scheme;
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    )
                    })
                    .when(self.tab == Tab::Shortcuts, |body| {
                        let shortcuts_default = self.draft.shortcuts == defaults.shortcuts;
                        body.child(section_header(
                            "reset-shortcuts",
                            "Keyboard shortcuts",
                            "Reset keyboard shortcuts",
                            shortcuts_default,
                            |prefs| prefs.shortcuts = Shortcuts::default(),
                        ))
                        .child(group().children(SHORTCUT_LABELS.into_iter().enumerate().map(
                            |(i, label)| {
                                let recording = self.recording == Some(i);
                                let badge = if recording {
                                    "Press keys...".to_string()
                                } else {
                                    self.draft.shortcuts.get(i).display()
                                };
                                div()
                                    .id(("shortcut", i))
                                    .role(Role::Button)
                                    .aria_label(format!("{label}: {badge}"))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .h(px(46.))
                                    .px(px(12.))
                                    .rounded(px(9.))
                                    .cursor_pointer()
                                    .when(recording, |d| d.bg(rgb(theme.selected)))
                                    .when(!recording, |d| d.hover(move |d| d.bg(rgb(theme.hover))))
                                    .on_click(cx.listener(move |editor, _, _, cx| {
                                        editor.recording = if editor.recording == Some(i) {
                                            None
                                        } else {
                                            Some(i)
                                        };
                                        cx.notify();
                                    }))
                                    .child(label)
                                    .child(
                                        div()
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .when(recording, |d| {
                                                d.bg(rgb(theme.accent)).text_color(rgb(0xffffff))
                                            })
                                            .when(!recording, |d| {
                                                d.bg(rgb(theme.control))
                                                    .text_color(rgb(theme.text))
                                            })
                                            .child(badge),
                                    )
                            },
                        )))
                    })
                    .when(self.tab == Tab::Cli, |body| {
                        let copied = self.copied;
                        let cli_row = |id: &'static str,
                                       display: &'static str,
                                       desc: &'static str,
                                       on_copy: fn(&mut Editor) -> String| {
                            let is_copied = copied == Some(id);
                            div()
                                .id(id)
                                .role(Role::Button)
                                .aria_label(format!("Copy {display}"))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .min_h(px(36.))
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(move |d| d.bg(rgb(theme.hover)))
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    let text = on_copy(editor);
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                    editor.copied = Some(id);
                                    cx.notify();
                                    let wait = cx
                                        .background_executor()
                                        .timer(std::time::Duration::from_millis(1500));
                                    cx.spawn(async move |this, cx| {
                                        wait.await;
                                        let _ = this.update(cx, |editor, cx| {
                                            if editor.copied == Some(id) {
                                                editor.copied = None;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .detach();
                                }))
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(rgb(theme.control))
                                        .font_family("monospace")
                                        .text_size(px(12.))
                                        .flex_shrink_0()
                                        .child(display),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(if is_copied {
                                            theme.highlight
                                        } else {
                                            theme.muted
                                        }))
                                        .text_right()
                                        .child(if is_copied { "Copied!" } else { desc }),
                                )
                        };
                        let cmd_row = |cmd: &'static str, desc: &'static str| {
                            let is_copied = copied == Some(cmd);
                            div()
                                .id(cmd)
                                .role(Role::Button)
                                .aria_label(format!("Copy {cmd}"))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .min_h(px(36.))
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(move |d| d.bg(rgb(theme.hover)))
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    editor.config_prefix = None;
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        cmd.to_string(),
                                    ));
                                    editor.copied = Some(cmd);
                                    cx.notify();
                                    let wait = cx
                                        .background_executor()
                                        .timer(std::time::Duration::from_millis(1500));
                                    cx.spawn(async move |this, cx| {
                                        wait.await;
                                        let _ = this.update(cx, |editor, cx| {
                                            if editor.copied == Some(cmd) {
                                                editor.copied = None;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .detach();
                                }))
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(rgb(theme.control))
                                        .font_family("monospace")
                                        .text_size(px(12.))
                                        .flex_shrink_0()
                                        .child(cmd),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(if is_copied {
                                            theme.highlight
                                        } else {
                                            theme.muted
                                        }))
                                        .text_right()
                                        .child(if is_copied { "Copied!" } else { desc }),
                                )
                        };
                        let flag_row = |display: &'static str,
                                        flag: &'static str,
                                        desc: &'static str| {
                            let is_copied = copied == Some(flag);
                            div()
                                .id(flag)
                                .role(Role::Button)
                                .aria_label(format!("Copy {flag}"))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .min_h(px(36.))
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(move |d| d.bg(rgb(theme.hover)))
                                .on_click(cx.listener(move |editor, _, _, cx| {
                                    let text = match editor.config_prefix {
                                        Some(prefix) => format!("{prefix} {flag}"),
                                        None => flag.to_string(),
                                    };
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                    editor.copied = Some(flag);
                                    cx.notify();
                                    let wait = cx
                                        .background_executor()
                                        .timer(std::time::Duration::from_millis(1500));
                                    cx.spawn(async move |this, cx| {
                                        wait.await;
                                        let _ = this.update(cx, |editor, cx| {
                                            if editor.copied == Some(flag) {
                                                editor.copied = None;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .detach();
                                }))
                                .child(
                                    div()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(rgb(theme.control))
                                        .font_family("monospace")
                                        .text_size(px(12.))
                                        .flex_shrink_0()
                                        .child(display),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(if is_copied {
                                            theme.highlight
                                        } else {
                                            theme.muted
                                        }))
                                        .text_right()
                                        .child(if is_copied { "Copied!" } else { desc }),
                                )
                        };
                        body.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Timer commands"),
                                )
                                .child(group().children([
                                    cmd_row("tomate start", "Start or resume"),
                                    cmd_row("tomate pause", "Pause running timer"),
                                    cmd_row("tomate toggle", "Start, pause, or resume"),
                                    cmd_row("tomate reset", "Reset current session"),
                                    cmd_row("tomate skip", "Start next session"),
                                ]))
                                .child(
                                    div()
                                        .mt(px(4.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Window & app"),
                                )
                                .child(group().children([
                                    cmd_row("tomate -h", "Show CLI help and examples"),
                                    cmd_row("tomate -b", "Launch in background"),
                                    cmd_row("tomate show", "Show timer window"),
                                    cmd_row("tomate hide", "Hide without quitting"),
                                    cmd_row("tomate preferences", "Open Preferences"),
                                    cmd_row("tomate dev on|off", "Toggle developer controls"),
                                    cmd_row("tomate quit", "Exit Tomate"),
                                ]))
                                .child(
                                    div()
                                        .mt(px(4.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Configuration"),
                                )
                                .child(group().children([
                                    cli_row(
                                        "tomate config get",
                                        "tomate config get",
                                        "Print preferences JSON",
                                        |editor| {
                                            editor.config_prefix = Some("tomate config get");
                                            "tomate config get".to_string()
                                        },
                                    ),
                                    cli_row(
                                        "tomate config set",
                                        "tomate config set",
                                        "Update saved settings",
                                        |editor| {
                                            editor.config_prefix = Some("tomate config set");
                                            "tomate config set".to_string()
                                        },
                                    ),
                                ]))
                                .child(group().children([
                                    flag_row("--focus 25", "--focus", "Focus minutes (1–99)"),
                                    flag_row(
                                        "--short-break 5",
                                        "--short-break",
                                        "Short break (1–99)",
                                    ),
                                    flag_row(
                                        "--long-break 15",
                                        "--long-break",
                                        "Long break (1–99)",
                                    ),
                                    flag_row(
                                        "--sessions 4",
                                        "--sessions",
                                        "Sessions before long break (1–12)",
                                    ),
                                    flag_row("--chime true", "--chime", "Completion chime"),
                                    flag_row(
                                        "--chime-sound chime",
                                        "--chime-sound",
                                        "chime | bell | digital | soft",
                                    ),
                                    flag_row(
                                        "--chime-volume 100",
                                        "--chime-volume",
                                        "Chime volume (0–100)",
                                    ),
                                    flag_row(
                                        "--notifications true",
                                        "--notifications",
                                        "Desktop notifications",
                                    ),
                                    flag_row(
                                        "--show-on-completion true",
                                        "--show-on-completion",
                                        "Show on completion",
                                    ),
                                    flag_row(
                                        "--background true",
                                        "--background",
                                        "Keep in background",
                                    ),
                                    flag_row(
                                        "--auto-transition true",
                                        "--auto-transition",
                                        "Auto-start next",
                                    ),
                                    flag_row(
                                        "--persist-timer true",
                                        "--persist-timer",
                                        "Persist on restart",
                                    ),
                                    flag_row(
                                        "--color-scheme system",
                                        "--color-scheme",
                                        "light | dark | system",
                                    ),
                                ])),
                        )
                    })
                    .when(self.tab != Tab::Cli, |body| {
                        let is_default = self.draft == Preferences::default();
                        body.child(
                            div()
                                .mt(px(4.))
                                .id("reset-defaults")
                                .role(Role::Button)
                                .aria_label("Reset to defaults")
                                .h(px(38.))
                                .flex_shrink_0()
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(rgb(theme.control))
                                .when(is_default, |d| d.opacity(0.5))
                                .when(!is_default, |d| {
                                    d.cursor_pointer()
                                        .hover(move |d| d.bg(rgb(theme.hover)))
                                        .on_click(cx.listener(|editor, _, _, cx| {
                                            editor.draft = Preferences::default();
                                            cx.notify();
                                        }))
                                })
                                .child("Reset to defaults"),
                        )
                    }),
                    )
                    .when(self.failed, |d| {
                        d.child(
                            div()
                                .text_color(rgb(theme.error))
                                .child("Could not save. Check folder permissions."),
                        )
                    }),
            );
        frame.wrap(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_survive_initial_save_and_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tomate/preferences.json");
        assert_eq!(Preferences::read(&path).unwrap(), Preferences::default());
        Preferences::default().write(&path).unwrap();
        let changed = Preferences {
            color_scheme: ColorScheme::Dark,
            minutes: [1, 99, 17],
            sessions_before_long_break: 6,
            chime: false,
            chime_sound: ChimeSound::Bell,
            chime_volume: 60,
            notifications: true,
            show_on_completion: false,
            keep_running_in_background: true,
            auto_transition: true,
            persist_timer: true,
            shortcuts: Shortcuts {
                toggle: Shortcut::new("p", true, false, false),
                ..Shortcuts::default()
            },
        };
        changed.write(&path).unwrap();
        assert_eq!(Preferences::read(&path).unwrap(), changed);
    }

    #[test]
    fn invalid_minutes_fall_back_individually_and_missing_fields_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        fs::write(&path, r#"{"minutes":[0,12,100],"chime":false}"#).unwrap();
        let settings = Preferences::read(&path).unwrap();
        assert_eq!(settings.minutes, [25, 12, 15]);
        assert_eq!(settings.color_scheme, ColorScheme::System);
        assert!(!settings.chime);
        assert!(settings.show_on_completion);
        fs::write(&path, "broken").unwrap();
        assert!(Preferences::read(&path).is_err());
    }
}

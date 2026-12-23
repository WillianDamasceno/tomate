use crate::Tomate;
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
const MODES: [&str; 3] = ["Focus", "Short break", "Long break"];
const PLAY_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;
const RESET_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 4V10H9 M3 10A9 9 0 1 1 4 17" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub color_scheme: ColorScheme,
    pub minutes: [u8; 3],
    pub chime: bool,
    pub notifications: bool,
    pub show_on_completion: bool,
    pub keep_running_in_background: bool,
    pub auto_transition: bool,
    pub persist_timer: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            color_scheme: ColorScheme::System,
            minutes: DEFAULT_MINUTES,
            chime: true,
            notifications: false,
            show_on_completion: true,
            keep_running_in_background: false,
            auto_transition: false,
            persist_timer: false,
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
    theme: &'static crate::theme::Palette,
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

struct Editor {
    app: WeakEntity<Tomate>,
    draft: Preferences,
    focus: FocusHandle,
    selected: usize,
    failed: bool,
}

impl Tomate {
    pub fn apply_preferences(&mut self, prefs: Preferences, cx: &mut Context<Self>) {
        let restore =
            self.preferences.keep_running_in_background && !prefs.keep_running_in_background;
        self.preferences = prefs;
        self.timer.set_minutes(prefs.minutes);
        if prefs.persist_timer {
            if let Err(error) = self.timer.save(std::time::Instant::now()) {
                eprintln!("Could not save timer state: {error}");
            }
        } else if let Err(error) = crate::countdown::Countdown::clear_saved() {
            eprintln!("Could not clear saved timer state: {error}");
        }
        if prefs.auto_transition && self.timer.complete() {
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
        let draft = self.preferences;
        let dimensions = size(px(410.), px(774.));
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
                    selected: 0,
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
            app.apply_preferences(self.draft, cx);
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
            3 => self.draft.chime = !self.draft.chime,
            4 => self.draft.notifications = !self.draft.notifications,
            5 => self.draft.show_on_completion = !self.draft.show_on_completion,
            6 => self.draft.keep_running_in_background = !self.draft.keep_running_in_background,
            7 => self.draft.auto_transition = !self.draft.auto_transition,
            8 => self.draft.persist_timer = !self.draft.persist_timer,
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
        let durations_default = self.draft.minutes == defaults.minutes;
        let behavior_default = self.draft.chime == defaults.chime
            && self.draft.notifications == defaults.notifications
            && self.draft.show_on_completion == defaults.show_on_completion
            && self.draft.keep_running_in_background == defaults.keep_running_in_background
            && self.draft.auto_transition == defaults.auto_transition
            && self.draft.persist_timer == defaults.persist_timer;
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
            .font_family("Noto Sans")
            .text_size(px(14.))
            .text_color(rgb(theme.text))
            .id("preferences")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|editor, e: &gpui::KeyDownEvent, window, cx| {
                if !e.is_held
                    && e.keystroke.modifiers == gpui::Modifiers::control()
                    && e.keystroke.key == "s"
                {
                    editor.save(window, cx);
                    return;
                }
                let i = editor.selected;
                match e.keystroke.key.as_str() {
                    "escape" => window.remove_window(),
                    "enter" if !e.is_held => editor.save(window, cx),
                    "up" => editor.selected = (i + 9) % 10,
                    "down" | "tab" => editor.selected = (i + 1) % 10,
                    "left" | "right" | "space" if i == 9 && !e.is_held => {
                        let options = ColorScheme::OPTIONS;
                        let index = options
                            .iter()
                            .position(|(scheme, _)| *scheme == editor.draft.color_scheme)
                            .unwrap();
                        let offset = if e.keystroke.key == "left" { 2 } else { 1 };
                        editor.draft.color_scheme = options[(index + offset) % options.len()].0;
                    }
                    "left" if i < 3 => editor.change(i, -1, cx),
                    "right" if i < 3 => editor.change(i, 1, cx),
                    "space" if (3..=8).contains(&i) && !e.is_held => editor.change(i, 0, cx),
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
                    .gap(px(10.))
                    .child(section_header(
                        "reset-durations",
                        "Timer durations",
                        "Reset timer durations",
                        durations_default,
                        |prefs| prefs.minutes = DEFAULT_MINUTES,
                    ))
                    .child(
                        group().children(MODES.into_iter().enumerate().map(|(i, label)| {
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
                        })),
                    )
                    .child(
                        section_header(
                            "reset-behavior",
                            "Behavior",
                            "Reset behavior",
                            behavior_default,
                            |prefs| {
                                let d = Preferences::default();
                                prefs.chime = d.chime;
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
                                ("Play a chime", self.draft.chime),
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
                                row(i + 3)
                                    .id(label)
                                    .role(Role::Switch)
                                    .aria_label(label)
                                    .aria_toggled(on.into())
                                    .on_click(cx.listener(move |editor, _, _, cx| {
                                        editor.change(i + 3, 0, cx)
                                    }))
                                    .child(label)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .when(i == 0 || i == 1, |d| {
                                                let (id, label) = if i == 0 {
                                                    ("test-chime", "Test chime")
                                                } else {
                                                    ("test-notification", "Test notification")
                                                };
                                                d.child(
                                                    div()
                                                        .id(id)
                                                        .occlude()
                                                        .role(Role::Button)
                                                        .aria_label(label)
                                                        .tooltip(move |_, cx| {
                                                            cx.new(move |_| Tooltip {
                                                                text: label,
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
                                                        .on_click(move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            if i == 0 {
                                                                cx.background_executor()
                                                                    .spawn(async {
                                                                        if let Err(error) =
                                                                            crate::chime::play()
                                                                        {
                                                                            eprintln!(
                                                                                "Could not play completion chime: {error}"
                                                                            );
                                                                        }
                                                                    })
                                                                    .detach();
                                                            } else {
                                                                crate::notification::spawn(
                                                                    "Tomate test notification".into(),
                                                                    "This is how Tomate will notify you when a session ends.".into(),
                                                                );
                                                            }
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
                            .when(self.selected == 9, |d| d.border_color(rgb(theme.highlight)))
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
                                        editor.selected = 9;
                                        editor.draft.color_scheme = scheme;
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    )
                    .child({
                        let is_default = self.draft == Preferences::default();
                        div()
                            .mt(px(4.))
                            .id("reset-defaults")
                            .role(Role::Button)
                            .aria_label("Reset to defaults")
                            .h(px(38.))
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
                            .child("Reset to defaults")
                    })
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
            chime: false,
            notifications: true,
            show_on_completion: false,
            keep_running_in_background: true,
            auto_transition: true,
            persist_timer: true,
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

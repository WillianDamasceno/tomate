mod chime;
mod cli;
mod instance;
use clap::Parser;
mod countdown;
mod menu;
mod notification;
mod preferences;
mod theme;
mod timer;
mod tray;
mod window_frame;
use countdown::{Action, Countdown};
use std::time::Instant;

use gpui::{App, Context, FontWeight, MouseButton, Window, div, prelude::*, px, rgb, size, svg};

struct Tomate {
    menu: menu::Menu,
    preferences: preferences::Preferences,
    main_window: Option<gpui::AnyWindowHandle>,
    opening: bool,
    hiding: bool,
    tray: std::sync::mpsc::Sender<tray::Snapshot>,
    tray_available: bool,
    return_to_background: bool,
    dev_mode: bool,
    focus: gpui::FocusHandle,
    timer: Countdown,
    announcement: String,
    wakeup: Option<gpui::Task<()>>,
}

impl Tomate {
    fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        self.refresh(Some(action), cx);
    }

    fn refresh(&mut self, action: Option<Action>, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut update = self.timer.update(action, now);
        let completed_label = self.timer.label();
        let next_label = self.timer.next_label();
        let auto_transitioned = update.just_completed && self.preferences.auto_transition;
        if auto_transitioned {
            update.delay = self.timer.update(Some(Action::Confirm), now).delay;
        }
        if self.preferences.persist_timer
            && (action.is_some() || update.just_completed)
            && let Err(error) = self.timer.save(now)
        {
            eprintln!("Could not save timer state: {error}");
        }
        self.announcement = timer::announcement(
            &self.timer,
            if auto_transitioned {
                Some(Action::Confirm)
            } else {
                action
            },
            update.just_completed && !auto_transitioned,
            std::mem::take(&mut self.announcement),
        );
        if update.just_completed {
            self.menu = menu::Menu::Closed;
            if self.preferences.show_on_completion {
                self.return_to_background =
                    !auto_transitioned && self.main_window.is_none() && self.can_hide();
                self.show_timer(cx);
            }
            if self.preferences.notifications {
                let (summary, body) =
                    notification::message(completed_label, next_label, auto_transitioned);
                notification::spawn(summary, body);
            }
            if self.preferences.chime {
                let sound = self.preferences.chime_sound;
                let volume = self.preferences.chime_volume;
                cx.background_executor()
                    .spawn(async move {
                        if let Err(error) = chime::play(sound, volume) {
                            eprintln!("Could not play completion chime: {error}");
                        }
                    })
                    .detach();
            }
        }
        if action == Some(Action::Confirm) && self.return_to_background {
            self.return_to_background = false;
            if self.can_hide()
                && let Some(handle) = self.main_window
            {
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                });
            }
        }
        self.sync_tray();
        self.wakeup = update.delay.map(|delay| {
            let wait = cx.background_executor().timer(delay);
            cx.spawn(async move |this, cx| {
                wait.await;
                let _ = this.update(cx, |app, cx| app.refresh(None, cx));
            })
        });
        cx.notify();
    }
}

const CLOSE_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M2 2 10 10M10 2 2 10" stroke="black" stroke-width="1.6" stroke-linecap="round" fill="none"/></svg>"#;

fn control(
    theme: theme::Palette,
    label: &'static str,
    icon: impl IntoElement,
    action: fn(&mut Window),
) -> impl IntoElement {
    div()
        .id(label)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded_full()
        .bg(rgb(theme.control))
        .hover(move |style| style.bg(rgb(theme.hover)))
        .active(move |style| style.bg(rgb(theme.pressed)))
        .on_click(move |_, window, _| action(window))
        .child(icon)
}

impl Render for Tomate {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.preferences.color_scheme.palette(window.appearance());
        let maximized = window.is_maximized();
        let frame = window_frame::WindowFrame::new(window, theme);
        let inset = frame.inset;
        let square = || {
            div()
                .size(px(10.))
                .border_2()
                .border_color(rgb(theme.text))
                .rounded(px(2.))
        };
        let maximize_icon = if maximized {
            div()
                .relative()
                .size(px(12.))
                .child(square().absolute().top_0().right_0())
                .child(
                    square()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .bg(rgb(theme.control)),
                )
        } else {
            square()
        };

        let compact = window.viewport_size().width - inset * 2. < px(400.);
        let title_bar = frame
            .header(px(48.))
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .on_mouse_down(MouseButton::Left, |event, window, _| {
                        if event.click_count == 2 {
                            window.zoom_window();
                        } else {
                            window.start_window_move();
                        }
                    })
                    .child("Tomate"),
            )
            .child(self.menu_button(theme, compact, cx))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right(px(12.))
                    .occlude()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(control(
                        theme,
                        "Minimize",
                        div().w(px(10.)).h(px(2.)).bg(rgb(theme.text)),
                        |window| window.minimize_window(),
                    ))
                    .child(control(
                        theme,
                        if maximized { "Restore" } else { "Maximize" },
                        maximize_icon,
                        |window| window.zoom_window(),
                    ))
                    .child(control(
                        theme,
                        "Close",
                        // A drawn cross stays centered; the "×" glyph sits off-center
                        // because of the font's side bearings and baseline.
                        svg()
                            .data(CLOSE_ICON.as_bytes())
                            .text_color(rgb(theme.text))
                            .size(px(12.)),
                        Window::remove_window,
                    )),
            );

        let frame_radius = frame.radius;
        let content = div()
            .id("tomate")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &gpui::KeyDownEvent, window, cx| {
                if event.is_held {
                    return;
                }
                if app.preferences.shortcuts.preferences.matches(&event.keystroke) {
                    app.open_preferences(cx);
                    return;
                }
                if app.preferences.shortcuts.quit.matches(&event.keystroke) {
                    cx.quit();
                    return;
                }
                if app.preferences.shortcuts.close.matches(&event.keystroke) {
                    window.remove_window();
                    return;
                }
                if app.preferences.shortcuts.dev_mode.matches(&event.keystroke) {
                    app.set_dev_mode(!app.dev_mode, cx);
                    return;
                }
                if event.keystroke.modifiers == gpui::Modifiers::none()
                    && !app.timer.complete()
                    && app.menu_key(event.keystroke.key.as_str(), cx)
                {
                    return;
                }
                if app.timer.complete() {
                    if (event.keystroke.key == "enter"
                        && event.keystroke.modifiers == gpui::Modifiers::none())
                        || app.preferences.shortcuts.toggle.matches(&event.keystroke)
                    {
                        app.act(Action::Confirm, cx);
                    }
                    return;
                }
                if app.preferences.shortcuts.toggle.matches(&event.keystroke) {
                    app.act(Action::Toggle, cx);
                } else if app.preferences.shortcuts.reset.matches(&event.keystroke)
                    && app.timer.can_reset()
                {
                    app.act(Action::Reset, cx);
                } else if app.preferences.shortcuts.skip.matches(&event.keystroke) {
                    app.act(Action::Skip, cx);
                }
            }))
            .flex()
            .flex_col()
            .relative()
            .size_full()
            .child(
                div()
                    .id("announcements")
                    .role(gpui::Role::Status)
                    .aria_label(self.announcement.clone())
                    .a11y_synthetic_children(|builder| {
                        builder
                            .parent_node()
                            .set_live(gpui::accesskit::Live::Polite)
                    })
                    .absolute()
                    .size(px(0.)),
            )
            .child(title_bar)
            .child(timer::view(
                theme,
                &self.timer,
                window.viewport_size(),
                self.dev_mode,
                inset,
                cx,
            ))
            .when(self.dev_mode, |frame| {
                frame.child(timer::developer_controls(theme, &self.timer, cx))
            })
            .when(self.menu != menu::Menu::Closed, |frame| {
                frame.child(self.menu_overlay(theme, compact, cx))
            })
            .when(self.timer.complete(), |frame| {
                frame.child(timer::completion_dialog(
                    theme,
                    &self.timer,
                    frame_radius,
                    cx,
                ))
            });
        frame.wrap(content)
    }
}

impl Tomate {
    fn can_hide(&self) -> bool {
        self.preferences.keep_running_in_background && self.tray_available
    }

    fn sync_tray(&self) {
        let _ = self.tray.send(tray::Snapshot::new(&self.timer));
    }

    fn show_timer(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.main_window {
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.activate_window());
            });
            return;
        }
        if self.opening {
            return;
        }
        self.opening = true;
        let entity = cx.entity();
        let options = window_frame::options(cx, size(px(528.), px(488.)), size(px(288.), px(308.)));
        let task = cx.open_window(options, move |window, cx| {
            window.set_window_title("Tomate");
            entity.update(cx, |app, cx| {
                app.main_window = Some(window.window_handle());
                app.opening = false;
                cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                    .detach();
                window.focus(&app.focus, cx);
            });
            entity
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = task.await {
                eprintln!("Could not open Tomate: {error}");
                let _ = this.update(cx, |app, cx| {
                    app.opening = false;
                    if !app.tray_available {
                        cx.quit();
                    }
                });
            }
        })
        .detach();
    }

    fn tray_command(&mut self, command: tray::Command, cx: &mut Context<Self>) {
        use tray::Command;
        match command {
            Command::Available(available) => {
                self.tray_available = available;
                if !available {
                    self.return_to_background = false;
                    if self.main_window.is_none() {
                        self.show_timer(cx);
                    }
                }
            }
            Command::Show => {
                self.return_to_background = false;
                self.show_timer(cx);
            }
            Command::Preferences => self.open_preferences(cx),
            Command::Timer(action) => self.act(action, cx),
            Command::Quit => cx.quit(),
        }
    }
}

fn main() -> std::io::Result<()> {
    let cli = cli::Cli::parse();
    let Some(requests) = instance::start(&cli)? else {
        return Ok(());
    };
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let background = cli.background;
            let preferences = preferences::Preferences::load();
            let timer = if preferences.persist_timer {
                Countdown::load(preferences.minutes, preferences.sessions_before_long_break)
            } else {
                let mut timer = Countdown::default();
                timer.set_minutes(preferences.minutes);
                timer.set_sessions_before_long_break(preferences.sessions_before_long_break);
                timer
            };
            let (tray, events) = tray::start(tray::Snapshot::new(&timer));
            let app = cx.new(|cx| Tomate {
                focus: cx.focus_handle(),
                menu: menu::Menu::Closed,
                dev_mode: false,
                timer,
                announcement: String::new(),
                preferences,
                tray,
                main_window: None,
                opening: false,
                hiding: false,
                tray_available: false,
                return_to_background: false,
                wakeup: None,
            });
            // Keep the timer entity alive independently of its windows.
            let owner = app.clone();
            cx.on_window_closed(move |cx, id| {
                owner.update(cx, |app, cx| {
                    if app
                        .main_window
                        .is_some_and(|handle| handle.window_id() == id)
                    {
                        app.main_window = None;
                        app.menu = menu::Menu::Closed;
                        app.return_to_background = false;
                        if !std::mem::take(&mut app.hiding) && !app.can_hide() {
                            cx.quit();
                        }
                    }
                });
            })
            .detach();
            app.update(cx, |app, cx| {
                app.refresh(None, cx);
                if !background {
                    app.show_timer(cx);
                }
                if let Err(error) = app.invoke(&cli, cx) {
                    eprintln!("{error}");
                }
                cx.spawn(async move |this, cx| {
                    while let Ok(request) = requests.recv().await {
                        if this
                            .update(cx, |app, cx| {
                                let result = app.invoke(&request.cli, cx);
                                request.reply(result);
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                let accent_changes = theme::watch_accent();
                cx.spawn(async move |_, cx| {
                    while accent_changes.recv().await.is_ok() {
                        let _ = cx.update(|cx| cx.refresh_windows());
                    }
                })
                .detach();
                cx.spawn(async move |this, cx| {
                    while let Ok(command) = events.recv().await {
                        if this
                            .update(cx, |app, cx| app.tray_command(command, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
            });
            if !background {
                cx.activate(true);
            }
        });
    Ok(())
}

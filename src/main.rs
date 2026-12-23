mod chime;
mod countdown;
mod menu;
mod preferences;
mod theme;
mod timer;
mod window_frame;
use countdown::{Action, Countdown};
use std::time::Instant;

use gpui::{App, Context, FontWeight, MouseButton, Window, div, prelude::*, px, rgb, size};

struct Tomate {
    menu: menu::Menu,
    preferences: preferences::Preferences,
    main_window: gpui::AnyWindowHandle,
    dev_mode: bool,
    focus: gpui::FocusHandle,
    timer: Countdown,
    wakeup: Option<gpui::Task<()>>,
}

impl Tomate {
    fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        self.refresh(Some(action), cx);
    }

    fn refresh(&mut self, action: Option<Action>, cx: &mut Context<Self>) {
        let update = self.timer.update(action, Instant::now());
        if update.just_completed {
            self.menu = menu::Menu::Closed;
            if self.preferences.show_on_completion {
                let handle = self.main_window;
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, _| window.activate_window());
                });
            }
            if self.preferences.chime {
                cx.background_executor()
                    .spawn(async {
                        if let Err(error) = chime::play() {
                            eprintln!("Could not play completion chime: {error}");
                        }
                    })
                    .detach();
            }
        }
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

fn control(
    theme: &'static theme::Palette,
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
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::BOLD)
                            .child("×"),
                        Window::remove_window,
                    )),
            );

        let frame_radius = frame.radius;
        let content = div()
            .id("tomate")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &gpui::KeyDownEvent, _, cx| {
                if event.is_held || event.keystroke.modifiers != Default::default() {
                    return;
                }
                if !app.timer.complete() && app.menu_key(event.keystroke.key.as_str(), cx) {
                    return;
                }
                match (event.keystroke.key.as_str(), app.timer.complete()) {
                    ("space", false) => app.act(Action::Toggle, cx),
                    ("enter", true) => app.act(Action::Confirm, cx),
                    _ => {}
                }
            }))
            .flex()
            .flex_col()
            .relative()
            .size_full()
            .child(title_bar)
            .child(timer::view(
                theme,
                &self.timer,
                window.viewport_size(),
                inset,
                cx,
            ))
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

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let window = cx.open_window(
            window_frame::options(cx, size(px(528.), px(488.)), size(px(288.), px(308.))),
            |window, cx| {
                window.set_window_title("Tomate");
                let main_window = window.window_handle();
                cx.on_window_closed(move |cx, id| {
                    if id == main_window.window_id() {
                        cx.quit();
                    }
                })
                .detach();
                let preferences = preferences::Preferences::load();
                let mut timer = Countdown::default();
                timer.set_minutes(preferences.minutes);
                cx.new(|cx| {
                    cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                        .detach();
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    Tomate {
                        focus,
                        menu: menu::Menu::Closed,
                        dev_mode: false,
                        timer,
                        preferences,
                        main_window,
                        wakeup: None,
                    }
                })
            },
        );
        cx.spawn(async move |_| {
            window.await.expect("failed to open Tomate window");
        })
        .detach();
        cx.activate(true);
    });
}

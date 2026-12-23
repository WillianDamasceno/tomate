mod chime;
mod countdown;
mod menu;
mod preferences;
mod theme;
mod timer;
use countdown::{Action, Countdown};
use std::time::Instant;

use gpui::{
    App, Bounds, BoxShadow, Context, CursorStyle, Decorations, FontWeight, MouseButton, ResizeEdge,
    Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions, div, point,
    prelude::*, px, rgb, rgba, size,
};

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

fn resize_handle(edge: ResizeEdge) -> impl IntoElement {
    use ResizeEdge::*;

    let handle = div().absolute().occlude();
    let thickness = px(6.);
    let corner = px(12.);
    let handle = match edge {
        Top => handle.top_0().left(corner).right(corner).h(thickness),
        Bottom => handle.bottom_0().left(corner).right(corner).h(thickness),
        Left => handle.left_0().top(corner).bottom(corner).w(thickness),
        Right => handle.right_0().top(corner).bottom(corner).w(thickness),
        TopLeft => handle.top_0().left_0().size(corner),
        TopRight => handle.top_0().right_0().size(corner),
        BottomLeft => handle.bottom_0().left_0().size(corner),
        BottomRight => handle.bottom_0().right_0().size(corner),
    };
    let cursor = match edge {
        Top | Bottom => CursorStyle::ResizeUpDown,
        Left | Right => CursorStyle::ResizeLeftRight,
        TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
        TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    };
    handle
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            window.start_window_resize(edge);
        })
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
        let floating = !maximized && !window.is_fullscreen();
        let tiled = matches!(window.window_decorations(), Decorations::Client { tiling } if tiling.is_tiled());
        let show_shadow = floating && !tiled;
        let inset = px(if show_shadow { 16. } else { 0. });
        window.set_client_inset(inset);
        let radius = px(if show_shadow { 12. } else { 0. });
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
        let title_bar = div()
            .relative()
            .h(px(48.))
            .bg(rgb(theme.header))
            .rounded_t(radius)
            .border_b_1()
            .border_color(rgb(theme.border))
            .text_color(rgb(theme.text))
            .font_family("Noto Sans")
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

        let frame = div()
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
            .bg(rgb(theme.background))
            .rounded(radius)
            .when(show_shadow, |frame| {
                frame.shadow(vec![BoxShadow {
                    color: rgba(0x00000030).into(),
                    offset: point(px(0.), px(3.)),
                    blur_radius: px(7.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            })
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
                frame.child(timer::completion_dialog(theme, &self.timer, radius, cx))
            })
            .when(floating, |root| {
                use ResizeEdge::*;
                root.children(
                    [
                        Top,
                        TopRight,
                        Right,
                        BottomRight,
                        Bottom,
                        BottomLeft,
                        Left,
                        TopLeft,
                    ]
                    .map(resize_handle),
                )
            });

        div().size_full().p(inset).child(frame)
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let window = cx.open_window(
            WindowOptions {
                titlebar: None,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(560.), px(520.)),
                    cx,
                ))),
                window_background: WindowBackgroundAppearance::Transparent,
                window_decorations: Some(WindowDecorations::Client),
                window_min_size: Some(size(px(320.), px(340.))),
                ..Default::default()
            },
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

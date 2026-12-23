use crate::{Action, Tomate};
use gpui::{Context, FontWeight, MouseButton, Role, div, prelude::*, px, rgb};

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Closed,
    Open(usize),
    Preferences(usize),
}

const ITEMS: [&str; 3] = ["Preferences", "Dev Mode", "Subtract 1 minute"];
const MODES: [&str; 3] = ["Focus", "Short break", "Long break"];

impl Tomate {
    fn select_item(&mut self, index: usize, cx: &mut Context<Self>) {
        self.menu = Menu::Closed;
        match index {
            0 => self.menu = Menu::Preferences(0),
            1 => self.dev_mode = !self.dev_mode,
            2 => self.act(Action::SubtractMinute, cx),
            _ => unreachable!(),
        }
        cx.notify();
    }

    fn item_count(&self) -> usize {
        if self.dev_mode && self.timer.can_reset() {
            3
        } else {
            2
        }
    }

    pub fn menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let count = self.item_count();
        match (self.menu, key) {
            (Menu::Closed, "f10") => self.menu = Menu::Open(0),
            (Menu::Closed, _) => return false,
            (_, "escape" | "f10") => self.menu = Menu::Closed,
            (Menu::Open(i), "up") => self.menu = Menu::Open((i + count - 1) % count),
            (Menu::Open(i), "down" | "tab") => self.menu = Menu::Open((i + 1) % count),
            (Menu::Open(i), "enter" | "space") => self.select_item(i, cx),
            (Menu::Preferences(i), "up") => self.menu = Menu::Preferences((i + 2) % 3),
            (Menu::Preferences(i), "down" | "tab") => self.menu = Menu::Preferences((i + 1) % 3),
            (Menu::Preferences(i), "left") => self.timer.adjust(i, -1),
            (Menu::Preferences(i), "right") => self.timer.adjust(i, 1),
            (Menu::Preferences(_), "enter") => self.menu = Menu::Closed,
            _ => return true,
        }
        cx.notify();
        true
    }

    pub fn menu_button(&self, compact: bool, cx: &Context<Self>) -> impl IntoElement {
        let open = self.menu != Menu::Closed;
        div()
            .id("app-menu")
            .role(Role::Button)
            .aria_label("Application menu")
            .aria_expanded(open)
            .absolute()
            .top(px(7.))
            .when(compact, |d| d.left(px(8.)))
            .when(!compact, |d| d.right(px(128.)))
            .occlude()
            .size(px(34.))
            .rounded(px(9.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(3.))
            .when(open, |d| d.bg(rgb(0xe3e3e3)))
            .hover(|d| d.bg(rgb(0xe8e8e8)))
            .on_click(cx.listener(|app, _, _, cx| {
                if !app.timer.complete() {
                    app.menu = Menu::Open(0);
                    cx.notify();
                }
            }))
            .children((0..3).map(|_| div().w(px(16.)).h(px(2.)).rounded_full().bg(rgb(0x333333))))
    }

    pub fn menu_overlay(&self, compact: bool, cx: &Context<Self>) -> impl IntoElement {
        let panel = div()
            .absolute()
            .top(px(46.))
            .occlude()
            .when(compact, |d| d.left(px(8.)))
            .when(!compact, |d| d.right(px(112.)))
            .bg(rgb(0xffffff))
            .rounded(px(13.))
            .border_1()
            .border_color(rgb(0xdcdcdc))
            .shadow_lg()
            .p(px(6.))
            .text_size(px(14.))
            .font_family("Noto Sans")
            .text_color(rgb(0x262626));
        let panel = match self.menu {
            Menu::Closed => unreachable!(),
            Menu::Open(selected) => panel
                .id("menu-items")
                .role(Role::Menu)
                .w(px(202.))
                .children(ITEMS.into_iter().take(self.item_count()).enumerate().map(
                    |(i, label)| {
                        div()
                            .when(i == 1, |d| {
                                d.child(div().h(px(1.)).my(px(4.)).mx(px(6.)).bg(rgb(0xe5e5e5)))
                            })
                            .child(
                                div()
                                    .id(label)
                                    .role(Role::MenuItem)
                                    .when(i == 1, |d| {
                                        d.role(Role::MenuItemCheckBox)
                                            .aria_toggled(self.dev_mode.into())
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(10.))
                                    .h(px(36.))
                                    .rounded(px(8.))
                                    .when(selected == i, |d| d.bg(rgb(0xeeeeee)))
                                    .on_mouse_move(cx.listener(move |app, _, _, cx| {
                                        if app.menu != Menu::Open(i) {
                                            app.menu = Menu::Open(i);
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(
                                        cx.listener(move |app, _, _, cx| app.select_item(i, cx)),
                                    )
                                    .child(label)
                                    .when(i == 1 && self.dev_mode, |d| {
                                        d.child(div().text_color(rgb(0x276bc4)).child("✓"))
                                    }),
                            )
                    },
                )),
            Menu::Preferences(selected) => panel
                .id("preferences")
                .role(Role::Dialog)
                .w(px(264.))
                .child(
                    div()
                        .p(px(8.))
                        .font_weight(FontWeight::BOLD)
                        .child("Preferences"),
                )
                .children(MODES.into_iter().enumerate().map(|(i, label)| {
                    let step = |delta: i8, symbol: &'static str| {
                        div()
                            .id((symbol, i))
                            .role(Role::Button)
                            .aria_label(format!("{label} {symbol}"))
                            .size(px(28.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgb(0xe5e5e5))
                            .hover(|d| d.bg(rgb(0xd5d5d5)))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.menu = Menu::Preferences(i);
                                app.timer.adjust(i, delta);
                                cx.notify();
                            }))
                            .child(symbol)
                    };
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .p(px(7.))
                        .rounded(px(8.))
                        .when(i == selected, |d| d.bg(rgb(0xf1f1f1)))
                        .child(label)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(step(-1, "−"))
                                .child(
                                    div()
                                        .w(px(56.))
                                        .text_center()
                                        .child(format!("{} min", self.timer.minutes()[i])),
                                )
                                .child(step(1, "+")),
                        )
                }))
                .child(
                    div()
                        .p(px(8.))
                        .text_size(px(12.))
                        .text_color(rgb(0x606060))
                        .child("Changes last until you quit Tomate."),
                ),
        };
        div()
            .absolute()
            .inset_0()
            .child(div().absolute().inset_0().occlude().on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, _, cx| {
                    app.menu = Menu::Closed;
                    cx.notify();
                }),
            ))
            .child(panel)
    }
}

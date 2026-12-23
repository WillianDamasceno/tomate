use gpui::{
    App, AppContext, Context, IntoElement, Render, Styled, Window, WindowOptions, div, rgb,
};

struct Tomate;

impl Render for Tomate {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xf7f7f7))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let window = cx.open_window(WindowOptions::default(), |window, cx| {
            window.set_window_title("Tomate");
            cx.new(|_| Tomate)
        });
        cx.spawn(async move |_| {
            window.await.expect("failed to open Tomate window");
        })
        .detach();
        cx.activate(true);
    });
}

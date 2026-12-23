use gpui::{App, AppContext, Empty, WindowOptions};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let window = cx.open_window(WindowOptions::default(), |window, cx| {
            window.set_window_title("Tomate");
            cx.new(|_| Empty)
        });
        cx.spawn(async move |_| {
            window.await.expect("failed to open Tomate window");
        })
        .detach();
        cx.activate(true);
    });
}

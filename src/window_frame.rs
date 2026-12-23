use crate::theme::Palette;
use gpui::{
    App, Bounds, BoxShadow, CursorStyle, Decorations, Div, MouseButton, Pixels, ResizeEdge, Size,
    Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions, div, point,
    prelude::*, px, rgb, rgba,
};

const SHADOW_MARGIN: f32 = 16.;

pub fn options(cx: &App, initial: Size<Pixels>, minimum: Size<Pixels>) -> WindowOptions {
    // Callers specify the visible dimensions, excluding the transparent shadow.
    let outer = |size: Size<Pixels>| {
        let padding = px(2. * SHADOW_MARGIN);
        gpui::size(size.width + padding, size.height + padding)
    };
    WindowOptions {
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            outer(initial),
            cx,
        ))),
        window_min_size: Some(outer(minimum)),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    }
}

pub struct WindowFrame {
    theme: &'static Palette,
    pub inset: Pixels,
    pub radius: Pixels,
    resizable: bool,
}

impl WindowFrame {
    pub fn new(window: &mut Window, theme: &'static Palette) -> Self {
        let resizable = !window.is_maximized() && !window.is_fullscreen();
        let tiled = matches!(window.window_decorations(), Decorations::Client { tiling } if tiling.is_tiled());
        let floating = resizable && !tiled;
        let inset = px(if floating { SHADOW_MARGIN } else { 0. });
        let radius = px(if floating { 12. } else { 0. });
        window.set_client_inset(inset);
        window.set_client_corner_radii(gpui::Corners::all(radius));
        Self {
            theme,
            inset,
            radius,
            resizable,
        }
    }

    pub fn header(&self, height: Pixels) -> Div {
        div()
            .relative()
            .h(height)
            .bg(rgb(self.theme.header))
            .rounded_t(self.radius)
            .border_b_1()
            .border_color(rgb(self.theme.border))
            .text_color(rgb(self.theme.text))
            .font_family("Noto Sans")
    }

    pub fn wrap(self, content: impl IntoElement) -> impl IntoElement {
        let frame = div()
            .relative()
            .size_full()
            .bg(rgb(self.theme.background))
            .rounded(self.radius)
            .when(self.inset > px(0.), |frame| {
                frame.shadow(vec![BoxShadow {
                    color: rgba(0x00000030).into(),
                    offset: point(px(0.), px(3.)),
                    blur_radius: px(7.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            })
            .child(content)
            .when(self.resizable, |root| {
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
        div().size_full().p(self.inset).child(frame)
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

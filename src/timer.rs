use gpui::{FontWeight, Pixels, Size, div, prelude::*, px, rgb, svg};

const PLAY: &str = "M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z";
const RESET: &str = "M3 4V10H9 M3 10A9 9 0 1 1 4 17";
const SKIP: &str = "M4 5L15 12L4 19Z M19 4V20";

fn control(label: &'static str, path: &str, compact: bool) -> impl IntoElement {
    let color = rgb(if label == "Start" { 0xffffff } else { 0x242424 });
    let icon = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#
    );
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(px(44.))
        .rounded_full()
        .gap(px(if compact { 4. } else { 8. }))
        .bg(rgb(0xe5e5e5))
        .text_color(color)
        .when(label == "Start", |button| {
            button.bg(rgb(0x3078d4)).font_weight(FontWeight::SEMIBOLD)
        })
        .when(label == "Reset", |button| button.opacity(0.5))
        .child(
            svg()
                .data(icon.as_bytes())
                .text_color(color)
                .size(px(if compact { 16. } else { 19. })),
        )
        .child(label)
}

pub fn view(viewport: Size<Pixels>, inset: Pixels) -> impl IntoElement {
    let width = f32::from(viewport.width - inset * 2.);
    let height = f32::from(viewport.height - inset * 2.) - 48.;
    let compact = width < 380.;
    let digits = (width.min(height + 48.) * 0.22).clamp(64., 112.);
    let gap = (height * 0.065).clamp(12., 34.);
    let track = || div().flex_1().h(px(3.)).rounded_full().bg(rgb(0xd8d8d8));

    div()
        .flex()
        .flex_col()
        .flex_1()
        .justify_center()
        .items_center()
        .px(px(if compact { 10. } else { 24. }))
        .font_family("Noto Sans")
        .text_color(rgb(0x1e1e1e))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .w_full()
                .max_w(px(432.))
                .gap(px(gap))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Focus"),
                        )
                        .child(
                            div()
                                .text_size(px(digits))
                                .line_height(px(digits))
                                .font_weight(FontWeight::BOLD)
                                .child("25:00"),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.))
                        .rounded_full()
                        .bg(rgb(0xdadada))
                        .id("timer-progress")
                        .aria_label("Timer progress: 0%"),
                )
                .child(
                    div()
                        .flex()
                        .w_full()
                        .gap(px(if compact { 6. } else { 12. }))
                        .text_size(px(if compact { 14. } else { 16. }))
                        .child(control("Start", PLAY, compact))
                        .child(control("Reset", RESET, compact))
                        .child(control("Skip", SKIP, compact)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(96.))
                        .gap(px(4.))
                        .id("cycle-progress")
                        .aria_label("Cycle progress: 0 of 4 sessions")
                        .child(div().flex().gap(px(4.)).children((0..3).map(|_| track())))
                        .child(div().flex().child(track())),
                ),
        )
}

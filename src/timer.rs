use crate::{
    Tomate,
    countdown::{Action, Countdown},
};
use gpui::{Context, relative};
use std::time::Instant;
const PAUSE: &str = "M7 4V20 M17 4V20";
use gpui::{FontWeight, Pixels, Size, div, prelude::*, px, rgb, svg};

const PLAY: &str = "M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z";
const RESET: &str = "M3 4V10H9 M3 10A9 9 0 1 1 4 17";
const SKIP: &str = "M4 5L15 12L4 19Z M19 4V20";

fn control(
    action: Action,
    timer: &Countdown,
    compact: bool,
    cx: &Context<Tomate>,
) -> impl IntoElement {
    let (label, path) = match action {
        Action::Toggle => (
            timer.primary_label(),
            if timer.running() { PAUSE } else { PLAY },
        ),
        Action::Skip => ("Skip", SKIP),
        Action::Reset => ("Reset", RESET),
        Action::Confirm => ("OK", PLAY),
    };
    let primary = matches!(action, Action::Toggle | Action::Confirm);
    let disabled = action == Action::Reset && !timer.can_reset();
    let color = rgb(if primary { 0xffffff } else { 0x242424 });
    let icon = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#
    );
    div()
        .id(label)
        .aria_label(label)
        .when(!disabled, |button| {
            button
                .cursor_pointer()
                .hover(move |style| style.bg(rgb(if primary { 0x2569bd } else { 0xdadada })))
                .on_click(cx.listener(move |app, _, _, cx| app.act(action, cx)))
        })
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(px(44.))
        .rounded_full()
        .gap(px(if compact { 4. } else { 8. }))
        .bg(rgb(0xe5e5e5))
        .text_color(color)
        .when(primary, |button| {
            button.bg(rgb(0x3078d4)).font_weight(FontWeight::SEMIBOLD)
        })
        .when(disabled, |button| button.opacity(0.5))
        .child(
            svg()
                .data(icon.as_bytes())
                .text_color(color)
                .size(px(if compact { 16. } else { 19. })),
        )
        .child(label)
}

pub fn view(
    timer: &Countdown,
    viewport: Size<Pixels>,
    inset: Pixels,
    cx: &Context<Tomate>,
) -> impl IntoElement {
    let width = f32::from(viewport.width - inset * 2.);
    let height = f32::from(viewport.height - inset * 2.) - 48.;
    let compact = width < 380.;
    let digits = (width.min(height + 48.) * 0.22).clamp(64., 112.);
    let gap = (height * 0.065).clamp(12., 34.);
    let now = Instant::now();
    let seconds = timer.remaining(now).as_nanos().div_ceil(1_000_000_000);
    let progress = timer.progress(now);
    let cycle = timer.cycle_progress(now);
    let fill = |fraction: f32| {
        div()
            .h_full()
            .w(relative(fraction.clamp(0., 1.)))
            .rounded_full()
            .bg(rgb(0x3078d4))
    };
    let track = |index: usize| {
        div()
            .flex_1()
            .h(px(3.))
            .rounded_full()
            .bg(rgb(0xd8d8d8))
            .child(fill(cycle - index as f32))
    };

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
                                .child(timer.label()),
                        )
                        .child(
                            div()
                                .text_size(px(digits))
                                .line_height(px(digits))
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{:02}:{:02}", seconds / 60, seconds % 60)),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.))
                        .rounded_full()
                        .bg(rgb(0xdadada))
                        .id("timer-progress")
                        .aria_label(format!("Timer progress: {:.0}%", progress * 100.))
                        .child(fill(progress)),
                )
                .child(if timer.complete() {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.))
                        .child(format!(
                            "{} complete. {} is next.",
                            timer.label(),
                            timer.next_label()
                        ))
                        .child(div().flex().w(px(110.)).child(control(
                            Action::Confirm,
                            timer,
                            compact,
                            cx,
                        )))
                } else {
                    div()
                        .flex()
                        .w_full()
                        .gap(px(if compact { 6. } else { 12. }))
                        .text_size(px(if compact { 13. } else { 16. }))
                        .children(
                            [Action::Toggle, Action::Reset, Action::Skip]
                                .map(|action| control(action, timer, compact, cx)),
                        )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(96.))
                        .gap(px(4.))
                        .id("cycle-progress")
                        .aria_label(format!("Cycle progress: {:.0}%", cycle * 25.))
                        .child(div().flex().gap(px(4.)).children((0..3).map(track)))
                        .child(div().flex().child(track(3))),
                ),
        )
}

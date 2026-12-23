use crate::{
    Tomate,
    countdown::{Action, Countdown},
};
use gpui::{Context, FontWeight, Pixels, Size, div, prelude::*, px, relative, rgb, svg};
use std::time::Instant;
const PAUSE: &str = "M7 4V20 M17 4V20";

const PLAY: &str = "M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z";
const RESET: &str = "M3 4V10H9 M3 10A9 9 0 1 1 4 17";
const SKIP: &str = "M4 5L15 12L4 19Z M19 4V20";

fn control(
    theme: &'static crate::theme::Palette,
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
        Action::SubtractMinute | Action::CycleSpeed | Action::ResetSpeed => {
            unreachable!("developer control")
        }
    };
    let primary = matches!(action, Action::Toggle | Action::Confirm);
    let disabled = (timer.complete() && action != Action::Confirm)
        || (action == Action::Reset && !timer.can_reset());
    let color = rgb(if primary { 0xffffff } else { theme.text });
    let icon = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/></svg>"#
    );
    div()
        .id(label)
        .role(gpui::Role::Button)
        .aria_label(label)
        .when(!disabled, |button| {
            button
                .cursor_pointer()
                .hover(move |style| {
                    style.bg(rgb(if primary {
                        theme.accent_hover
                    } else {
                        theme.hover
                    }))
                })
                .on_click(cx.listener(move |app, _, _, cx| app.act(action, cx)))
        })
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(px(44.))
        .rounded_full()
        .gap(px(if compact { 4. } else { 8. }))
        .bg(rgb(theme.control))
        .text_color(color)
        .when(primary, |button| {
            button
                .bg(rgb(theme.accent))
                .font_weight(FontWeight::SEMIBOLD)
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
    theme: &'static crate::theme::Palette,
    timer: &Countdown,
    viewport: Size<Pixels>,
    dev_mode: bool,
    inset: Pixels,
    cx: &Context<Tomate>,
) -> impl IntoElement {
    let width = f32::from(viewport.width - inset * 2.);
    let height =
        f32::from(viewport.height - inset * 2.) - 48. - if dev_mode { FOOTER_HEIGHT } else { 0. };
    let compact = width < 380.;
    let digits = (width.min(height + 48.) * 0.22).clamp(64., 112.);
    let gap = if height < 230. {
        8.
    } else {
        (height * 0.065).clamp(12., 34.)
    };
    let now = Instant::now();

    let progress = timer.progress(now);
    let cycle = timer.cycle_progress(now);
    let fill = |fraction: f32| {
        div()
            .h_full()
            .w(relative(fraction.clamp(0., 1.)))
            .rounded_full()
            .bg(rgb(theme.accent))
    };
    let track = |index: usize| {
        div()
            .flex_1()
            .h(px(3.))
            .rounded_full()
            .bg(rgb(theme.track))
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
        .text_color(rgb(theme.text))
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
                                .child(timer.display_time(now)),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.))
                        .rounded_full()
                        .bg(rgb(theme.track))
                        .id("timer-progress")
                        .aria_label(format!("Timer progress: {:.0}%", progress * 100.))
                        .child(fill(progress)),
                )
                .child(
                    div()
                        .flex()
                        .w_full()
                        .gap(px(if compact { 6. } else { 12. }))
                        .text_size(px(if compact { 13. } else { 16. }))
                        .children(
                            [Action::Toggle, Action::Reset, Action::Skip]
                                .map(|action| control(theme, action, timer, compact, cx)),
                        ),
                )
                .child({
                    let sessions = timer.sessions_before_long_break();
                    div()
                        .flex()
                        .flex_col()
                        .w(px(96.))
                        .gap(px(4.))
                        .id("cycle-progress")
                        .aria_label(format!(
                            "Cycle progress: {:.0}%",
                            cycle / sessions as f32 * 100.
                        ))
                        .when(sessions > 1, |d| {
                            d.child(div().flex().gap(px(4.)).children((0..sessions - 1).map(track)))
                        })
                        .child(div().flex().child(track(sessions - 1)))
                }),
        )
}

pub fn completion_dialog(
    theme: &'static crate::theme::Palette,
    timer: &Countdown,
    radius: Pixels,
    cx: &Context<Tomate>,
) -> impl IntoElement {
    let title = format!("{} complete", timer.label());
    let message = format!("{} is next. Press OK to start.", timer.next_label());
    div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .p(px(14.))
        .bg(gpui::rgba(0x00000052))
        .child(
            div()
                .id("completion-dialog")
                .role(gpui::Role::AlertDialog)
                .aria_label(format!("{title}. {message}"))
                .flex()
                .flex_col()
                .items_center()
                .w_full()
                .max_w(px(340.))
                .p(px(24.))
                .rounded(px(18.))
                .shadow_lg()
                .bg(rgb(theme.header))
                .font_family("Noto Sans")
                .text_center()
                .text_color(rgb(theme.text))
                .child(
                    div()
                        .text_size(px(21.))
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(14.))
                        .text_color(rgb(theme.muted))
                        .child(message),
                )
                .child(div().mt(px(22.)).flex().w_full().child(control(
                    theme,
                    Action::Confirm,
                    timer,
                    false,
                    cx,
                ))),
        )
}

const FOOTER_HEIGHT: f32 = 52.;

pub fn developer_controls(
    theme: &'static crate::theme::Palette,
    timer: &Countdown,
    cx: &Context<Tomate>,
) -> impl IntoElement {
    let button = |id: &'static str| {
        div()
            .id(id)
            .role(gpui::Role::Button)
            .h(px(30.))
            .min_w(px(60.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(rgb(theme.control))
    };
    div()
        .h(px(FOOTER_HEIGHT))
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(theme.border))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .text_size(px(13.))
        .font_family("Noto Sans")
        .text_color(rgb(theme.text))
        .child(
            div()
                .mr(px(4.))
                .text_color(rgb(theme.muted))
                .child("Dev Mode"),
        )
        .child(
            button("speed")
                .aria_label(format!(
                    "Timer speed {}×. Click to change, Ctrl-click to reset.",
                    timer.speed()
                ))
                .cursor_pointer()
                .hover(move |d| d.bg(rgb(theme.hover)))
                .on_click(cx.listener(|app, event: &gpui::ClickEvent, _, cx| {
                    let action = if event.modifiers().control {
                        Action::ResetSpeed
                    } else {
                        Action::CycleSpeed
                    };
                    app.act(action, cx);
                }))
                .child(format!("{}×", timer.speed())),
        )
        .child(
            button("subtract-minute")
                .aria_label("Subtract one minute")
                .when(!timer.can_reset(), |d| d.opacity(0.5))
                .when(timer.can_reset(), |d| {
                    d.cursor_pointer()
                        .hover(move |d| d.bg(rgb(theme.hover)))
                        .on_click(cx.listener(|app, _, _, cx| app.act(Action::SubtractMinute, cx)))
                })
                .child("−1 min"),
        )
}

/// Text for the screen-reader live region. Pausing, resetting, and ordinary
/// ticks stay silent, matching the Tauri draft; ticks keep the current text so
/// it is not announced twice.
pub fn announcement(
    timer: &Countdown,
    action: Option<Action>,
    just_completed: bool,
    current: String,
) -> String {
    if just_completed {
        format!(
            "{} complete. {} is ready. Press OK to start the next timer.",
            timer.label(),
            timer.next_label()
        )
    } else if matches!(action, Some(Action::Skip | Action::Confirm)) && !timer.complete() {
        format!("{} started.", timer.label())
    } else if action.is_none() {
        current
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn announces_session_changes_but_not_pause_reset_or_ticks() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        timer.update(Some(Action::Skip), now);
        assert_eq!(
            announcement(&timer, Some(Action::Skip), false, String::new()),
            "Short break started."
        );
        assert_eq!(
            announcement(&timer, Some(Action::Toggle), false, "x".into()),
            ""
        );
        assert_eq!(
            announcement(&timer, Some(Action::Reset), false, "x".into()),
            ""
        );
        assert_eq!(announcement(&timer, None, false, "kept".into()), "kept");
    }

    #[test]
    fn announces_completion_and_the_next_session() {
        let mut timer = Countdown::default();
        timer.set_minutes([1, 1, 1]);
        let now = Instant::now();
        timer.update(Some(Action::Toggle), now);
        let update = timer.update(None, now + std::time::Duration::from_secs(61));
        assert!(update.just_completed);
        assert_eq!(
            announcement(&timer, None, true, String::new()),
            "Focus complete. Short break is ready. Press OK to start the next timer."
        );
    }
}

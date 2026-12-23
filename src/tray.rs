use crate::countdown::{Action, Countdown};
use async_channel::Sender;
use ksni::{blocking::TrayMethods, menu::StandardItem};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub enum Command {
    Available(bool),
    Timer(Action),
    Show,
    Preferences,
    Quit,
}

#[derive(Clone)]
pub struct Snapshot {
    mode: &'static str,
    time: String,
    primary: &'static str,
    can_reset: bool,
    complete: bool,
}

impl Snapshot {
    pub fn new(timer: &Countdown) -> Self {
        Self {
            mode: timer.label(),
            time: timer.display_time(Instant::now()),
            primary: timer.primary_label(),
            can_reset: timer.can_reset(),
            complete: timer.complete(),
        }
    }
}

struct Tray {
    offline: Arc<AtomicBool>,
    commands: Sender<Command>,
    state: Snapshot,
    icon: ksni::Icon,
}

fn icon(mode: &str) -> ksni::Icon {
    let image = image::load_from_memory(include_bytes!("../assets/tomato.png"))
        .expect("bundled tomato icon")
        .into_rgba8();
    let color = match mode {
        "Short break" => [39, 100, 78],
        "Long break" => [82, 68, 126],
        _ => [174, 53, 40],
    };
    let mut data = image.into_raw();
    for pixel in data.chunks_exact_mut(4) {
        // Preserve the green leaf and the antialiased edge between leaf and fruit.
        let weight = (i32::from(pixel[0]) - 58).clamp(0, 116);
        for (channel, (from, to)) in pixel.iter_mut().zip([174, 53, 40].into_iter().zip(color)) {
            *channel = (i32::from(*channel) + (to - from) * weight / 116).clamp(0, 255) as u8;
        }
        pixel.rotate_right(1);
    }
    ksni::Icon {
        width: 32,
        height: 32,
        data,
    }
}

impl Tray {
    fn send(&self, command: Command) {
        let _ = self.commands.try_send(command);
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "tomate".into()
    }
    fn title(&self) -> String {
        "Tomate".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.send(Command::Show);
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }
    fn x_ayatana_label(&self) -> String {
        self.state.time.clone()
    }
    fn x_ayatana_label_guide(&self) -> String {
        "88:88".into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Tomate".into(),
            description: format!("{} · {}", self.state.mode, self.state.time),
            ..Default::default()
        }
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.offline.store(true, Ordering::SeqCst);
        self.send(Command::Available(false));
        true
    }
    fn watcher_online(&self) {
        self.offline.store(false, Ordering::SeqCst);
        self.send(Command::Available(true));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let item = |label: &str, enabled, command| {
            StandardItem {
                label: label.into(),
                enabled,
                activate: Box::new(move |tray: &mut Self| tray.send(command)),
                ..Default::default()
            }
            .into()
        };
        let s = &self.state;
        let (label, action) = if s.complete {
            ("Start next session", Action::Confirm)
        } else {
            (s.primary, Action::Toggle)
        };
        vec![
            item(label, true, Command::Timer(action)),
            item("Reset", s.can_reset, Command::Timer(Action::Reset)),
            item("Skip", !s.complete, Command::Timer(Action::Skip)),
            ksni::MenuItem::Separator,
            item("Show Timer", true, Command::Show),
            item("Preferences", true, Command::Preferences),
            ksni::MenuItem::Separator,
            item("Quit", true, Command::Quit),
        ]
    }
}

// Keep blocking D-Bus calls off GPUI's foreground thread.
pub fn start(state: Snapshot) -> (mpsc::Sender<Snapshot>, async_channel::Receiver<Command>) {
    let (commands, events) = async_channel::unbounded();
    let (tx, rx) = mpsc::channel::<Snapshot>();
    std::thread::spawn(move || {
        let offline = Arc::new(AtomicBool::new(false));
        let tray = Tray {
            offline: offline.clone(),
            commands: commands.clone(),
            icon: icon(state.mode),
            state,
        };
        // Panels such as Plasma's or Cinnamon's may start after Tomate does
        // (autostart), so keep running without a watcher and register when it appears.
        let handle = match tray.assume_sni_available(true).spawn() {
            Ok(handle) => handle,
            Err(error) => {
                eprintln!("Tray unavailable: {error}");
                let _ = commands.try_send(Command::Available(false));
                return;
            }
        };
        let _ = commands.try_send(Command::Available(!offline.load(Ordering::SeqCst)));
        while !handle.is_closed() {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(state) => {
                    handle.update(|tray| {
                        if tray.state.mode != state.mode {
                            tray.icon = icon(state.mode);
                        }
                        tray.state = state;
                    });
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    handle.shutdown().wait();
                    return;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        let _ = commands.try_send(Command::Available(false));
    });
    (tx, events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_tracks_timer_actions_and_completion() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        assert_eq!(Snapshot::new(&timer).time, "25:00");
        timer.update(Some(Action::Toggle), now);
        assert_eq!(Snapshot::new(&timer).primary, "Pause");
        timer.update(Some(Action::Toggle), now);
        assert_eq!(Snapshot::new(&timer).primary, "Resume");
        timer.update(Some(Action::Skip), now);
        assert_eq!(Snapshot::new(&timer).mode, "Short break");
        timer.update(None, now + Duration::from_secs(300));
        let done = Snapshot::new(&timer);
        assert!(done.complete && !done.can_reset);
        assert_eq!(done.time, "00:00");
    }

    #[test]
    fn mode_icons_are_distinct_and_share_the_same_alpha_mask() {
        let focus = icon("Focus");
        assert_eq!(focus.data.len(), (focus.width * focus.height * 4) as usize);
        for mode in ["Short break", "Long break"] {
            let rest = icon(mode);
            assert_ne!(focus.data, rest.data);
            assert!(focus.data.iter().step_by(4).eq(rest.data.iter().step_by(4)));
        }
    }
}

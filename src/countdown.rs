use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Toggle,
    Reset,
    Skip,
    Confirm,
    SubtractMinute,
    CycleSpeed,
    ResetSpeed,
}

#[derive(Default, Debug)]
enum State {
    #[default]
    Ready,
    Running {
        since: Instant,
        left: Duration,
    },
    Paused(Duration),
    Complete,
}

#[derive(Debug)]
pub struct Countdown {
    // Each round pairs a focus session with its following break.
    round: usize,
    on_break: bool,
    state: State,
    speed: u32,
    minutes: [u8; 3],
    sessions_before_long_break: usize,
    active_duration: Option<Duration>,
    previous_focus: Duration,
}

impl Default for Countdown {
    fn default() -> Self {
        Self {
            round: 0,
            on_break: false,
            state: State::Ready,
            speed: 1,
            minutes: crate::preferences::DEFAULT_MINUTES,
            sessions_before_long_break: crate::preferences::DEFAULT_SESSIONS as usize,
            active_duration: None,
            previous_focus: Duration::ZERO,
        }
    }
}

pub struct Update {
    pub delay: Option<Duration>,
    pub just_completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum SavedState {
    Ready,
    Running {
        #[serde(rename = "leftMs")]
        left_ms: u64,
        #[serde(rename = "savedAtMs")]
        saved_at_ms: u64,
    },
    Paused {
        #[serde(rename = "leftMs")]
        left_ms: u64,
    },
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    round: usize,
    on_break: bool,
    state: SavedState,
    active_duration_ms: Option<u64>,
    previous_focus_ms: u64,
}

fn unix_millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis()
        .min(u64::MAX as u128) as u64
}

fn duration_millis(duration: Duration) -> u64 {
    duration.as_millis().min(u64::MAX as u128) as u64
}

impl Countdown {
    fn state_path() -> io::Result<PathBuf> {
        dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .or_else(dirs::config_dir)
            .map(|dir| dir.join("tomate/state.json"))
            .ok_or_else(|| io::Error::other("No state directory"))
    }

    fn snapshot(&self, now: Instant, wall_now: SystemTime) -> Snapshot {
        let state = match self.state {
            State::Ready => SavedState::Ready,
            State::Running { .. } => {
                let left_ms = duration_millis(self.remaining(now));
                if left_ms == 0 {
                    SavedState::Complete
                } else {
                    SavedState::Running {
                        left_ms,
                        saved_at_ms: unix_millis(wall_now),
                    }
                }
            }
            State::Paused(left) => SavedState::Paused {
                left_ms: duration_millis(left),
            },
            State::Complete => SavedState::Complete,
        };
        Snapshot {
            round: self.round,
            on_break: self.on_break,
            state,
            active_duration_ms: self.active_duration.map(duration_millis),
            previous_focus_ms: duration_millis(self.previous_focus),
        }
    }

    fn from_snapshot(
        snapshot: Snapshot,
        minutes: [u8; 3],
        sessions_before_long_break: u8,
        now: Instant,
        wall_now: SystemTime,
    ) -> Self {
        let sessions = (sessions_before_long_break as usize).max(1);
        let mut timer = Self {
            round: snapshot.round.min(sessions - 1),
            on_break: snapshot.on_break,
            state: State::Ready,
            speed: 1,
            minutes,
            sessions_before_long_break: sessions,
            active_duration: snapshot
                .active_duration_ms
                .filter(|&ms| ms > 0)
                .map(Duration::from_millis),
            previous_focus: Duration::from_millis(snapshot.previous_focus_ms),
        };
        timer.state = match snapshot.state {
            SavedState::Ready => {
                timer.active_duration = None;
                State::Ready
            }
            SavedState::Running {
                left_ms,
                saved_at_ms,
            } => {
                let elapsed_ms = unix_millis(wall_now).saturating_sub(saved_at_ms);
                let remaining_ms = left_ms.saturating_sub(elapsed_ms);
                if remaining_ms == 0 {
                    State::Complete
                } else {
                    if timer.active_duration.is_none() {
                        timer.active_duration = Some(timer.duration());
                    }
                    State::Running {
                        since: now,
                        left: Duration::from_millis(remaining_ms),
                    }
                }
            }
            SavedState::Paused { left_ms } => {
                if left_ms == 0 {
                    State::Complete
                } else {
                    if timer.active_duration.is_none() {
                        timer.active_duration = Some(timer.duration());
                    }
                    State::Paused(Duration::from_millis(left_ms))
                }
            }
            SavedState::Complete => State::Complete,
        };
        timer
    }

    fn write(&self, path: &Path, now: Instant, wall_now: SystemTime) -> io::Result<()> {
        let dir = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing state directory"))?;
        fs::create_dir_all(dir)?;
        let file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(file.as_file(), &self.snapshot(now, wall_now))?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }

    fn read(
        path: &Path,
        minutes: [u8; 3],
        sessions_before_long_break: u8,
        now: Instant,
        wall_now: SystemTime,
    ) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut timer = Self::default();
                timer.set_minutes(minutes);
                timer.set_sessions_before_long_break(sessions_before_long_break);
                return Ok(timer);
            }
            result => result?,
        };
        let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
        Ok(Self::from_snapshot(
            snapshot,
            minutes,
            sessions_before_long_break,
            now,
            wall_now,
        ))
    }

    pub fn save(&self, now: Instant) -> io::Result<()> {
        self.write(&Self::state_path()?, now, SystemTime::now())
    }

    pub fn clear_saved() -> io::Result<()> {
        match fs::remove_file(Self::state_path()?) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    pub fn load(minutes: [u8; 3], sessions_before_long_break: u8) -> Self {
        Self::state_path()
            .and_then(|path| {
                Self::read(
                    &path,
                    minutes,
                    sessions_before_long_break,
                    Instant::now(),
                    SystemTime::now(),
                )
            })
            .unwrap_or_else(|error| {
                eprintln!("Could not load timer state, starting fresh: {error}");
                let mut timer = Self::default();
                timer.set_minutes(minutes);
                timer.set_sessions_before_long_break(sessions_before_long_break);
                timer
            })
    }

    pub fn update(&mut self, action: Option<Action>, now: Instant) -> Update {
        let was_complete = self.complete();
        if let Some(action) = action {
            self.apply(action, now);
        }
        let delay = self.tick(now);
        Update {
            delay,
            just_completed: !was_complete && self.complete(),
        }
    }

    fn break_minutes(&self) -> u64 {
        self.minutes[if self.round + 1 >= self.sessions_before_long_break {
            2
        } else {
            1
        }] as u64
    }

    pub fn set_minutes(&mut self, minutes: [u8; 3]) {
        self.minutes = minutes;
    }

    pub fn set_sessions_before_long_break(&mut self, sessions: u8) {
        self.sessions_before_long_break = (sessions as usize).max(1);
        self.round = self.round.min(self.sessions_before_long_break - 1);
    }

    pub fn sessions_before_long_break(&self) -> usize {
        self.sessions_before_long_break
    }

    pub fn label(&self) -> &'static str {
        match (self.on_break, self.round) {
            (false, _) => "Focus",
            (true, r) if r + 1 >= self.sessions_before_long_break => "Long break",
            _ => "Short break",
        }
    }

    pub fn next_label(&self) -> &'static str {
        let mut next = Self {
            round: self.round,
            on_break: self.on_break,
            sessions_before_long_break: self.sessions_before_long_break,
            ..Default::default()
        };
        next.advance();
        next.label()
    }

    fn duration(&self) -> Duration {
        self.active_duration.unwrap_or_else(|| {
            Duration::from_secs(
                60 * if self.on_break {
                    self.break_minutes()
                } else {
                    self.minutes[0] as u64
                },
            )
        })
    }

    pub fn speed(&self) -> u32 {
        self.speed
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        match self.state {
            State::Ready => self.duration(),
            State::Running { since, left } => {
                left.saturating_sub(now.saturating_duration_since(since) * self.speed)
            }
            State::Paused(left) => left,
            State::Complete => Duration::ZERO,
        }
    }

    pub fn display_time(&self, now: Instant) -> String {
        let seconds = self.remaining(now).as_nanos().div_ceil(1_000_000_000);
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }

    pub fn progress(&self, now: Instant) -> f32 {
        1. - self.remaining(now).as_secs_f32() / self.duration().as_secs_f32()
    }

    pub fn cycle_progress(&self, now: Instant) -> f32 {
        let duration = self.duration().as_secs_f32();
        let (focus, rest) = if self.on_break {
            (self.previous_focus.as_secs_f32(), duration)
        } else {
            (duration, self.break_minutes() as f32 * 60.)
        };
        let elapsed =
            if self.on_break { focus } else { 0. } + duration - self.remaining(now).as_secs_f32();
        self.round as f32 + elapsed / (focus + rest)
    }

    pub fn running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    pub fn can_reset(&self) -> bool {
        matches!(self.state, State::Running { .. } | State::Paused(_))
    }

    pub fn primary_label(&self) -> &'static str {
        match self.state {
            State::Running { .. } => "Pause",
            State::Paused(_) => "Resume",
            _ => "Start",
        }
    }

    pub fn complete(&self) -> bool {
        matches!(self.state, State::Complete)
    }

    fn advance(&mut self) {
        if self.on_break {
            self.round = (self.round + 1) % self.sessions_before_long_break;
        } else {
            self.previous_focus = self.duration();
        }
        self.on_break = !self.on_break;
    }

    fn tick(&mut self, now: Instant) -> Option<Duration> {
        if !self.running() {
            return None;
        };
        let left = self.remaining(now);
        if left.is_zero() {
            self.state = State::Complete;
            return None;
        }
        // Wake when the displayed second changes, even after a fractional pause.
        let nanos = match left.subsec_nanos() {
            0 => 1_000_000_000,
            n => n,
        };
        Some(Duration::from_nanos(nanos.div_ceil(self.speed).into()))
    }

    fn apply(&mut self, action: Action, now: Instant) {
        self.tick(now);
        if self.complete() != (action == Action::Confirm) {
            return;
        }
        self.state = match action {
            Action::CycleSpeed | Action::ResetSpeed => {
                let left = self.remaining(now);
                self.speed = if action == Action::ResetSpeed || self.speed == 16 {
                    1
                } else {
                    self.speed * 2
                };
                if self.running() {
                    self.state = State::Running { since: now, left };
                }
                return;
            }
            Action::Reset => {
                self.active_duration = None;
                State::Ready
            }
            Action::SubtractMinute => {
                if !self.can_reset() {
                    return;
                }
                let left = self.remaining(now).saturating_sub(Duration::from_secs(60));
                if left.is_zero() {
                    State::Complete
                } else if self.running() {
                    State::Running { since: now, left }
                } else {
                    State::Paused(left)
                }
            }
            Action::Skip | Action::Confirm => {
                self.advance();
                self.active_duration = None;
                State::Running {
                    since: now,
                    left: self.duration(),
                }
            }
            Action::Toggle if self.running() => State::Paused(self.remaining(now)),
            Action::Toggle => State::Running {
                since: now,
                left: self.remaining(now),
            },
        };
        if self.running() {
            self.active_duration = Some(self.duration());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn pause_preserves_fractional_time_and_resume_realigns_ticks() {
        let mut timer = Countdown::default();
        let start = Instant::now();
        timer.apply(Toggle, start);
        timer.apply(Toggle, start + Duration::from_millis(1250));
        let later = start + Duration::from_secs(500);
        assert_eq!(timer.remaining(later), Duration::from_millis(1_498_750));
        assert_eq!(timer.tick(later), None);
        timer.apply(Toggle, later);
        assert_eq!(timer.tick(later), Some(Duration::from_millis(750)));
        assert_eq!(
            timer.remaining(later + Duration::from_millis(750)),
            Duration::from_secs(1498)
        );
    }

    #[test]
    fn reset_preserves_the_current_break_and_round() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        for _ in 0..3 {
            timer.apply(Skip, now);
        }
        timer.apply(Reset, now + Duration::from_secs(15));
        assert_eq!(timer.round, 1);
        assert_eq!(timer.label(), "Short break");
        assert_eq!(timer.remaining(now), Duration::from_secs(300));
        assert!(!timer.can_reset());
        assert!(!timer.running());
    }

    #[test]
    fn skip_starts_each_session_and_wraps_after_long_break() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        for minutes in [5, 25, 5, 25, 5, 25, 15, 25] {
            timer.apply(Skip, now);
            assert!(timer.running());
            assert_eq!(timer.remaining(now), Duration::from_secs(minutes * 60));
        }
        assert_eq!(timer.cycle_progress(now), 0.);
    }

    #[test]
    fn overdue_timer_waits_for_confirmation_and_advances_once() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        timer.apply(Toggle, now);
        let later = now + Duration::from_secs(2000);
        timer.apply(Skip, later);
        assert!(timer.complete());
        assert_eq!(timer.progress(later), 1.);
        assert_eq!(timer.next_label(), "Short break");
        timer.apply(Confirm, later);
        timer.apply(Confirm, later);
        assert_eq!(timer.label(), "Short break");
        assert!(timer.running());
        assert_eq!(timer.remaining(later), Duration::from_secs(300));
        assert_eq!(timer.tick(later + Duration::from_secs(300)), None);
        assert!(timer.complete());
        assert_eq!(timer.cycle_progress(later + Duration::from_secs(300)), 1.);
    }

    #[test]
    fn chime_only_on_natural_completion_once_per_session() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        assert!(!timer.update(Some(Skip), now).just_completed);
        let end = now + Duration::from_secs(300);
        assert!(timer.update(None, end).just_completed);
        for action in [None, Some(Toggle), Some(Reset), Some(Skip), Some(Confirm)] {
            assert!(!timer.update(action, end).just_completed);
        }
        let next_end = end + Duration::from_secs(1500);
        assert!(timer.update(Some(Reset), next_end).just_completed);
        assert!(!timer.update(None, next_end).just_completed);
    }

    #[test]
    fn duration_edits_preserve_the_running_session() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        timer.set_minutes([99, 1, 15]);
        timer.apply(Toggle, now);
        timer.set_minutes([9, 1, 15]);
        assert_eq!(timer.remaining(now), Duration::from_secs(99 * 60));
        timer.apply(Reset, now);
        assert_eq!(timer.remaining(now), Duration::from_secs(9 * 60));
    }

    #[test]
    fn developer_shortcut_preserves_pause_and_triggers_completion() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        timer.set_minutes([2, 5, 15]);
        timer.apply(Toggle, now);
        timer.apply(Toggle, now);
        timer.apply(SubtractMinute, now);
        assert!(!timer.running());
        assert_eq!(timer.remaining(now), Duration::from_secs(60));
        assert!(timer.update(Some(SubtractMinute), now).just_completed);
    }

    #[test]
    fn saving_while_paused_keeps_the_original_focus_duration_for_cycle_progress() {
        let now = Instant::now();
        let mut timer = Countdown::default();
        timer.apply(Toggle, now);
        timer.apply(Toggle, now);
        timer.set_minutes([50, 10, 20]);
        assert_eq!(timer.remaining(now), Duration::from_secs(1500));
        timer.apply(Skip, now);
        assert_eq!(timer.remaining(now), Duration::from_secs(600));
        assert_eq!(timer.cycle_progress(now), 25. / 35.);
    }

    #[test]
    fn speed_cycles_without_starting_a_ready_timer() {
        let mut timer = Countdown::default();
        let now = Instant::now();
        for expected in [2, 4, 8, 16, 1] {
            assert_eq!(timer.update(Some(CycleSpeed), now).delay, None);
            assert_eq!(timer.speed(), expected);
            assert_eq!(timer.display_time(now), "25:00");
        }
    }

    #[test]
    fn speed_changes_preserve_time_and_reschedule_fractional_ticks() {
        let mut timer = Countdown::default();
        let start = Instant::now();
        timer.apply(Toggle, start);
        let change = start + Duration::from_millis(250);
        let before = timer.remaining(change);
        assert_eq!(
            timer.update(Some(CycleSpeed), change).delay,
            Some(Duration::from_millis(375))
        );
        assert_eq!(timer.remaining(change), before);
        let pause = change + Duration::from_secs(1);
        timer.apply(Toggle, pause);
        timer.apply(CycleSpeed, pause);
        let resume = pause + Duration::from_secs(20);
        assert_eq!(timer.remaining(resume), before - Duration::from_secs(2));
        timer.apply(Toggle, resume);
        let reset = resume + Duration::from_secs(1);
        timer.apply(ResetSpeed, reset);
        assert_eq!(timer.speed(), 1);
        assert_eq!(
            timer.remaining(reset + Duration::from_secs(1)),
            before - Duration::from_secs(7)
        );
    }

    #[test]
    fn accelerated_completion_fires_once_and_speed_carries_over() {
        let mut timer = Countdown::default();
        timer.set_minutes([1, 5, 15]);
        let start = Instant::now();
        for _ in 0..4 {
            timer.apply(CycleSpeed, start);
        }
        assert_eq!(
            timer.update(Some(Toggle), start).delay,
            Some(Duration::from_micros(62_500))
        );
        let end = start + Duration::from_millis(3750);
        assert!(timer.update(None, end).just_completed);
        assert!(!timer.update(None, end).just_completed);
        timer.apply(Confirm, end);
        timer.apply(SubtractMinute, end);
        assert_eq!(timer.display_time(end + Duration::from_secs(1)), "03:44");
    }

    #[test]
    fn running_timer_persists_and_accounts_for_elapsed_wall_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tomate/state.json");
        let start = Instant::now();
        let wall_start = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut timer = Countdown::default();
        timer.apply(Toggle, start);
        timer
            .write(&path, start + Duration::from_secs(60), wall_start)
            .unwrap();

        let restored_at = Instant::now();
        let wall_later = wall_start + Duration::from_secs(120);
        let restored = Countdown::read(&path, [25, 5, 15], 4, restored_at, wall_later).unwrap();
        assert!(restored.running());
        assert_eq!(restored.label(), "Focus");
        assert_eq!(restored.remaining(restored_at), Duration::from_secs(22 * 60));
    }

    #[test]
    fn running_timer_that_finishes_while_closed_restores_as_complete() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let start = Instant::now();
        let wall_start = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut timer = Countdown::default();
        timer.set_minutes([1, 5, 15]);
        timer.apply(Toggle, start);
        timer.write(&path, start, wall_start).unwrap();

        let restored_at = Instant::now();
        let restored = Countdown::read(
            &path,
            [1, 5, 15],
            4,
            restored_at,
            wall_start + Duration::from_secs(120),
        )
        .unwrap();
        assert!(restored.complete());
        assert_eq!(restored.remaining(restored_at), Duration::ZERO);
        assert_eq!(restored.next_label(), "Short break");
    }

    #[test]
    fn paused_timer_persists_without_elapsing_and_keeps_cycle_progress() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let now = Instant::now();
        let wall_start = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut timer = Countdown::default();
        timer.apply(Toggle, now);
        timer.apply(Skip, now);
        timer.apply(Toggle, now + Duration::from_secs(60));
        timer.write(&path, now + Duration::from_secs(60), wall_start).unwrap();

        let restored_at = Instant::now();
        let restored = Countdown::read(
            &path,
            [50, 10, 20],
            4,
            restored_at,
            wall_start + Duration::from_secs(3600),
        )
        .unwrap();
        assert!(!restored.running());
        assert!(restored.can_reset());
        assert_eq!(restored.label(), "Short break");
        assert_eq!(restored.remaining(restored_at), Duration::from_secs(240));
        assert!((restored.cycle_progress(restored_at) - 26. / 30.).abs() < 1e-5);
    }

    #[test]
    fn missing_and_corrupt_state_files_are_handled_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let now = Instant::now();
        let wall = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let fresh = Countdown::read(&path, [30, 6, 18], 4, now, wall).unwrap();
        assert!(!fresh.running());
        assert_eq!(fresh.remaining(now), Duration::from_secs(30 * 60));

        fs::write(&path, "not valid json").unwrap();
        assert!(Countdown::read(&path, [25, 5, 15], 4, now, wall).is_err());
    }

    #[test]
    fn configurable_sessions_before_long_break() {
        let mut timer = Countdown::default();
        timer.set_sessions_before_long_break(2);
        let now = Instant::now();
        for (expected_label, expected_minutes) in [
            ("Short break", 5),
            ("Focus", 25),
            ("Long break", 15),
            ("Focus", 25),
        ] {
            timer.apply(Skip, now);
            assert_eq!(timer.label(), expected_label);
            assert_eq!(timer.remaining(now), Duration::from_secs(expected_minutes * 60));
        }
    }
}

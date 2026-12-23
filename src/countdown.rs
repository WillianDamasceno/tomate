use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Toggle,
    Reset,
    Skip,
    Confirm,
}

#[derive(Default, Debug)]
enum State {
    #[default]
    Ready,
    Running(Instant),
    Paused(Duration),
    Complete,
}

#[derive(Default, Debug)]
pub struct Countdown {
    // Each round pairs a focus session with its following break.
    round: usize,
    on_break: bool,
    state: State,
}

pub struct Update {
    pub delay: Option<Duration>,
    pub just_completed: bool,
}

impl Countdown {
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
        if self.round == 3 { 15 } else { 5 }
    }

    pub fn label(&self) -> &'static str {
        match (self.on_break, self.round) {
            (false, _) => "Focus",
            (true, 3) => "Long break",
            _ => "Short break",
        }
    }

    pub fn next_label(&self) -> &'static str {
        let mut next = Self {
            round: self.round,
            on_break: self.on_break,
            ..Default::default()
        };
        next.advance();
        next.label()
    }

    fn duration(&self) -> Duration {
        Duration::from_secs(
            60 * if self.on_break {
                self.break_minutes()
            } else {
                25
            },
        )
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        match self.state {
            State::Ready => self.duration(),
            State::Running(deadline) => deadline.saturating_duration_since(now),
            State::Paused(left) => left,
            State::Complete => Duration::ZERO,
        }
    }

    pub fn progress(&self, now: Instant) -> f32 {
        1. - self.remaining(now).as_secs_f32() / self.duration().as_secs_f32()
    }

    pub fn cycle_progress(&self, now: Instant) -> f32 {
        let total = (25 + self.break_minutes()) as f32 * 60.;
        let elapsed = if self.on_break { 1500. } else { 0. }
            + (self.duration() - self.remaining(now)).as_secs_f32();
        self.round as f32 + elapsed / total
    }

    pub fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }

    pub fn can_reset(&self) -> bool {
        matches!(self.state, State::Running(_) | State::Paused(_))
    }

    pub fn primary_label(&self) -> &'static str {
        match self.state {
            State::Running(_) => "Pause",
            State::Paused(_) => "Resume",
            _ => "Start",
        }
    }

    pub fn complete(&self) -> bool {
        matches!(self.state, State::Complete)
    }

    fn advance(&mut self) {
        if self.on_break {
            self.round = (self.round + 1) % 4;
        }
        self.on_break = !self.on_break;
    }

    fn tick(&mut self, now: Instant) -> Option<Duration> {
        let State::Running(deadline) = self.state else {
            return None;
        };
        let left = deadline.saturating_duration_since(now);
        if left.is_zero() {
            self.state = State::Complete;
            return None;
        }
        // Wake when the displayed second changes, even after a fractional pause.
        let nanos = left.subsec_nanos();
        Some(if nanos == 0 {
            Duration::from_secs(1)
        } else {
            Duration::from_nanos(nanos.into())
        })
    }

    fn apply(&mut self, action: Action, now: Instant) {
        self.tick(now);
        if self.complete() != (action == Action::Confirm) {
            return;
        }
        self.state = match action {
            Action::Reset => State::Ready,
            Action::Skip | Action::Confirm => {
                self.advance();
                State::Running(now + self.duration())
            }
            Action::Toggle if self.running() => State::Paused(self.remaining(now)),
            Action::Toggle => State::Running(now + self.remaining(now)),
        };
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
}

//! Countdown, stopwatch and "Brake Time" (pomodoro) state.
//!
//! Live runs use the monotonic clock; wall-clock deadlines are persisted so a
//! run can be recovered after a restart, exactly like the QML version.

use crate::clock::now_ms;
use crate::settings::{parse_count, Settings};
use std::time::{Duration, Instant};

pub const MAX_DURATION_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Countdown,
    Stopwatch,
    Pomodoro,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Countdown => "countdown",
            Mode::Stopwatch => "stopwatch",
            Mode::Pomodoro => "pomodoro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running,
    Paused,
    Completed,
}

impl Phase {
    fn key(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Running => "running",
            Phase::Paused => "paused",
            Phase::Completed => "completed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PomoPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

impl PomoPhase {
    pub fn key(self) -> &'static str {
        match self {
            PomoPhase::Focus => "focus",
            PomoPhase::ShortBreak => "shortBreak",
            PomoPhase::LongBreak => "longBreak",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            PomoPhase::Focus => "Focus",
            PomoPhase::ShortBreak => "Short break",
            PomoPhase::LongBreak => "Long break",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEvent {
    CountdownCompleted,
    FocusSessionCompleted,
}

#[derive(Debug)]
pub struct Timer {
    pub mode: Mode,
    // Countdown
    pub duration_ms: i64,
    pub phase: Phase,
    paused_remaining_ms: i64,
    deadline: Option<Instant>,
    deadline_epoch_ms: i64,
    // Stopwatch
    pub stopwatch_phase: Phase,
    stopwatch_base_ms: i64,
    stopwatch_started: Option<Instant>,
    stopwatch_started_epoch_ms: i64,
    // Brake Time
    pub pomo_phase: PomoPhase,
    pub pomo_state: Phase,
    pub focus_ms: i64,
    pub short_break_ms: i64,
    pub long_break_ms: i64,
    pub long_break_interval: i64,
    pub completed_focus_sessions: i64,
    focus_since_long_break: i64,
    pomo_paused_remaining_ms: i64,
    pomo_deadline: Option<Instant>,
    pomo_deadline_epoch_ms: i64,
}

fn stored_int(s: &Settings, key: &str, fallback: i64, max: i64) -> i64 {
    parse_count(s.get(key).unwrap_or(""), max as u64)
        .map(|v| v as i64)
        .unwrap_or(fallback)
}

fn remaining_until(deadline: Option<Instant>) -> i64 {
    deadline
        .map(|d| d.saturating_duration_since(Instant::now()).as_millis() as i64)
        .unwrap_or(0)
}

pub fn format_time(ms: i64) -> String {
    let total = ((ms.max(0) + 999) / 1000) as i64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_stopwatch(ms: i64) -> String {
    let tenths_total = ms.max(0) / 100;
    let tenths = tenths_total % 10;
    let total = tenths_total / 10;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{tenths}")
    } else {
        format!("{m:02}:{s:02}.{tenths}")
    }
}

impl Timer {
    pub fn restore(s: &Settings) -> Self {
        let duration_ms = stored_int(s, "countdownDurationMs", 5 * 60_000, MAX_DURATION_MS);
        let mode = match s.get("timerMode").unwrap_or("") {
            "stopwatch" => Mode::Stopwatch,
            "pomodoro" => Mode::Pomodoro,
            _ => Mode::Countdown,
        };
        let brake = |new_key: &str, legacy_key: &str, fallback_ms: i64| {
            let stored = stored_int(s, new_key, 0, MAX_DURATION_MS);
            if stored >= 1000 {
                return stored;
            }
            let fallback_min = (fallback_ms + 59_999) / 60_000;
            let mut minutes = stored_int(s, legacy_key, fallback_min, 24 * 60);
            if minutes < 1 {
                minutes = fallback_min;
            }
            (minutes * 60_000).clamp(1000, MAX_DURATION_MS)
        };
        let mut t = Timer {
            mode,
            duration_ms,
            phase: Phase::Idle,
            paused_remaining_ms: duration_ms,
            deadline: None,
            deadline_epoch_ms: 0,
            stopwatch_phase: Phase::Idle,
            stopwatch_base_ms: 0,
            stopwatch_started: None,
            stopwatch_started_epoch_ms: 0,
            pomo_phase: PomoPhase::Focus,
            pomo_state: Phase::Idle,
            focus_ms: brake("brakeFocusDurationMs", "pomodoroFocusMinutes", 25 * 60_000),
            short_break_ms: brake("brakeShortBreakDurationMs", "pomodoroShortBreakMinutes", 5 * 60_000),
            long_break_ms: brake("brakeLongBreakDurationMs", "pomodoroLongBreakMinutes", 15 * 60_000),
            long_break_interval: stored_int(s, "pomodoroLongBreakInterval", 4, 12).max(1),
            completed_focus_sessions: 0,
            focus_since_long_break: 0,
            pomo_paused_remaining_ms: 0,
            pomo_deadline: None,
            pomo_deadline_epoch_ms: 0,
        };

        // Stopwatch.
        let max_sw = (100.0 * 365.25 * 24.0 * 3600.0 * 1000.0) as i64;
        t.stopwatch_base_ms = stored_int(s, "stopwatchElapsedMs", 0, max_sw);
        let sw_start = stored_int(s, "stopwatchStartedEpochMs", 0, i64::MAX / 2);
        match s.get("stopwatchPhase").unwrap_or("") {
            "running" if sw_start > 0 => {
                t.stopwatch_base_ms += (now_ms() - sw_start).max(0);
                t.stopwatch_phase = Phase::Running;
                t.stopwatch_started = Some(Instant::now());
                t.stopwatch_started_epoch_ms = now_ms();
            }
            "paused" => t.stopwatch_phase = Phase::Paused,
            _ => t.stopwatch_base_ms = 0,
        }

        // Brake Time.
        t.pomo_phase = match s.get("pomodoroPhase").unwrap_or("") {
            "shortBreak" => PomoPhase::ShortBreak,
            "longBreak" => PomoPhase::LongBreak,
            _ => PomoPhase::Focus,
        };
        t.completed_focus_sessions = stored_int(s, "pomodoroCompletedFocusSessions", 0, 1_000_000_000);
        t.focus_since_long_break = stored_int(s, "pomodoroFocusSessionsSinceLongBreak", 0, 1_000_000_000)
            .min(t.long_break_interval);
        let phase_ms = t.pomo_phase_duration();
        let stored_remaining = stored_int(s, "pomodoroPausedRemainingMs", phase_ms, phase_ms);
        match s.get("pomodoroRunState").unwrap_or("") {
            "running" => {
                let deadline = stored_int(s, "pomodoroDeadlineEpochMs", 0, i64::MAX / 2);
                let wall_remaining = deadline - now_ms();
                if deadline > 0 && wall_remaining <= 0 {
                    // Reconcile exactly one overdue phase, without dialogue.
                    t.pomo_state = Phase::Running;
                    t.complete_pomo_phase(false);
                } else if deadline > 0 {
                    t.begin_pomo(stored_remaining.min(wall_remaining).max(1));
                } else {
                    t.pomo_paused_remaining_ms = phase_ms;
                }
            }
            "paused" => {
                t.pomo_state = Phase::Paused;
                t.pomo_paused_remaining_ms = stored_remaining.max(1);
            }
            _ => t.pomo_paused_remaining_ms = phase_ms,
        }

        // Countdown.
        let stored_remaining = stored_int(s, "countdownPausedRemainingMs", duration_ms, duration_ms);
        match s.get("countdownPhase").unwrap_or("") {
            "running" => {
                let deadline = stored_int(s, "countdownDeadlineEpochMs", 0, i64::MAX / 2);
                let wall_remaining = deadline - now_ms();
                if deadline <= 0 {
                    t.phase = Phase::Idle;
                } else if wall_remaining <= 0 {
                    t.phase = Phase::Completed;
                    t.paused_remaining_ms = 0;
                } else {
                    t.begin_countdown(duration_ms.min(wall_remaining));
                }
            }
            "paused" if stored_remaining <= 0 => {
                t.phase = Phase::Completed;
                t.paused_remaining_ms = 0;
            }
            "paused" => {
                t.phase = Phase::Paused;
                t.paused_remaining_ms = stored_remaining;
            }
            "completed" => {
                t.phase = Phase::Completed;
                t.paused_remaining_ms = 0;
            }
            _ => {}
        }
        t
    }

    pub fn persist(&self, s: &mut Settings) {
        s.set("countdownDurationMs", self.duration_ms.to_string());
        s.set("countdownPhase", self.phase.key());
        s.set("countdownPausedRemainingMs", self.paused_remaining_ms.to_string());
        s.set(
            "countdownDeadlineEpochMs",
            if self.phase == Phase::Running { self.deadline_epoch_ms.to_string() } else { String::new() },
        );
        s.set("timerMode", self.mode.key());
        s.set("stopwatchPhase", self.stopwatch_phase.key());
        s.set("stopwatchElapsedMs", self.stopwatch_base_ms.to_string());
        s.set(
            "stopwatchStartedEpochMs",
            if self.stopwatch_phase == Phase::Running {
                self.stopwatch_started_epoch_ms.to_string()
            } else {
                String::new()
            },
        );
        s.set("brakeFocusDurationMs", self.focus_ms.to_string());
        s.set("brakeShortBreakDurationMs", self.short_break_ms.to_string());
        s.set("brakeLongBreakDurationMs", self.long_break_ms.to_string());
        s.set("pomodoroFocusMinutes", ((self.focus_ms + 59_999) / 60_000).to_string());
        s.set("pomodoroShortBreakMinutes", ((self.short_break_ms + 59_999) / 60_000).to_string());
        s.set("pomodoroLongBreakMinutes", ((self.long_break_ms + 59_999) / 60_000).to_string());
        s.set("pomodoroLongBreakInterval", self.long_break_interval.to_string());
        s.set("pomodoroPhase", self.pomo_phase.key());
        s.set("pomodoroRunState", self.pomo_state.key());
        s.set("pomodoroCompletedFocusSessions", self.completed_focus_sessions.to_string());
        s.set("pomodoroFocusSessionsSinceLongBreak", self.focus_since_long_break.to_string());
        s.set("pomodoroPausedRemainingMs", self.pomo_paused_remaining_ms.to_string());
        s.set(
            "pomodoroDeadlineEpochMs",
            if self.pomo_state == Phase::Running { self.pomo_deadline_epoch_ms.to_string() } else { String::new() },
        );
    }

    // ---- derived values ---------------------------------------------------

    pub fn remaining_ms(&self) -> i64 {
        match self.phase {
            Phase::Running => remaining_until(self.deadline),
            Phase::Paused => self.paused_remaining_ms,
            Phase::Completed => 0,
            Phase::Idle => self.duration_ms,
        }
    }

    pub fn stopwatch_elapsed_ms(&self) -> i64 {
        match self.stopwatch_started {
            Some(start) if self.stopwatch_phase == Phase::Running => {
                self.stopwatch_base_ms + start.elapsed().as_millis() as i64
            }
            _ => self.stopwatch_base_ms,
        }
    }

    pub fn pomo_duration_for(&self, phase: PomoPhase) -> i64 {
        match phase {
            PomoPhase::Focus => self.focus_ms,
            PomoPhase::ShortBreak => self.short_break_ms,
            PomoPhase::LongBreak => self.long_break_ms,
        }
    }

    pub fn pomo_phase_duration(&self) -> i64 {
        self.pomo_duration_for(self.pomo_phase)
    }

    pub fn pomo_remaining_ms(&self) -> i64 {
        match self.pomo_state {
            Phase::Running => remaining_until(self.pomo_deadline),
            Phase::Paused => self.pomo_paused_remaining_ms,
            _ => self.pomo_phase_duration(),
        }
    }

    pub fn pomo_progress(&self) -> f64 {
        let total = self.pomo_phase_duration();
        if total <= 0 {
            return 0.0;
        }
        (1.0 - self.pomo_remaining_ms() as f64 / total as f64).clamp(0.0, 1.0)
    }

    pub fn time_text(&self) -> String {
        self.time_text_for(self.mode)
    }

    pub fn time_text_for(&self, mode: Mode) -> String {
        match mode {
            Mode::Stopwatch => format_stopwatch(self.stopwatch_elapsed_ms()),
            Mode::Pomodoro => format_time(self.pomo_remaining_ms()),
            Mode::Countdown => format_time(self.remaining_ms()),
        }
    }

    pub fn break_message_visible(&self, mode: Mode) -> bool {
        (mode == Mode::Countdown && self.phase == Phase::Completed)
            || (mode == Mode::Pomodoro && self.pomo_phase != PomoPhase::Focus)
    }

    pub fn status_text(&self) -> String {
        match self.mode {
            Mode::Stopwatch => match self.stopwatch_phase {
                Phase::Running => "Stopwatch running".into(),
                Phase::Paused => "Stopwatch paused".into(),
                _ => "Stopwatch ready".into(),
            },
            Mode::Pomodoro => format!(
                "Brake Time · {} · {}",
                self.pomo_phase.label(),
                match self.pomo_state {
                    Phase::Running => "In progress",
                    Phase::Paused => "Paused",
                    _ => "Ready",
                }
            ),
            Mode::Countdown => match self.phase {
                Phase::Running => "Counting down".into(),
                Phase::Paused => "Paused".into(),
                Phase::Completed => "Time is up".into(),
                Phase::Idle => "Ready when you are".into(),
            },
        }
    }

    /// Whether anything is ticking (the UI only redraws while this is true).
    pub fn anything_running(&self) -> bool {
        self.phase == Phase::Running
            || self.stopwatch_phase == Phase::Running
            || self.pomo_state == Phase::Running
    }

    /// Earliest moment a countdown or Brake Time phase will expire.
    pub fn next_expiry(&self) -> Option<Duration> {
        let mut best: Option<Duration> = None;
        for deadline in [
            (self.phase == Phase::Running).then_some(self.deadline).flatten(),
            (self.pomo_state == Phase::Running).then_some(self.pomo_deadline).flatten(),
        ]
        .into_iter()
        .flatten()
        {
            let wait = deadline.saturating_duration_since(Instant::now());
            best = Some(best.map_or(wait, |b| b.min(wait)));
        }
        best
    }

    // ---- countdown ---------------------------------------------------------

    fn begin_countdown(&mut self, remaining: i64) {
        let remaining = remaining.clamp(0, MAX_DURATION_MS);
        self.phase = Phase::Running;
        self.paused_remaining_ms = remaining;
        self.deadline = Some(Instant::now() + Duration::from_millis(remaining as u64));
        self.deadline_epoch_ms = now_ms() + remaining;
    }

    pub fn start(&mut self) -> Vec<TimerEvent> {
        match self.phase {
            Phase::Running => {}
            Phase::Paused => self.begin_countdown(self.paused_remaining_ms),
            _ => self.begin_countdown(self.duration_ms),
        }
        self.refresh()
    }

    pub fn pause(&mut self) -> Vec<TimerEvent> {
        if self.phase != Phase::Running {
            return Vec::new();
        }
        let events = self.refresh();
        if self.phase != Phase::Running {
            return events;
        }
        self.paused_remaining_ms = self.remaining_ms().max(1);
        self.phase = Phase::Paused;
        self.deadline = None;
        events
    }

    pub fn reset(&mut self) {
        self.phase = Phase::Idle;
        self.paused_remaining_ms = self.duration_ms;
        self.deadline = None;
    }

    pub fn can_edit_duration(&self) -> bool {
        self.phase != Phase::Running
    }

    pub fn set_duration(&mut self, value: i64) {
        if !self.can_edit_duration() {
            return;
        }
        self.duration_ms = value.clamp(0, MAX_DURATION_MS);
        if self.phase == Phase::Completed {
            self.phase = Phase::Idle;
        }
        self.paused_remaining_ms = self.duration_ms;
    }

    // ---- stopwatch ---------------------------------------------------------

    pub fn start_stopwatch(&mut self) {
        if self.stopwatch_phase == Phase::Running {
            return;
        }
        self.stopwatch_phase = Phase::Running;
        self.stopwatch_started = Some(Instant::now());
        self.stopwatch_started_epoch_ms = now_ms();
    }

    pub fn pause_stopwatch(&mut self) {
        if self.stopwatch_phase != Phase::Running {
            return;
        }
        self.stopwatch_base_ms = self.stopwatch_elapsed_ms();
        self.stopwatch_phase = Phase::Paused;
        self.stopwatch_started = None;
    }

    pub fn reset_stopwatch(&mut self) {
        self.stopwatch_phase = Phase::Idle;
        self.stopwatch_base_ms = 0;
        self.stopwatch_started = None;
    }

    // ---- Brake Time ----------------------------------------------------------

    fn begin_pomo(&mut self, remaining: i64) {
        let remaining = remaining.max(1);
        self.pomo_state = Phase::Running;
        self.pomo_paused_remaining_ms = remaining;
        self.pomo_deadline = Some(Instant::now() + Duration::from_millis(remaining as u64));
        self.pomo_deadline_epoch_ms = now_ms() + remaining;
    }

    pub fn start_pomo(&mut self) {
        match self.pomo_state {
            Phase::Running => {}
            Phase::Paused => self.begin_pomo(self.pomo_paused_remaining_ms),
            _ => self.begin_pomo(self.pomo_phase_duration()),
        }
    }

    pub fn pause_pomo(&mut self) -> Vec<TimerEvent> {
        if self.pomo_state != Phase::Running {
            return Vec::new();
        }
        let events = self.refresh();
        if self.pomo_state != Phase::Running {
            return events;
        }
        self.pomo_paused_remaining_ms = self.pomo_remaining_ms().max(1);
        self.pomo_state = Phase::Paused;
        self.pomo_deadline = None;
        events
    }

    pub fn reset_pomo_phase(&mut self) {
        self.pomo_state = Phase::Idle;
        self.pomo_paused_remaining_ms = self.pomo_phase_duration();
        self.pomo_deadline = None;
    }

    fn complete_pomo_phase(&mut self, live: bool) -> Option<TimerEvent> {
        if self.pomo_state != Phase::Running {
            return None;
        }
        let completed_focus = self.pomo_phase == PomoPhase::Focus;
        if completed_focus {
            self.completed_focus_sessions += 1;
            self.focus_since_long_break += 1;
            if self.focus_since_long_break >= self.long_break_interval {
                self.pomo_phase = PomoPhase::LongBreak;
                self.focus_since_long_break = 0;
            } else {
                self.pomo_phase = PomoPhase::ShortBreak;
            }
        } else {
            self.pomo_phase = PomoPhase::Focus;
        }
        self.pomo_state = Phase::Idle;
        self.pomo_deadline = None;
        self.pomo_paused_remaining_ms = self.pomo_phase_duration();
        (live && completed_focus).then_some(TimerEvent::FocusSessionCompleted)
    }

    pub fn set_pomo_duration(&mut self, phase: PomoPhase, ms: i64) -> bool {
        if self.pomo_state == Phase::Running {
            return false;
        }
        let next = ms.clamp(1000, MAX_DURATION_MS);
        match phase {
            PomoPhase::Focus => self.focus_ms = next,
            PomoPhase::ShortBreak => self.short_break_ms = next,
            PomoPhase::LongBreak => self.long_break_ms = next,
        }
        if phase == self.pomo_phase && self.pomo_state == Phase::Paused {
            self.pomo_paused_remaining_ms = next;
        }
        true
    }

    pub fn adjust_long_break_interval(&mut self, delta: i64) {
        self.long_break_interval = (self.long_break_interval + delta).clamp(1, 12);
    }

    // ---- shared ------------------------------------------------------------

    pub fn select_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Settle any expired runs. Call whenever `next_expiry` elapses.
    pub fn refresh(&mut self) -> Vec<TimerEvent> {
        let mut events = Vec::new();
        if self.phase == Phase::Running && remaining_until(self.deadline) <= 0 {
            self.phase = Phase::Completed;
            self.paused_remaining_ms = 0;
            self.deadline = None;
            events.push(TimerEvent::CountdownCompleted);
        }
        if self.pomo_state == Phase::Running && remaining_until(self.pomo_deadline) <= 0 {
            if let Some(e) = self.complete_pomo_phase(true) {
                events.push(e);
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_time(300_000), "05:00");
        assert_eq!(format_time(1), "00:01");
        assert_eq!(format_time(3_600_000), "01:00:00");
        assert_eq!(format_stopwatch(61_250), "01:01.2");
        assert_eq!(format_stopwatch(3_600_000), "1:00:00.0");
    }

    #[test]
    fn countdown_completes() {
        let s = Settings::parse("");
        let mut t = Timer::restore(&s);
        t.set_duration(0);
        let events = t.start();
        assert_eq!(events, vec![TimerEvent::CountdownCompleted]);
        assert_eq!(t.phase, Phase::Completed);
        t.set_duration(60_000);
        assert_eq!(t.phase, Phase::Idle);
    }

    #[test]
    fn pomodoro_cycles_to_long_break() {
        let s = Settings::parse("[Momo]\npomodoroLongBreakInterval=2\nbrakeFocusDurationMs=1000\n");
        let mut t = Timer::restore(&s);
        for expected in [PomoPhase::ShortBreak, PomoPhase::Focus, PomoPhase::LongBreak] {
            t.start_pomo();
            t.pomo_deadline = Some(Instant::now());
            t.refresh();
            assert_eq!(t.pomo_phase, expected);
        }
        assert_eq!(t.completed_focus_sessions, 2);
    }

    #[test]
    fn persist_round_trip() {
        let mut s = Settings::parse("");
        let mut t = Timer::restore(&s);
        t.set_duration(90_000);
        t.select_mode(Mode::Stopwatch);
        t.start_stopwatch();
        t.pause_stopwatch();
        t.persist(&mut s);
        let back = Timer::restore(&s);
        assert_eq!(back.duration_ms, 90_000);
        assert_eq!(back.mode, Mode::Stopwatch);
        assert_eq!(back.stopwatch_phase, Phase::Paused);
    }
}

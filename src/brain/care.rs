//! Momo's helpful side: task reminders, break and bedtime reminders, away
//! detection, battery warnings, quick add, rhythm stats and the weekly recap.
//!
//! Everything is deadline-driven through the same `Timers` as the rest of the
//! brain, so none of it costs anything while nothing is due.

use super::{Brain, T};
use crate::clock::{self, now_ms};
use crate::sound::Sound;
use crate::stats::{self, minutes_label};
use crate::tasks::{self, View};
use crate::timer::{Mode, Phase, PomoPhase, TimerEvent};
use chrono::{Duration, Local, NaiveDateTime, Timelike};

/// Re-check long waits at least this often: monotonic timers pause during
/// suspend, wall-clock reminders must not.
const MAX_WAIT_MS: i64 = 5 * 60 * 1000;
const REMIND_BEFORE_MS: i64 = 15 * 60 * 1000;
const MISSED_GRACE_MS: i64 = 10 * 60 * 1000;

const WATER: &[&str] = &[
    "Paani pi le bhai. Hydrated developer = fewer bugs. 💧",
    "Ek glass paani? Main toh pixel hoon, tu toh insaan hai. 💧",
    "Sip sip! Tera brain 75% paani hai, refill kar de. 🌊",
];
const STRETCH: &[&str] = &[
    "Uth ja thoda, stretch kar le. Kursi tujhe miss nahi karegi. 🧘",
    "Shoulders roll kar, neck ghuma. Main wait kar rahi hoon. 🌸",
    "2 minute walk? Tera back thank you bolega. 🚶",
];
const EYES: &[&str] = &[
    "20-20-20: 20 second ke liye 20 feet door dekh. 👀",
    "Aankhon ko break de. Screen kahin nahi bhaag rahi. 👀",
];
const BEDTIME: &[&str] = &[
    "So ja bhai… kal ka tu aaj wale tu ko thank you bolega. 😴",
    "Itni raat? Bugs subah bhi milenge, promise. 🌙",
    "Main toh sleepy ho gayi… tu bhi laptop band kar de na. 😴",
];

fn pick(lines: &[&str]) -> String {
    lines[fastrand::usize(..lines.len())].to_string()
}

fn local_now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// Bedtime window: from `hour` until 05:00. `hour` is 21..=23 or 0..=3.
fn in_bedtime_window(now: NaiveDateTime, hour: u32) -> bool {
    let h = now.hour();
    if hour >= 12 {
        h >= hour || h < 5
    } else {
        h >= hour && h < 5
    }
}

/// The evening a night belongs to, so 1 AM counts as the previous date.
fn night_key(now: NaiveDateTime) -> String {
    let d = if now.hour() < 12 { now.date() - Duration::days(1) } else { now.date() };
    d.format("%Y-%m-%d").to_string()
}

fn ms_until_hour(now: NaiveDateTime, hour: u32) -> i64 {
    let mut target = now.date().and_hms_opt(hour, 0, 0).unwrap_or(now);
    if target <= now {
        target += Duration::days(1);
    }
    (target - now).num_milliseconds().max(1000)
}

pub fn duration_label(ms: i64) -> String {
    minutes_label(((ms.max(0) + 30_000) / 60_000) as u32)
}

impl Brain {
    // ---- settings ---------------------------------------------------------------

    pub fn care_minutes(&self, key: &str, fallback: u64, min: u64, max: u64) -> u64 {
        self.settings.int_or(key, fallback as i64).clamp(min as i64, max as i64) as u64
    }

    pub fn away_minutes(&self) -> u64 {
        self.care_minutes("awayMinutes", 5, 1, 60)
    }

    pub fn bedtime_hour(&self) -> u32 {
        let h = self.settings.int_or("bedtimeHour", 1);
        if (21..=23).contains(&h) || (0..=3).contains(&h) { h as u32 } else { 1 }
    }

    pub fn set_care_flag(&mut self, key: &str, value: bool) {
        self.note_activity();
        self.settings.set_bool(key, value);
        self.settings_rev += 1;
        self.schedule_all_care();
    }

    pub fn set_care_number(&mut self, key: &str, value: i64) {
        self.settings.set(key, value.to_string());
        self.settings_rev += 1;
        // Restart the interval so the new length applies right away.
        for (k, t) in [("waterReminderMinutes", T::Water), ("stretchReminderMinutes", T::Stretch)] {
            if key == k {
                self.timers.stop(t);
            }
        }
        self.schedule_all_care();
    }

    pub fn schedule_all_care(&mut self) {
        self.schedule_alarms();
        self.schedule_breaks();
        self.schedule_bedtime();
        self.schedule_task_reminders();
    }

    // ---- notifications & bubbles -------------------------------------------------------

    pub(super) fn notify(&mut self, title: &str, body: &str) {
        if self.flag("desktopNotificationsEnabled", true) {
            self.notifications.push((title.to_string(), body.to_string()));
        }
    }

    /// A dismissible helper bubble. Returns false when something more
    /// important is on screen (the caller retries later).
    fn care_bubble(&mut self, title: &str, text: &str, priority: u8, duration: u64) -> bool {
        if self.panels.fullscreen || self.dragging || self.shutting_down {
            return false;
        }
        self.show_interaction(title, text, priority, None, duration, false, true)
    }

    // ---- break reminders ------------------------------------------------------------

    fn break_kinds(&self) -> [(T, bool, u64); 3] {
        [
            (T::Water, self.flag("waterReminderEnabled", true), self.care_minutes("waterReminderMinutes", 60, 15, 240)),
            (T::Stretch, self.flag("stretchReminderEnabled", true), self.care_minutes("stretchReminderMinutes", 50, 15, 240)),
            (T::Eyes, self.flag("eyeReminderEnabled", false), 20),
        ]
    }

    /// Break timers count active time only: they stop while you're away.
    pub(super) fn schedule_breaks(&mut self) {
        for (t, enabled, minutes) in self.break_kinds() {
            if !enabled || self.away || self.shutting_down {
                self.timers.stop(t);
            } else if !self.timers.running(t) {
                self.timers.start(t, minutes * 60_000);
            }
        }
    }

    pub(super) fn fire_break(&mut self, t: T) {
        let Some((_, enabled, minutes)) = self.break_kinds().into_iter().find(|k| k.0 == t) else { return };
        if !enabled || self.away {
            return;
        }
        let (title, line) = match t {
            T::Water => ("💧 Paani break", pick(WATER)),
            T::Stretch => ("🧘 Stretch break", pick(STRETCH)),
            _ => ("👀 Eye break", pick(EYES)),
        };
        if self.care_bubble(title, &line, 4, 20_000) {
            self.play(Sound::Pop);
            self.link_alert("break", title, &line, None);
            self.timers.start(t, minutes * 60_000);
        } else {
            self.timers.start(t, 60_000);
        }
    }

    // ---- bedtime ------------------------------------------------------------------------

    pub(super) fn schedule_bedtime(&mut self) {
        if !self.flag("bedtimeReminderEnabled", true) || self.shutting_down {
            self.timers.stop(T::Bedtime);
            return;
        }
        let now = local_now();
        let hour = self.bedtime_hour();
        let tonight = night_key(now);
        let count = if self.settings.get("bedtimeNight") == Some(tonight.as_str()) {
            self.settings.int_or("bedtimeCount", 0)
        } else {
            0
        };
        let wait = if in_bedtime_window(now, hour) && count < 2 {
            if count == 0 {
                30_000
            } else {
                let last = self.settings.int_or("bedtimeLastMs", 0);
                (last + 60 * 60 * 1000 - now_ms()).max(30_000)
            }
        } else {
            ms_until_hour(now, hour)
        };
        self.timers.start(T::Bedtime, wait.min(MAX_WAIT_MS) as u64);
    }

    pub(super) fn fire_bedtime(&mut self) {
        let now = local_now();
        let tonight = night_key(now);
        let count = if self.settings.get("bedtimeNight") == Some(tonight.as_str()) {
            self.settings.int_or("bedtimeCount", 0)
        } else {
            0
        };
        if self.flag("bedtimeReminderEnabled", true)
            && in_bedtime_window(now, self.bedtime_hour())
            && count < 2
            && !self.away
        {
            let time = Local::now().format("%-I:%M %P").to_string();
            if self.care_bubble(&format!("🌙 {time} ho gaye"), &pick(BEDTIME), 4, 30_000) {
                self.play(Sound::Goodbye);
                self.enter_automatic_sleepy();
                self.settings.set("bedtimeNight", tonight);
                self.settings.set("bedtimeCount", (count + 1).to_string());
                self.settings.set("bedtimeLastMs", now_ms().to_string());
            } else {
                self.timers.start(T::Bedtime, 60_000);
                return;
            }
        }
        self.schedule_bedtime();
    }

    // ---- task reminders -----------------------------------------------------------------

    fn reminded(&self) -> Vec<String> {
        self.settings
            .get("remindedTasks")
            .unwrap_or("")
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// Reminder moments that have not been shown: (when, key, task title, is_due_now).
    fn reminder_events(&self) -> Vec<(i64, String, String, bool)> {
        let reminded = self.reminded();
        let mut events = Vec::new();
        for task in self.tasks.tasks.iter().filter(|t| !t.completed) {
            let Some(due) = tasks::due_moment(task) else { continue };
            for (at, now_kind) in [(due - REMIND_BEFORE_MS, false), (due, true)] {
                let key = format!("{}@{}@{}", task.id, due, if now_kind { "due" } else { "soon" });
                if !reminded.contains(&key) {
                    events.push((at, key, task.title.clone(), now_kind));
                }
            }
        }
        events.sort_by_key(|e| e.0);
        events
    }

    pub fn schedule_task_reminders(&mut self) {
        if !self.flag("taskRemindersEnabled", true) || self.shutting_down {
            self.timers.stop(T::TaskReminder);
            return;
        }
        let now = now_ms();
        let next = self
            .reminder_events()
            .into_iter()
            // Long-missed reminders (Momo was closed) are skipped quietly.
            .filter(|e| e.0 > now - MISSED_GRACE_MS)
            .map(|e| e.0)
            .min();
        match next {
            Some(at) => self.timers.start(T::TaskReminder, (at - now).clamp(500, MAX_WAIT_MS) as u64),
            None => self.timers.stop(T::TaskReminder),
        }
    }

    pub(super) fn fire_task_reminders(&mut self) {
        let now = now_ms();
        let due: Vec<_> = self
            .reminder_events()
            .into_iter()
            .filter(|e| e.0 <= now && e.0 > now - MISSED_GRACE_MS - 60_000)
            .collect();
        if let Some(first) = due.iter().rev().find(|e| e.3).or(due.last()).cloned() {
            let title = if first.3 { "⏰ Due now" } else { "⏰ Due in 15 min" };
            let mut text = first.2.clone();
            if due.len() > 1 {
                text.push_str(&format!("\n+{} more on your list", due.len() - 1));
            }
            if self.care_bubble(title, &text, 3, 60_000) {
                self.play(Sound::Timer);
            }
            self.notify(&format!("Momo · {title}"), &text);
            let task_id = first.1.split('@').next().unwrap_or("").to_string();
            self.link_alert("task", title, &text, Some(&task_id));
            // Mark them shown and forget keys of tasks long past.
            let mut keys = self.reminded();
            keys.extend(due.into_iter().map(|e| e.1));
            keys.retain(|k| {
                k.split('@').nth(1).and_then(|v| v.parse::<i64>().ok()).is_some_and(|d| d > now - 24 * 3600 * 1000)
            });
            self.settings.set("remindedTasks", keys.join(","));
        }
        self.schedule_task_reminders();
    }

    // ---- away detection ---------------------------------------------------------------

    pub fn set_away(&mut self, idle: bool) {
        if idle == self.away {
            return;
        }
        let now = now_ms();
        if idle {
            self.away = true;
            self.away_since_ms = now - self.away_minutes() as i64 * 60_000;
            let t = &self.timer;
            if self.flag("pauseFocusWhenAway", true)
                && t.mode == Mode::Pomodoro
                && t.pomo_state == Phase::Running
                && t.pomo_phase == PomoPhase::Focus
            {
                let events = self.timer.pause_pomo();
                self.paused_for_away = true;
                self.after_timer_change(events);
            }
            self.hide_interaction();
            self.enter_automatic_sleepy();
            self.schedule_breaks();
            return;
        }
        self.away = false;
        let away_ms = now - self.away_since_ms;
        self.note_activity();
        if self.paused_for_away {
            self.paused_for_away = false;
            self.care_bubble(
                "🍅 Focus paused",
                &format!("Tum {} door the, isliye focus rok diya. Timer se resume kar lo ♡", duration_label(away_ms)),
                3,
                30_000,
            );
        } else if away_ms >= 10 * 60 * 1000 {
            self.care_bubble("Wapas aa gaye! 🌸", &format!("{} ka break ho gaya. Chalo, ek chhota task?", duration_label(away_ms)), 4, 12_000);
        }
        // Time away counts as a break: start the reminder intervals fresh.
        for t in [T::Water, T::Stretch, T::Eyes] {
            self.timers.stop(t);
        }
        self.schedule_breaks();
    }

    // ---- battery ----------------------------------------------------------------------

    pub fn set_battery(&mut self, percent: f64, discharging: bool) {
        let was_warned = self.battery_warned;
        self.battery_percent = Some(percent);
        if !discharging {
            if was_warned != 0 && self.flag("batteryWarningsEnabled", true) {
                self.care_bubble("⚡ Thank you!", "Charger lag gaya, ab meri jaan mein jaan aayi. 🥹", 4, 8000);
                self.play(Sound::Happy);
            }
            self.battery_warned = 0;
            return;
        }
        if !self.flag("batteryWarningsEnabled", true) {
            return;
        }
        let level = [(5.0, 4u8), (10.0, 2u8), (20.0, 1u8)].into_iter().find(|(limit, _)| percent <= *limit);
        let Some((limit, bit)) = level else { return };
        if self.battery_warned & bit != 0 {
            return;
        }
        // Mark this and every milder level, so 9% after 20% warns once more, not twice.
        self.battery_warned |= bit | (bit - 1);
        let pct = percent.round() as i64;
        let (title, text) = if limit <= 5.0 {
            (format!("🪫 {pct}% battery!"), "Bas kuch minute bache hain. Abhi charger laga do, kaam save kar lo!")
        } else if limit <= 10.0 {
            (format!("🪫 {pct}% battery"), "Charger laga do, mera dil ghabra raha hai. 🔋")
        } else {
            (format!("🔋 {pct}% battery"), "Battery kam ho rahi hai. Charger paas rakh lo. ♡")
        };
        if self.care_bubble(&title, text, 2, 30_000) {
            self.play(Sound::Pout);
        }
        if limit <= 10.0 {
            self.notify(&format!("Momo · {title}"), text);
        }
    }

    // ---- quick add ----------------------------------------------------------------------

    pub fn quick_add(&mut self, text: &str) -> Result<String, String> {
        let (title, due, priority) = tasks::parse_quick(text, local_now())?;
        let view = if due[..10] == *clock::today_key() { View::Today } else { View::Upcoming };
        self.tasks.save_task(None, &title, "", &priority, &due, view)?;
        self.persist_tasks();
        self.play(Sound::Pop);
        let today = local_now().date();
        let when = tasks::due_relative(&due, now_ms(), today);
        let time = if due.len() > 10 { format!(" · {}", &due[11..]) } else { String::new() };
        let label = format!("{title} — {when}{time}");
        self.care_bubble("✓ Task added", &label, 4, 5000);
        Ok(label)
    }

    // ---- stats ----------------------------------------------------------------------------

    pub(super) fn persist_stats(&mut self) {
        self.settings.set("statsJson", self.stats.to_json());
        self.stats_rev += 1;
    }

    pub(super) fn record_timer_stats(&mut self, events: &[TimerEvent]) {
        for event in events {
            if *event == TimerEvent::FocusSessionCompleted {
                let minutes = (self.timer.pomo_duration_for(PomoPhase::Focus) / 60_000).max(1) as u32;
                self.stats.record_focus(&clock::today_key(), minutes);
                self.persist_stats();
            }
        }
    }

    pub fn streak(&self) -> u32 {
        self.stats.streak(&clock::today_key())
    }

    /// "2 tasks · 50m focus · 🔥 3-day streak"
    pub fn rhythm_line(&self) -> String {
        let today = self.stats.day(&clock::today_key());
        let mut line = format!("{} focus today", minutes_label(today.focus_min));
        let streak = self.streak();
        if streak > 1 {
            line.push_str(&format!(" · 🔥 {streak}-day streak"));
        }
        line
    }

    /// Once a week, tuck last week's recap into Our Moments.
    pub(super) fn check_weekly_recap(&mut self) {
        let Some(today) = clock::parse_date_key(&clock::today_key()) else { return };
        let (_, this_monday) = stats::week_key(today);
        let last_monday = this_monday - Duration::days(7);
        let (key, _) = stats::week_key(last_monday);
        if self.settings.get("lastWeeklyRecap") == Some(key.as_str()) {
            return;
        }
        self.settings.set("lastWeeklyRecap", key.clone());
        let (tasks, focus, sessions, best) = self.stats.week_totals(last_monday);
        if tasks == 0 && focus == 0 {
            return;
        }
        let title = format!("Week of {} ♡", last_monday.format("%-d %b"));
        let mut desc = format!(
            "{tasks} task{} done · {} focus across {sessions} session{}",
            if tasks == 1 { "" } else { "s" },
            minutes_label(focus),
            if sessions == 1 { "" } else { "s" }
        );
        if let Some(best) = best {
            desc.push_str(&format!(" · best day: {}", best.format("%A")));
        }
        if matches!(self.memories.add("productivity", &title, &desc, &format!("week-{key}")), Ok(true)) {
            self.persist_memories();
        }
    }

    /// Closest unfinished task due within three days: (title, "in 2 days").
    pub fn next_deadline(&self) -> Option<(String, String)> {
        let now = now_ms();
        let today = local_now().date();
        self.tasks
            .tasks
            .iter()
            .filter(|t| !t.completed && !t.due.is_empty() && !tasks::is_expired(t, now))
            .filter_map(|t| {
                let date = clock::parse_date_key(&t.due)?;
                let days = (date - today).num_days();
                (0..=3).contains(&days).then(|| (tasks::expiration_time(t), t))
            })
            .min_by_key(|(at, _)| *at)
            .map(|(_, t)| (t.title.clone(), tasks::due_relative(&t.due, now, today)))
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 19).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn bedtime_window() {
        assert!(in_bedtime_window(at(1, 10), 1));
        assert!(!in_bedtime_window(at(0, 30), 1));
        assert!(!in_bedtime_window(at(5, 0), 1));
        assert!(in_bedtime_window(at(23, 30), 23));
        assert!(in_bedtime_window(at(2, 0), 23));
        assert!(!in_bedtime_window(at(20, 0), 23));
        assert_eq!(night_key(at(1, 0)), "2026-12-18");
        assert_eq!(night_key(at(23, 0)), "2026-12-19");
        assert_eq!(ms_until_hour(at(23, 0), 1), 2 * 3600 * 1000);
        assert_eq!(duration_label(23 * 60_000), "23m");
    }

    fn brain() -> Brain {
        let mut b = Brain::new(crate::settings::Settings::parse("[Momo]\nsoundEffectsEnabled=true\n"));
        b.set_area(1920.0, 1080.0);
        b.reconcile();
        b
    }

    #[test]
    fn battery_warns_once_per_level() {
        let mut b = brain();
        b.set_battery(50.0, true);
        assert!(!b.interaction_visible);
        b.set_battery(19.0, true);
        assert!(b.interaction_visible && b.bubble.title.contains("19%"));
        assert!(b.notifications.is_empty(), "20% is bubble-only");
        b.hide_interaction();
        b.set_battery(18.0, true);
        assert!(!b.interaction_visible, "no repeat at the same level");
        b.set_battery(9.0, true);
        assert!(b.bubble.title.contains("9%"));
        assert_eq!(b.notifications.len(), 1);
        b.hide_interaction();
        b.set_battery(9.0, false);
        assert!(b.bubble.title.contains("Thank you"));
        // A new discharge cycle warns again.
        b.hide_interaction();
        b.set_battery(19.0, true);
        assert!(b.interaction_visible);
    }

    #[test]
    fn away_pauses_focus_and_welcomes_back() {
        let mut b = brain();
        b.timer.select_mode(Mode::Pomodoro);
        b.timer.start_pomo();
        b.set_away(true);
        assert!(b.away);
        assert_eq!(b.timer.pomo_state, Phase::Paused);
        assert!(!b.timers.running(T::Water), "breaks stop while away");
        b.set_away(false);
        assert!(!b.away);
        assert!(b.bubble.title.contains("Focus paused"));
        assert!(b.timers.running(T::Water));
    }

    #[test]
    fn task_reminders_and_quick_add() {
        let mut b = brain();
        let label = b.quick_add("Water plants").unwrap();
        assert!(label.starts_with("Water plants"));
        assert_eq!(b.tasks.tasks.len(), 1);
        assert!(b.quick_add("   ").is_err());
        // A timed task due in 10 minutes: the "15 min" reminder is due now.
        let due = Local::now() + Duration::minutes(10);
        let due_text = due.format("%Y-%m-%d %H:%M").to_string();
        b.tasks.save_task(None, "Submit quiz", "", "high", &due_text, View::Today).unwrap();
        b.persist_tasks();
        assert!(b.timers.running(T::TaskReminder));
        b.hide_interaction();
        b.fire_task_reminders();
        assert!(b.bubble.title.contains("15 min"), "{}", b.bubble.title);
        assert!(b.bubble.subtitle.contains("Submit quiz"));
        assert_eq!(b.notifications.len(), 1);
        // Shown once only.
        b.hide_interaction();
        b.fire_task_reminders();
        assert!(!b.interaction_visible);
    }

    #[test]
    fn stats_follow_task_completion() {
        let mut b = brain();
        b.quick_add("One").unwrap();
        let id = b.tasks.tasks[0].id.clone();
        b.toggle_task(&id);
        assert_eq!(b.stats.day(&clock::today_key()).tasks, 1);
        assert_eq!(b.streak(), 1);
        b.toggle_task(&id);
        assert_eq!(b.stats.day(&clock::today_key()).tasks, 0);
    }
}

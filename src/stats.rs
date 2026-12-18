//! Daily rhythm: tasks finished and focus minutes per day, plus streaks.
//!
//! Stored as compact JSON in the settings file (`statsJson`); only the last
//! 120 days are kept.

use crate::clock;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEEP_DAYS: i64 = 120;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Day {
    #[serde(default)]
    pub tasks: u32,
    #[serde(default, rename = "focusMin")]
    pub focus_min: u32,
    #[serde(default)]
    pub sessions: u32,
}

impl Day {
    fn active(&self) -> bool {
        self.tasks > 0 || self.focus_min > 0
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub days: BTreeMap<String, Day>,
}

pub fn date(key: &str) -> Option<NaiveDate> {
    clock::parse_date_key(key)
}

fn key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// "1h 20m", "45m", "0m".
pub fn minutes_label(min: u32) -> String {
    match (min / 60, min % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

impl Stats {
    pub fn load(json: &str) -> Stats {
        serde_json::from_str(json).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn day(&self, key: &str) -> Day {
        self.days.get(key).copied().unwrap_or_default()
    }

    fn prune(&mut self, today: &str) {
        if let Some(t) = date(today) {
            let oldest = key(t - Duration::days(KEEP_DAYS));
            self.days.retain(|k, _| *k >= oldest);
        }
    }

    /// A task was completed (`+1`) or un-completed (`-1`) on `day`.
    pub fn record_task(&mut self, day: &str, delta: i32) {
        let entry = self.days.entry(day.to_string()).or_default();
        entry.tasks = (entry.tasks as i64 + delta as i64).max(0) as u32;
        if !entry.active() && entry.sessions == 0 {
            self.days.remove(day);
        }
        self.prune(day);
    }

    pub fn record_focus(&mut self, day: &str, minutes: u32) {
        let entry = self.days.entry(day.to_string()).or_default();
        entry.focus_min += minutes;
        entry.sessions += 1;
        self.prune(day);
    }

    /// Consecutive active days ending today (or yesterday, if today is still empty).
    pub fn streak(&self, today: &str) -> u32 {
        let Some(mut d) = date(today) else { return 0 };
        if !self.day(today).active() {
            d -= Duration::days(1);
        }
        let mut count = 0;
        while self.day(&key(d)).active() {
            count += 1;
            d -= Duration::days(1);
        }
        count
    }

    pub fn best_streak(&self) -> u32 {
        let mut best = 0;
        let mut run = 0;
        let mut prev: Option<NaiveDate> = None;
        for (k, day) in &self.days {
            let Some(d) = date(k) else { continue };
            if !day.active() {
                run = 0;
                prev = Some(d);
                continue;
            }
            run = if prev.is_some_and(|p| d - p == Duration::days(1)) { run + 1 } else { 1 };
            best = best.max(run);
            prev = Some(d);
        }
        best
    }

    /// Monday..Sunday of the week containing `day`: (weekday letter, day stats, is_today).
    pub fn week(&self, today: &str) -> Vec<(&'static str, Day, bool)> {
        let Some(t) = date(today) else { return Vec::new() };
        let monday = t - Duration::days(t.weekday().num_days_from_monday() as i64);
        const NAMES: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
        (0..7)
            .map(|i| {
                let d = monday + Duration::days(i);
                (NAMES[i as usize], self.day(&key(d)), d == t)
            })
            .collect()
    }

    /// Totals for the Monday-based week that starts at `monday`.
    pub fn week_totals(&self, monday: NaiveDate) -> (u32, u32, u32, Option<NaiveDate>) {
        let mut tasks = 0;
        let mut focus = 0;
        let mut sessions = 0;
        let mut best: Option<(NaiveDate, u32)> = None;
        for i in 0..7 {
            let d = monday + Duration::days(i);
            let day = self.day(&key(d));
            tasks += day.tasks;
            focus += day.focus_min;
            sessions += day.sessions;
            let score = day.tasks * 25 + day.focus_min;
            if score > 0 && best.is_none_or(|(_, s)| score > s) {
                best = Some((d, score));
            }
        }
        (tasks, focus, sessions, best.map(|b| b.0))
    }
}

/// ISO-week key such as "2026-W51" and the Monday of that week.
pub fn week_key(d: NaiveDate) -> (String, NaiveDate) {
    let iso = d.iso_week();
    let monday = d - Duration::days(d.weekday().num_days_from_monday() as i64);
    (format!("{}-W{:02}", iso.year(), iso.week()), monday)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_and_weeks() {
        let mut s = Stats::default();
        s.record_task("2026-12-16", 1);
        s.record_focus("2026-12-17", 25);
        s.record_task("2026-12-18", 2);
        assert_eq!(s.streak("2026-12-18"), 3);
        // Today still empty: the streak continues from yesterday.
        assert_eq!(s.streak("2026-12-19"), 3);
        assert_eq!(s.streak("2026-12-20"), 0);
        s.record_task("2026-12-18", -1);
        s.record_task("2026-12-18", -1);
        assert_eq!(s.streak("2026-12-18"), 2);
        assert_eq!(s.best_streak(), 2);
        let week = s.week("2026-12-17");
        assert_eq!(week.len(), 7);
        assert_eq!(week[3].1.focus_min, 25); // Thursday
        assert!(week[3].2);
        let (tasks, focus, sessions, best) = s.week_totals(date("2026-12-14").unwrap());
        assert_eq!((tasks, focus, sessions), (1, 25, 1));
        assert_eq!(best, date("2026-12-16"));
        let back = Stats::load(&s.to_json());
        assert_eq!(back.day("2026-12-17").focus_min, 25);
    }

    #[test]
    fn labels_and_prune() {
        assert_eq!(minutes_label(0), "0m");
        assert_eq!(minutes_label(60), "1h");
        assert_eq!(minutes_label(95), "1h 35m");
        let mut s = Stats::default();
        s.record_task("2026-01-01", 1);
        s.record_task("2026-12-19", 1);
        assert!(!s.days.contains_key("2026-01-01"));
        assert_eq!(week_key(date("2026-12-19").unwrap()).0, "2026-W51");
    }
}

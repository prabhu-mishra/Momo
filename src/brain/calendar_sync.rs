//! Calendar import: keeps Cozy Tasks in step with your .ics calendars.
//!
//! The brain only decides *when* to sync and *what to do* with the text; the
//! UI does the blocking reads (files, `curl`) off the main thread and hands
//! the results to `apply_calendar`.
//!
//! Each imported instance is remembered in `calendarMap` (source + event key
//! → task id), so a sync updates moved events, removes cancelled ones, and
//! never brings back a task you deleted yourself.

use super::{Brain, T};
use crate::calendar::{self, source_label};
use crate::clock;
use crate::tasks::View;
use chrono::{Duration, Local};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const SYNC_EVERY_MS: u64 = 30 * 60 * 1000;
const MAX_SOURCES: usize = 10;
const KEEP_DAYS: i64 = 30;

/// Outcome of applying one sync, for the bubble and tests.
#[derive(Debug, Default, PartialEq)]
pub struct SyncReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub errors: Vec<String>,
}

impl Brain {
    pub fn calendar_sources(&self) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&self.settings.str_or("calendarSources", "[]")).unwrap_or_default()
    }

    fn set_calendar_sources(&mut self, sources: &[String]) {
        self.settings.set("calendarSources", json!(sources).to_string());
        self.calendar_rev += 1;
    }

    /// How many days ahead to import (1–30, default 7).
    pub fn calendar_days(&self) -> i64 {
        self.settings.str_or("calendarDays", "7").parse::<i64>().unwrap_or(7).clamp(1, 30)
    }

    pub fn set_calendar_days(&mut self, days: i64) {
        self.settings.set("calendarDays", days.clamp(1, 30).to_string());
        self.request_calendar_sync(false);
    }

    pub fn calendar_status(&self) -> String {
        self.settings.str_or("calendarStatus", "")
    }

    /// Adds a file path or URL and syncs it right away.
    pub fn add_calendar_source(&mut self, source: &str) -> Result<(), String> {
        let source = source.trim().to_string();
        if source.is_empty() {
            return Err("Paste a calendar link or a path to an .ics file.".into());
        }
        if !calendar::is_url(&source) && !source.starts_with('/') && !source.starts_with("~/") {
            return Err("Use a full path (starting with / or ~/) or an http(s)/webcal link.".into());
        }
        let mut sources = self.calendar_sources();
        if sources.contains(&source) {
            self.request_calendar_sync(true);
            return Ok(());
        }
        if sources.len() >= MAX_SOURCES {
            return Err(format!("Momo can follow up to {MAX_SOURCES} calendars."));
        }
        sources.push(source);
        self.set_calendar_sources(&sources);
        self.request_calendar_sync(true);
        Ok(())
    }

    /// Stops following a calendar and removes its open future tasks.
    pub fn remove_calendar_source(&mut self, source: &str) {
        let sources: Vec<String> = self.calendar_sources().into_iter().filter(|s| s != source).collect();
        self.set_calendar_sources(&sources);
        let mut map = self.calendar_map();
        let today = clock::today_key();
        let mut changed = false;
        map.retain(|_, entry| {
            if entry["src"].as_str() != Some(source) {
                return true;
            }
            if entry["day"].as_str().is_some_and(|d| d >= today.as_str()) {
                changed |= self.remove_open_task(entry["id"].as_str().unwrap_or(""));
            }
            false
        });
        self.settings.set("calendarMap", Value::Object(map).to_string());
        if changed {
            self.persist_tasks();
        }
        if sources.is_empty() {
            self.settings.set("calendarStatus", "");
            self.timers.stop(T::CalendarSync);
        }
    }

    /// Asks the UI to read every source; also re-arms the 30-minute sync.
    pub fn request_calendar_sync(&mut self, manual: bool) {
        if self.shutting_down {
            return;
        }
        let sources = self.calendar_sources();
        if sources.is_empty() {
            self.timers.stop(T::CalendarSync);
            return;
        }
        self.calendar_manual |= manual;
        self.calendar_fetch = Some(sources);
        self.timers.start(T::CalendarSync, SYNC_EVERY_MS);
    }

    fn calendar_map(&self) -> Map<String, Value> {
        match serde_json::from_str::<Value>(&self.settings.str_or("calendarMap", "{}")) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        }
    }

    /// Deletes a task unless it was already ticked off. Returns true if removed.
    fn remove_open_task(&mut self, id: &str) -> bool {
        let open = self.tasks.tasks.iter().any(|t| t.id == id && !t.completed);
        open && self.tasks.delete(id)
    }

    /// Applies what the UI read: `(source, Ok(ics text) | Err(reason))`.
    pub fn apply_calendar(&mut self, results: Vec<(String, Result<String, String>)>) -> SyncReport {
        let manual = std::mem::take(&mut self.calendar_manual);
        let now = Local::now().naive_local();
        let today = now.date();
        let today_key = clock::today_key();
        let days = self.calendar_days();
        let sources = self.calendar_sources();
        let mut map = self.calendar_map();
        let mut report = SyncReport::default();
        let mut upcoming = 0usize;

        for (source, result) in results {
            if !sources.contains(&source) {
                continue; // removed while it was being read
            }
            let text = match result {
                Ok(text) => text,
                Err(e) => {
                    report.errors.push(format!("{}: {e}", source_label(&source)));
                    continue;
                }
            };
            let mut seen = HashSet::new();
            for event in calendar::parse(&text, today, days) {
                let key = format!("{source}\u{1f}{}", event.key);
                seen.insert(key.clone());
                // Long-finished events from earlier today aren't worth a task.
                if !event.all_day && event.start < now - Duration::hours(1) {
                    continue;
                }
                upcoming += 1;
                let due = event.due();
                let title: String = event.title.chars().take(180).collect();
                if let Some(entry) = map.get_mut(&key) {
                    let id = entry["id"].as_str().unwrap_or("").to_string();
                    entry["day"] = json!(&due[..10]);
                    if let Some(task) = self.tasks.tasks.iter_mut().find(|t| t.id == id) {
                        if !task.completed && (task.title != title || task.due != due) {
                            task.title = title;
                            task.due = due;
                            report.updated += 1;
                        }
                    }
                    continue;
                }
                let notes = if event.location.is_empty() {
                    format!("📅 From {}", source_label(&source))
                } else {
                    format!("📍 {}\n📅 From {}", event.location, source_label(&source))
                };
                let view = if due[..10] == today_key { View::Today } else { View::Upcoming };
                match self.tasks.save_task(None, &title, &notes, "normal", &due, view) {
                    Ok(id) => {
                        map.insert(key, json!({ "id": id, "src": source, "day": &due[..10] }));
                        report.added += 1;
                    }
                    Err(e) => {
                        report.errors.push(e);
                        break;
                    }
                }
            }
            // Instances that vanished from the calendar (cancelled or moved away).
            let gone: Vec<String> = map
                .iter()
                .filter(|(k, v)| {
                    v["src"].as_str() == Some(source.as_str())
                        && v["day"].as_str().is_some_and(|d| d >= today_key.as_str())
                        && !seen.contains(*k)
                })
                .map(|(k, _)| k.clone())
                .collect();
            for key in gone {
                if let Some(entry) = map.remove(&key) {
                    if self.remove_open_task(entry["id"].as_str().unwrap_or("")) {
                        report.removed += 1;
                    }
                }
            }
        }

        // Forget old instances and calendars you stopped following.
        let oldest = (today - Duration::days(KEEP_DAYS)).format("%Y-%m-%d").to_string();
        map.retain(|_, v| {
            v["src"].as_str().is_some_and(|s| sources.iter().any(|x| x == s))
                && v["day"].as_str().is_some_and(|d| d >= oldest.as_str())
        });
        self.settings.set("calendarMap", Value::Object(map).to_string());

        let mut status = format!(
            "Synced at {} · {} {} in the next {} {}",
            now.format("%H:%M"),
            upcoming,
            if upcoming == 1 { "event" } else { "events" },
            days,
            if days == 1 { "day" } else { "days" },
        );
        for e in &report.errors {
            status.push_str(&format!("\n⚠ {e}"));
        }
        self.settings.set("calendarStatus", status);
        self.settings.set("calendarSyncedMs", clock::now_ms().to_string());
        self.calendar_rev += 1;

        if report.added + report.updated + report.removed > 0 {
            self.persist_tasks();
        }
        if manual {
            if let Some(e) = report.errors.first() {
                self.show_interaction("📅 Couldn't read a calendar", e, 4, None, 7000, false, true);
            } else {
                let text = match report.added {
                    0 => "Everything's already on your list ♡".to_string(),
                    1 => "1 new event added to Cozy Tasks".to_string(),
                    n => format!("{n} new events added to Cozy Tasks"),
                };
                self.show_interaction("📅 Calendar synced", &text, 4, None, 5000, false, true);
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn brain() -> Brain {
        let mut b = Brain::new(Settings::parse("[Momo]\n"));
        b.set_area(1920.0, 1080.0);
        b.reconcile();
        b
    }

    fn ics(events: &[(&str, &str, String)]) -> String {
        let mut s = String::from("BEGIN:VCALENDAR\nVERSION:2.0\n");
        for (uid, title, start) in events {
            s.push_str(&format!("BEGIN:VEVENT\nUID:{uid}\nSUMMARY:{title}\nDTSTART:{start}\nEND:VEVENT\n"));
        }
        s.push_str("END:VCALENDAR\n");
        s
    }

    fn at(days: i64, hm: &str) -> String {
        let d = Local::now().date_naive() + Duration::days(days);
        format!("{}T{}00", d.format("%Y%m%d"), hm)
    }

    #[test]
    fn sync_adds_updates_removes_and_respects_deletes() {
        let mut b = brain();
        let src = "/tmp/exams.ics".to_string();
        b.add_calendar_source(&src).unwrap();
        assert_eq!(b.calendar_fetch.take(), Some(vec![src.clone()]));
        assert!(b.add_calendar_source("relative.ics").is_err());

        let first = ics(&[("a", "Maths exam", at(1, "1000")), ("b", "Lab viva", at(2, "1400")), ("far", "Later", at(20, "1000"))]);
        let r = b.apply_calendar(vec![(src.clone(), Ok(first))]);
        assert_eq!((r.added, r.updated, r.removed), (2, 0, 0));
        assert_eq!(b.tasks.tasks.len(), 2);
        assert!(b.calendar_status().contains("2 events in the next 7 days"));

        // Same calendar again: nothing changes.
        let again = ics(&[("a", "Maths exam", at(1, "1000")), ("b", "Lab viva", at(2, "1400"))]);
        let r = b.apply_calendar(vec![(src.clone(), Ok(again))]);
        assert_eq!((r.added, r.updated, r.removed), (0, 0, 0));

        // Renamed + one cancelled; the user deleted nothing yet.
        let changed = ics(&[("a", "Maths final", at(1, "1000"))]);
        let r = b.apply_calendar(vec![(src.clone(), Ok(changed.clone()))]);
        assert_eq!((r.added, r.updated, r.removed), (0, 1, 1));
        assert_eq!(b.tasks.tasks[0].title, "Maths final");

        // A task the user deletes stays deleted.
        let id = b.tasks.tasks[0].id.clone();
        b.tasks.delete(&id);
        let r = b.apply_calendar(vec![(src.clone(), Ok(changed))]);
        assert_eq!(r.added, 0);
        assert!(b.tasks.tasks.is_empty());

        // A failed read leaves everything alone and is reported.
        let r = b.apply_calendar(vec![(src.clone(), Err("no such file".into()))]);
        assert_eq!(r.errors.len(), 1);
        assert!(b.calendar_status().contains("⚠ exams.ics: no such file"));
    }

    #[test]
    fn removing_a_source_removes_its_open_tasks() {
        let mut b = brain();
        let src = "https://example.com/cal.ics".to_string();
        b.add_calendar_source(&src).unwrap();
        b.apply_calendar(vec![(src.clone(), Ok(ics(&[("a", "Standup", at(1, "0930")), ("b", "Demo", at(2, "1600"))])))]);
        let done = b.tasks.tasks[0].id.clone();
        b.tasks.toggle_completed(&done);
        b.remove_calendar_source(&src);
        assert_eq!(b.tasks.tasks.len(), 1, "finished tasks are kept");
        assert!(b.calendar_sources().is_empty());
        assert_eq!(b.calendar_status(), "");
    }
}

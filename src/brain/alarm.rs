//! Alarms: one-off or repeating on chosen weekdays. When one goes off Momo
//! rings (a card with Snooze and Stop, a repeating chime, a notification,
//! and an alert to linked phones). Wall-clock based, re-checked at least
//! every 5 minutes so a suspend doesn't make it late.

use super::{Brain, T};
use crate::clock::now_ms;
use crate::sound::Sound;
use chrono::{Datelike, Duration, Local, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};

const MAX_WAIT_MS: i64 = 5 * 60 * 1000;
/// Alarms missed by more than this (Momo was closed) are skipped quietly.
const GRACE_MS: i64 = 10 * 60 * 1000;
const RING_EVERY_MS: u64 = 3_500;
/// A ringing alarm nobody answers snoozes itself after this long.
const RING_FOR_MS: i64 = 3 * 60 * 1000;
pub const SNOOZE_MIN: i64 = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Alarm {
    pub id: String,
    pub hour: u32,
    pub minute: u32,
    /// Weekdays it repeats on: bit 0 = Monday … bit 6 = Sunday. 0 = once.
    #[serde(default)]
    pub days: u8,
    #[serde(default)]
    pub label: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Set while snoozed: when it rings again (wall ms).
    #[serde(default)]
    pub snooze_until: Option<i64>,
    /// When it last went off (wall ms), so one minute rings only once.
    #[serde(default)]
    pub last_fired: i64,
}

fn yes() -> bool {
    true
}

impl Alarm {
    pub fn time_label(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    pub fn days_label(&self) -> String {
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        match self.days {
            0 => "Once".into(),
            0b111_1111 => "Every day".into(),
            0b001_1111 => "Weekdays".into(),
            0b110_0000 => "Weekends".into(),
            d => NAMES.iter().enumerate().filter(|(i, _)| d & (1 << i) != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(" "),
        }
    }

    /// The next time it goes off at or after `now` (wall ms), if ever.
    pub fn next_at(&self, now: i64) -> Option<i64> {
        if !self.enabled {
            return None;
        }
        if let Some(s) = self.snooze_until {
            return Some(s);
        }
        let local = Local.timestamp_millis_opt(now).single()?.naive_local();
        let time = NaiveTime::from_hms_opt(self.hour, self.minute, 0)?;
        for offset in 0..8 {
            let day = local.date() + Duration::days(offset);
            let at = NaiveDateTime::new(day, time);
            let ms = Local.from_local_datetime(&at).earliest()?.timestamp_millis();
            // Ringing again in the same minute it already rang is not allowed.
            if ms < now - GRACE_MS || ms <= self.last_fired {
                continue;
            }
            let weekday = day.weekday().num_days_from_monday();
            if self.days == 0 || self.days & (1 << weekday) != 0 {
                return Some(ms);
            }
        }
        None
    }
}

impl Brain {
    pub fn alarms(&self) -> Vec<Alarm> {
        serde_json::from_str(&self.settings.str_or("alarmsJson", "[]")).unwrap_or_default()
    }

    fn save_alarms(&mut self, alarms: &[Alarm]) {
        self.settings.set("alarmsJson", serde_json::to_string(alarms).unwrap_or_else(|_| "[]".into()));
        self.alarm_rev += 1;
        self.schedule_alarms();
    }

    pub fn add_alarm(&mut self, hour: u32, minute: u32, days: u8, label: &str) -> String {
        let mut alarms = self.alarms();
        let id = format!("a{:x}", now_ms());
        alarms.push(Alarm {
            id: id.clone(),
            hour: hour.min(23),
            minute: minute.min(59),
            days: days & 0b111_1111,
            label: label.trim().chars().take(60).collect(),
            enabled: true,
            snooze_until: None,
            last_fired: 0,
        });
        alarms.sort_by_key(|a| (a.hour, a.minute));
        self.save_alarms(&alarms);
        id
    }

    /// `momo --alarm 7:30 Gym`: a one-off alarm at the next 7:30.
    pub fn add_alarm_from_text(&mut self, text: &str) -> Result<String, String> {
        let mut words = text.split_whitespace();
        let when = words.next().unwrap_or("").to_lowercase();
        let (h, m) = crate::tasks::parse_time(&when).ok_or("Give a time like 7:30, 07:30 or 7am")?;
        let label: Vec<&str> = words.collect();
        self.add_alarm(h, m, 0, &label.join(" "));
        let a = self.alarms().into_iter().find(|a| a.hour == h && a.minute == m && a.days == 0);
        Ok(match a.and_then(|a| a.next_at(now_ms())) {
            Some(at) => format!("Alarm set for {:02}:{:02} ({})", h, m, in_label(at - now_ms())),
            None => format!("Alarm set for {h:02}:{m:02}"),
        })
    }

    pub fn remove_alarm(&mut self, id: &str) {
        let mut alarms = self.alarms();
        alarms.retain(|a| a.id != id);
        if self.alarm_ringing.as_deref() == Some(id) {
            self.stop_alarm();
        }
        self.save_alarms(&alarms);
    }

    pub fn set_alarm_enabled(&mut self, id: &str, on: bool) {
        let mut alarms = self.alarms();
        if let Some(a) = alarms.iter_mut().find(|a| a.id == id) {
            a.enabled = on;
            a.snooze_until = None;
        }
        self.save_alarms(&alarms);
    }

    pub fn schedule_alarms(&mut self) {
        if self.shutting_down {
            self.timers.stop(T::Alarm);
            return;
        }
        let now = now_ms();
        match self.alarms().iter().filter_map(|a| a.next_at(now)).min() {
            Some(at) => self.timers.start(T::Alarm, (at - now).clamp(300, MAX_WAIT_MS) as u64),
            None => self.timers.stop(T::Alarm),
        }
    }

    pub(super) fn fire_alarms(&mut self) {
        let now = now_ms();
        let mut alarms = self.alarms();
        let mut rang: Option<Alarm> = None;
        for a in alarms.iter_mut() {
            let Some(at) = a.next_at(now) else { continue };
            if at > now + 500 {
                continue;
            }
            a.last_fired = now;
            a.snooze_until = None;
            if a.days == 0 {
                a.enabled = false;
            }
            // Long missed (Momo was closed): skip without ringing.
            if at >= now - GRACE_MS && rang.is_none() {
                rang = Some(a.clone());
            }
        }
        self.save_alarms(&alarms);
        if let Some(a) = rang {
            self.ring_alarm(&a);
        }
    }

    fn ring_alarm(&mut self, a: &Alarm) {
        self.alarm_ringing = Some(a.id.clone());
        self.alarm_ring_label = if a.label.is_empty() { a.time_label() } else { format!("{} · {}", a.time_label(), a.label) };
        self.alarm_ring_started = now_ms();
        self.alarm_rev += 1;
        self.set_panel(|p| p.alarm_ring = true);
        self.sounds.push(Sound::Timer);
        self.timers.start(T::AlarmRing, RING_EVERY_MS);
        let title = "⏰ Alarm";
        self.notify(&format!("Momo · {title}"), &self.alarm_ring_label.clone());
        let body = self.alarm_ring_label.clone();
        self.link_alert("alarm", title, &body, None);
    }

    /// Repeats the chime while ringing; gives up into a snooze after a while.
    pub(super) fn alarm_ring_tick(&mut self) {
        if self.alarm_ringing.is_none() {
            return;
        }
        if now_ms() - self.alarm_ring_started >= RING_FOR_MS {
            self.snooze_alarm(SNOOZE_MIN);
            return;
        }
        // Always audible: an alarm ignores the "sounds off" switch.
        self.sounds.push(Sound::Timer);
        self.timers.start(T::AlarmRing, RING_EVERY_MS);
    }

    pub fn snooze_alarm(&mut self, minutes: i64) {
        let Some(id) = self.alarm_ringing.take() else { return };
        let mut alarms = self.alarms();
        if let Some(a) = alarms.iter_mut().find(|a| a.id == id) {
            a.enabled = true;
            a.snooze_until = Some(now_ms() + minutes * 60_000);
        }
        self.end_ring();
        self.save_alarms(&alarms);
        self.show_interaction("😴 Snoozed", &format!("{minutes} minute aur… phir pakka uthna!"), 4, None, 5_000, false, true);
    }

    pub fn stop_alarm(&mut self) {
        if self.alarm_ringing.take().is_none() {
            return;
        }
        self.end_ring();
        let hour = Local::now().hour_of_day();
        let (title, text) = if (4..12).contains(&hour) {
            ("☀ Good morning!", "Utho, paani piyo, aur aaj ka din mast banao ♡")
        } else {
            ("⏰ Alarm off", "Chalo, kaam pe lag jaate hain ✿")
        };
        self.show_interaction(title, text, 4, None, 6_000, false, true);
    }

    fn end_ring(&mut self) {
        self.timers.stop(T::AlarmRing);
        self.alarm_rev += 1;
        self.set_panel(|p| p.alarm_ring = false);
    }
}

trait HourOfDay {
    fn hour_of_day(&self) -> u32;
}
impl HourOfDay for chrono::DateTime<Local> {
    fn hour_of_day(&self) -> u32 {
        chrono::Timelike::hour(self)
    }
}

/// "in 7h 20m", "in 5 min".
pub fn in_label(ms: i64) -> String {
    let m = (ms.max(0) + 59_999) / 60_000;
    if m < 60 { format!("in {m} min") } else { format!("in {}h {}m", m / 60, m % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> i64 {
        Local.with_ymd_and_hms(y, mo, d, h, mi, 0).single().unwrap().timestamp_millis()
    }

    fn alarm(h: u32, m: u32, days: u8) -> Alarm {
        Alarm { id: "x".into(), hour: h, minute: m, days, label: String::new(), enabled: true, snooze_until: None, last_fired: 0 }
    }

    #[test]
    fn next_time() {
        // 2026-12-20 is a Sunday.
        let now = at(2026, 12, 20, 6, 0);
        assert_eq!(alarm(7, 30, 0).next_at(now), Some(at(2026, 12, 20, 7, 30)));
        assert_eq!(alarm(5, 0, 0).next_at(now), Some(at(2026, 12, 21, 5, 0)));
        // Weekdays only: Monday.
        assert_eq!(alarm(7, 30, 0b001_1111).next_at(now), Some(at(2026, 12, 21, 7, 30)));
        // Already rang today: tomorrow.
        let mut a = alarm(7, 30, 0b111_1111);
        a.last_fired = at(2026, 12, 20, 7, 30);
        assert_eq!(a.next_at(at(2026, 12, 20, 7, 31)), Some(at(2026, 12, 21, 7, 30)));
        assert_eq!(alarm(7, 0, 0b001_1111).days_label(), "Weekdays");
        assert_eq!(alarm(7, 0, 0b000_0101).days_label(), "Mon Wed");
    }

    #[test]
    fn ring_snooze_stop() {
        let mut b = Brain::new(Settings::parse("[Momo]\n"));
        b.set_area(1920.0, 1080.0);
        b.reconcile();
        assert!(b.add_alarm_from_text("25:00").is_err());
        let msg = b.add_alarm_from_text("7:30 Gym").unwrap();
        assert!(msg.starts_with("Alarm set for 07:30"), "{msg}");
        let a = b.alarms()[0].clone();
        assert_eq!(a.label, "Gym");
        b.ring_alarm(&a);
        assert!(b.panels.alarm_ring);
        b.snooze_alarm(10);
        assert!(!b.panels.alarm_ring);
        let snoozed = b.alarms()[0].clone();
        assert!(snoozed.snooze_until.is_some());
        b.ring_alarm(&snoozed);
        b.stop_alarm();
        assert!(b.alarm_ringing.is_none());
        b.remove_alarm(&a.id);
        assert!(b.alarms().is_empty());
    }
}

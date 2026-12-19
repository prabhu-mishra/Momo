//! Calendar import: reads iCalendar (.ics) files or URLs and turns the next
//! few days of events into Cozy Tasks.
//!
//! The parser is small on purpose. It understands single events, all-day
//! events, UTC times, and the common repeat rules (daily, weekly with BYDAY,
//! monthly, yearly, with INTERVAL / COUNT / UNTIL / EXDATE), plus moved or
//! cancelled instances (RECURRENCE-ID). Times with a TZID are read as local
//! time, which is right for calendars in your own time zone.

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc, Weekday};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Stable per instance: `uid@original-start`.
    pub key: String,
    pub title: String,
    pub start: NaiveDateTime,
    pub all_day: bool,
    pub location: String,
}

impl Event {
    /// Due string in the Cozy Tasks format.
    pub fn due(&self) -> String {
        if self.all_day {
            self.start.format("%Y-%m-%d").to_string()
        } else {
            self.start.format("%Y-%m-%d %H:%M").to_string()
        }
    }
}

#[derive(Debug, Default, Clone)]
struct Raw {
    uid: String,
    summary: String,
    location: String,
    start: Option<(NaiveDateTime, bool)>,
    rrule: String,
    exdates: Vec<NaiveDateTime>,
    recurrence_id: Option<NaiveDateTime>,
    cancelled: bool,
}

/// Unfolds continuation lines (RFC 5545 §3.1).
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(line.to_string());
    }
    lines
}

/// Splits `NAME;PARAM=x:value` into (NAME, params, value); colons inside
/// quoted parameter values are skipped.
fn split_prop(line: &str) -> Option<(String, String, String)> {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => {
                let head = &line[..i];
                let (name, params) = head.split_once(';').unwrap_or((head, ""));
                return Some((name.to_ascii_uppercase(), params.to_ascii_uppercase(), line[i + 1..].to_string()));
            }
            _ => {}
        }
    }
    None
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses a DATE or DATE-TIME value; returns (local time, all-day).
fn parse_dt(value: &str, params: &str) -> Option<(NaiveDateTime, bool)> {
    let value = value.trim();
    if params.contains("VALUE=DATE") && !params.contains("VALUE=DATE-TIME") || value.len() == 8 {
        let date = NaiveDate::parse_from_str(value.get(..8)?, "%Y%m%d").ok()?;
        return Some((date.and_time(NaiveTime::MIN), true));
    }
    let (body, utc) = match value.strip_suffix('Z') {
        Some(b) => (b, true),
        None => (value, false),
    };
    let naive = NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M%S")
        .or_else(|_| NaiveDateTime::parse_from_str(body, "%Y%m%dT%H%M"))
        .ok()?;
    if utc {
        let local = Utc.from_utc_datetime(&naive).with_timezone(&Local).naive_local();
        Some((local, false))
    } else {
        Some((naive, false))
    }
}

fn weekday(code: &str) -> Option<Weekday> {
    // BYDAY may carry an ordinal ("2MO", "-1FR"); only plain days are used.
    Some(match code.trim() {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

fn add_months(dt: NaiveDateTime, months: i64) -> Option<NaiveDateTime> {
    let total = dt.year() as i64 * 12 + dt.month0() as i64 + months;
    let date = NaiveDate::from_ymd_opt((total / 12) as i32, (total % 12) as u32 + 1, dt.day())?;
    Some(date.and_time(dt.time()))
}

/// Every start of a repeating event up to `end` (exclusive), in order.
fn occurrences(start: NaiveDateTime, rrule: &str, end: NaiveDateTime) -> Vec<NaiveDateTime> {
    let mut rule: HashMap<&str, &str> = HashMap::new();
    for part in rrule.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            rule.insert(k, v);
        }
    }
    let interval = rule.get("INTERVAL").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).max(1);
    let count = rule.get("COUNT").and_then(|v| v.parse::<usize>().ok());
    let until = rule.get("UNTIL").and_then(|v| parse_dt(v, "")).map(|(dt, all_day)| {
        if all_day { dt + Duration::days(1) - Duration::seconds(1) } else { dt }
    });
    let limit = until.map_or(end, |u| (u + Duration::seconds(1)).min(end));
    let mut out = Vec::new();
    let mut emitted = 0usize;
    let mut push = |dt: NaiveDateTime, out: &mut Vec<NaiveDateTime>| -> bool {
        if count.is_some_and(|c| emitted >= c) || dt >= limit {
            return false;
        }
        emitted += 1;
        out.push(dt);
        true
    };
    const MAX_STEPS: i64 = 20_000;
    match rule.get("FREQ").copied() {
        Some("DAILY") => {
            for k in 0..MAX_STEPS {
                if !push(start + Duration::days(k * interval), &mut out) {
                    break;
                }
            }
        }
        Some("WEEKLY") => {
            let mut days: Vec<Weekday> = rule
                .get("BYDAY")
                .map(|v| v.split(',').filter_map(weekday).collect())
                .unwrap_or_default();
            if days.is_empty() {
                days.push(start.weekday());
            }
            days.sort_by_key(|d| d.num_days_from_monday());
            days.dedup();
            let week0 = start.date() - Duration::days(start.weekday().num_days_from_monday() as i64);
            'weeks: for k in 0..MAX_STEPS {
                let monday = week0 + Duration::days(7 * k * interval);
                for d in &days {
                    let dt = (monday + Duration::days(d.num_days_from_monday() as i64)).and_time(start.time());
                    if dt < start {
                        continue;
                    }
                    if !push(dt, &mut out) {
                        break 'weeks;
                    }
                }
            }
        }
        Some("MONTHLY") if !rule.contains_key("BYDAY") => {
            for k in 0..MAX_STEPS {
                let Some(dt) = add_months(start, k * interval) else { continue };
                if !push(dt, &mut out) {
                    break;
                }
            }
        }
        Some("YEARLY") if !rule.contains_key("BYDAY") => {
            for k in 0..MAX_STEPS.min(500) {
                let Some(dt) = add_months(start, 12 * k * interval) else { continue };
                if !push(dt, &mut out) {
                    break;
                }
            }
        }
        // Rules this parser doesn't follow still show their first instance.
        _ => {
            push(start, &mut out);
        }
    }
    out
}

fn instance_key(uid: &str, dt: NaiveDateTime) -> String {
    format!("{uid}@{}", dt.format("%Y%m%dT%H%M"))
}

/// Events that start in `[from, from + days)`, sorted by start time.
pub fn parse(text: &str, from: NaiveDate, days: i64) -> Vec<Event> {
    let mut raws: Vec<Raw> = Vec::new();
    let mut current: Option<Raw> = None;
    for line in unfold(text) {
        let Some((name, params, value)) = split_prop(&line) else { continue };
        match (name.as_str(), current.as_mut()) {
            ("BEGIN", None) if value.eq_ignore_ascii_case("VEVENT") => current = Some(Raw::default()),
            ("END", Some(_)) if value.eq_ignore_ascii_case("VEVENT") => raws.extend(current.take()),
            ("UID", Some(r)) => r.uid = value.trim().to_string(),
            ("SUMMARY", Some(r)) => r.summary = unescape(&value),
            ("LOCATION", Some(r)) => r.location = unescape(&value),
            ("DTSTART", Some(r)) => r.start = parse_dt(&value, &params),
            ("RRULE", Some(r)) => r.rrule = value.trim().to_ascii_uppercase(),
            ("EXDATE", Some(r)) => {
                r.exdates.extend(value.split(',').filter_map(|v| parse_dt(v, &params)).map(|(dt, _)| dt))
            }
            ("RECURRENCE-ID", Some(r)) => r.recurrence_id = parse_dt(&value, &params).map(|(dt, _)| dt),
            ("STATUS", Some(r)) => r.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    let window_start = from.and_time(NaiveTime::MIN);
    let window_end = window_start + Duration::days(days.max(1));
    // Instances that were moved or cancelled on their own.
    let overridden: HashSet<String> = raws
        .iter()
        .filter_map(|r| r.recurrence_id.map(|dt| instance_key(&r.uid, dt)))
        .collect();

    let mut events = Vec::new();
    for (index, raw) in raws.iter().enumerate() {
        let Some((start, all_day)) = raw.start else { continue };
        if raw.cancelled {
            continue;
        }
        let uid = if raw.uid.is_empty() { format!("no-uid-{index}") } else { raw.uid.clone() };
        let title = if raw.summary.is_empty() { "Calendar event".to_string() } else { raw.summary.clone() };
        let mut push = |key: String, start: NaiveDateTime| {
            if start >= window_start && start < window_end {
                events.push(Event { key, title: title.clone(), start, all_day, location: raw.location.clone() });
            }
        };
        if let Some(original) = raw.recurrence_id {
            push(instance_key(&uid, original), start);
            continue;
        }
        if raw.rrule.is_empty() {
            push(instance_key(&uid, start), start);
            continue;
        }
        for dt in occurrences(start, &raw.rrule, window_end) {
            let excluded = raw.exdates.iter().any(|ex| if all_day { ex.date() == dt.date() } else { *ex == dt });
            let key = instance_key(&uid, dt);
            if !excluded && !overridden.contains(&key) {
                push(key, dt);
            }
        }
    }
    events.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.title.cmp(&b.title)));
    events.dedup_by(|a, b| a.key == b.key);
    events
}

/// Is this source a web address (rather than a file)?
pub fn is_url(source: &str) -> bool {
    let s = source.trim().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("webcal://")
}

/// Short label for a source: the file name, or the URL's host.
pub fn source_label(source: &str) -> String {
    let s = source.trim();
    if is_url(s) {
        let rest = s.split_once("://").map_or(s, |(_, r)| r);
        return rest.split('/').next().unwrap_or(rest).to_string();
    }
    std::path::Path::new(s)
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| s.to_string())
}

/// Reads a source. Blocking: run it off the main thread.
pub fn fetch(source: &str) -> Result<String, String> {
    let source = source.trim();
    let bytes = if is_url(source) {
        let url = match source.get(..9) {
            Some(p) if p.eq_ignore_ascii_case("webcal://") => format!("https://{}", &source[9..]),
            _ => source.to_string(),
        };
        let out = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "20", "--max-filesize", "8000000", "--", &url])
            .output()
            .map_err(|e| format!("couldn't run curl: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let err = err.trim().trim_start_matches("curl: ");
            // "(7) Failed to connect…" → "Failed to connect…"
            let err = match err.strip_prefix('(').and_then(|r| r.split_once(") ")) {
                Some((code, rest)) if code.chars().all(|c| c.is_ascii_digit()) => rest,
                _ => err,
            };
            return Err(if err.is_empty() { "download failed".into() } else { err.to_string() });
        }
        out.stdout
    } else {
        let path = match source.strip_prefix("~/") {
            Some(rest) => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
            None => std::path::PathBuf::from(source),
        };
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("that isn't an iCalendar (.ics) file".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n\
BEGIN:VEVENT\r\nUID:one\r\nSUMMARY:Dentist\\, Dr. Rao\r\nDTSTART:20261221T103000\r\nLOCATION:Clinic\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:allday\r\nSUMMARY:Holi\r\n  break\r\nDTSTART;VALUE=DATE:20261222\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:class\r\nSUMMARY:DSA lecture\r\nDTSTART;TZID=Asia/Kolkata:20261201T090000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nEXDATE;TZID=Asia/Kolkata:20261223T090000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:class\r\nRECURRENCE-ID;TZID=Asia/Kolkata:20261221T090000\r\nSUMMARY:DSA lecture (moved)\r\n\
DTSTART;TZID=Asia/Kolkata:20261221T140000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:gone\r\nSUMMARY:Cancelled\r\nSTATUS:CANCELLED\r\nDTSTART:20261221T120000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:past\r\nSUMMARY:Old\r\nDTSTART:20261101T120000\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

    #[test]
    fn parses_window_with_repeats_and_overrides() {
        let events = parse(ICS, d("2026-12-20"), 11);
        let got: Vec<(String, String)> = events.iter().map(|e| (e.title.clone(), e.due())).collect();
        assert_eq!(
            got,
            vec![
                ("Dentist, Dr. Rao".to_string(), "2026-12-21 10:30".to_string()),
                ("DSA lecture (moved)".to_string(), "2026-12-21 14:00".to_string()),
                ("Holi break".to_string(), "2026-12-22".to_string()),
                // 23rd excluded by EXDATE
                ("DSA lecture".to_string(), "2026-12-28 09:00".to_string()),
                ("DSA lecture".to_string(), "2026-12-30 09:00".to_string()),
            ]
        );
        // The moved instance keeps the key of the slot it replaced.
        assert_eq!(events[1].key, "class@20261221T0900");
        assert!(events[2].all_day);
        assert_eq!(events[0].location, "Clinic");
    }

    #[test]
    fn repeat_rules() {
        let start = NaiveDateTime::parse_from_str("2026-01-31 08:00", "%Y-%m-%d %H:%M").unwrap();
        let end = start + Duration::days(400);
        assert_eq!(occurrences(start, "FREQ=DAILY;COUNT=3", end).len(), 3);
        assert_eq!(occurrences(start, "FREQ=DAILY;INTERVAL=2;UNTIL=20260206T235959Z", end).len(), 4);
        // Months without a 31st are skipped, as the RFC says.
        let monthly = occurrences(start, "FREQ=MONTHLY;COUNT=3", end);
        assert_eq!(monthly[1].format("%m-%d").to_string(), "03-31");
        assert_eq!(occurrences(start, "FREQ=YEARLY", end).len(), 2);
        assert_eq!(occurrences(start, "FREQ=WEEKLY;BYDAY=SA,SU;COUNT=4", end).len(), 4);
        assert_eq!(occurrences(start, "FREQ=MONTHLY;BYDAY=2MO", end), vec![start]);
    }

    #[test]
    fn labels_and_props() {
        assert!(is_url("webcal://example.com/a.ics"));
        assert_eq!(source_label("https://calendar.google.com/x/basic.ics"), "calendar.google.com");
        assert_eq!(source_label("/home/me/exams.ics"), "exams.ics");
        assert_eq!(
            split_prop("DTSTART;TZID=\"Asia/Kolkata:x\":20261221T1000").unwrap().2,
            "20261221T1000"
        );
    }
}

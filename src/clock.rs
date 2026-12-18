//! Wall-clock helpers. All persisted timestamps are Unix epoch milliseconds,
//! matching the values the QML version stored.

use chrono::{Local, LocalResult, NaiveDate, TimeZone, Timelike};

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `YYYY-MM-DD` for the local calendar day.
pub fn today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn local_hour() -> u32 {
    Local::now().hour()
}

pub fn parse_date_key(key: &str) -> Option<NaiveDate> {
    if key.len() < 10 {
        return None;
    }
    NaiveDate::parse_from_str(&key[..10], "%Y-%m-%d").ok()
}

/// Local epoch ms for a wall-clock moment; resolves DST gaps forward.
pub fn local_epoch_ms(date: NaiveDate, hour: u32, minute: u32) -> i64 {
    let naive = match date.and_hms_opt(hour, minute, 0) {
        Some(n) => n,
        None => return 0,
    };
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(t) => t.timestamp_millis(),
        LocalResult::Ambiguous(a, _) => a.timestamp_millis(),
        LocalResult::None => {
            let later = naive + chrono::Duration::hours(1);
            Local
                .from_local_datetime(&later)
                .earliest()
                .map(|t| t.timestamp_millis())
                .unwrap_or(0)
        }
    }
}

/// "Wednesday, 21 October 2026"
pub fn long_date_label(key: &str) -> String {
    match parse_date_key(key) {
        Some(d) => d.format("%A, %-d %B %Y").to_string(),
        None => "No due date".into(),
    }
}

/// "21 Oct"
pub fn short_date_label(key: &str) -> String {
    match parse_date_key(key) {
        Some(d) => d.format("%-d %b").to_string(),
        None => "date".into(),
    }
}

/// "21 Oct 2026 · 4:05 pm"
pub fn timestamp_label(ms: i64) -> String {
    match Local.timestamp_millis_opt(ms) {
        LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => {
            t.format("%-d %b %Y · %-I:%M %P").to_string()
        }
        LocalResult::None => String::new(),
    }
}

pub fn same_local_day(ms: i64, key: &str) -> bool {
    match Local.timestamp_millis_opt(ms) {
        LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => {
            t.format("%Y-%m-%d").to_string() == key
        }
        LocalResult::None => false,
    }
}

//! `momo status`: one line of JSON for Waybar (or any bar) without starting
//! the GUI. Reads the settings file directly; timers are stored as wall-clock
//! deadlines, so the remaining time is exact even with no IPC.
//!
//! `momo status --watch` keeps running and prints a new line only when the
//! text changes: every second while a timer runs, otherwise it just checks
//! the settings file's modification time every two seconds.

use crate::clock::{self, now_ms};
use crate::settings::{default_path, Settings};
use crate::stats::{minutes_label, Stats};
use crate::tasks::{self, Tasks, View};
use crate::timer::{format_stopwatch, format_time, Mode, Phase, PomoPhase, Timer};
use chrono::Local;
use serde_json::json;
use std::io::Write;
use std::time::{Duration, SystemTime};

fn snapshot() -> (serde_json::Value, bool) {
    let settings = Settings::load(default_path());
    let timer = Timer::restore(&settings);
    let tasks = Tasks::load(&settings.str_or("tasksJson", "[]"));
    let stats = Stats::load(&settings.str_or("statsJson", "{}"));
    build(&timer, &tasks, &stats)
}

/// The status JSON for a timer, task list and stats; also returns whether a
/// timer is running. Shared with Momo Link, which sends the `momo` part to
/// phones and tablets.
pub fn build(timer: &Timer, tasks: &Tasks, stats: &Stats) -> (serde_json::Value, bool) {
    let now = now_ms();
    let today = Local::now().date_naive();
    let open_today = tasks.for_view(View::Today, now);

    // (kind, remaining/elapsed, paused) of the active timer, for richer bars.
    // (kind, label, paused, ms left or elapsed, running, full length or 0)
    let mut timer_info: Option<(String, String, bool, i64, bool, i64)> = None;
    let (text, class, running) = if timer.pomo_state == Phase::Running || timer.pomo_state == Phase::Paused {
        let icon = if timer.pomo_phase == PomoPhase::Focus { "🍅" } else { "☕" };
        let paused = if timer.pomo_state == Phase::Paused { " ⏸" } else { "" };
        let left = format_time(timer.pomo_remaining_ms());
        timer_info = Some((
            timer.pomo_phase.key().to_string(),
            left.clone(),
            timer.pomo_state == Phase::Paused,
            timer.pomo_remaining_ms(),
            timer.pomo_state == Phase::Running,
            timer.pomo_phase_duration(),
        ));
        (format!("{icon} {left}{paused}"), timer.pomo_phase.key().to_string(), timer.pomo_state == Phase::Running)
    } else if timer.phase == Phase::Running || timer.phase == Phase::Paused {
        let paused = if timer.phase == Phase::Paused { " ⏸" } else { "" };
        let left = format_time(timer.remaining_ms());
        timer_info = Some((
            "countdown".into(),
            left.clone(),
            timer.phase == Phase::Paused,
            timer.remaining_ms(),
            timer.phase == Phase::Running,
            timer.duration_ms,
        ));
        (format!("⏱ {left}{paused}"), "countdown".into(), timer.phase == Phase::Running)
    } else if timer.stopwatch_phase == Phase::Running || timer.stopwatch_phase == Phase::Paused {
        let elapsed = format_stopwatch(timer.stopwatch_elapsed_ms());
        let short = elapsed.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(elapsed);
        timer_info = Some((
            "stopwatch".into(),
            short.clone(),
            timer.stopwatch_phase == Phase::Paused,
            timer.stopwatch_elapsed_ms(),
            timer.stopwatch_phase == Phase::Running,
            0,
        ));
        (format!("⏱ {short}"), "stopwatch".into(), timer.stopwatch_phase == Phase::Running)
    } else if open_today.is_empty() {
        ("✿".to_string(), "idle".into(), false)
    } else {
        (format!("✿ {}", open_today.len()), "tasks".into(), false)
    };

    let mut tooltip = Vec::new();
    if open_today.is_empty() {
        tooltip.push("Nothing due today ♡".to_string());
    } else {
        tooltip.push(format!("Today ({}):", open_today.len()));
        for t in open_today.iter().take(8) {
            let when = if t.due.len() > 10 { format!(" · {}", &t.due[11..]) } else { String::new() };
            let flag = if t.priority == "high" { " ❗" } else { "" };
            tooltip.push(format!("  • {}{when}{flag}", t.title));
        }
    }
    let today_list: Vec<_> = open_today
        .iter()
        .take(12)
        .map(|t| {
            json!({
                "id": t.id,
                "title": t.title,
                "time": t.due.get(11..).unwrap_or(""),
                "priority": t.priority,
                "overdue": tasks::due_moment(t).is_some_and(|m| m < now),
            })
        })
        .collect();
    let upcoming: Vec<_> = tasks
        .for_view(View::Upcoming, now)
        .into_iter()
        .filter(|t| !t.due.is_empty() && t.due[..10] > *clock::today_key())
        .take(3)
        .collect();
    let upcoming_list: Vec<_> = upcoming
        .iter()
        .map(|t| json!({ "id": t.id, "title": t.title, "when": tasks::due_relative(&t.due, now, today) }))
        .collect();
    if !upcoming.is_empty() {
        tooltip.push("Next:".into());
        for t in upcoming {
            tooltip.push(format!("  • {} — {}", t.title, tasks::due_relative(&t.due, now, today)));
        }
    }
    let day = stats.day(&clock::today_key());
    let mut rhythm = format!("{} done · {} focus", tasks.completed_today(), minutes_label(day.focus_min));
    let streak = stats.streak(&clock::today_key());
    if streak > 0 {
        rhythm.push_str(&format!(" · 🔥 {streak}"));
    }
    tooltip.push(rhythm);
    if timer.mode == Mode::Pomodoro && timer.completed_focus_sessions > 0 {
        tooltip.push(format!("Focus sessions: {}", timer.completed_focus_sessions));
    }

    let value = json!({
        "text": text,
        "tooltip": tooltip.join("\n"),
        "class": class,
        "alt": class,
        // Structured data for bars that draw their own popup (e.g. the NullRoot plugin).
        "momo": {
            "timer": timer_info.map(|(kind, time, paused, ms, running, total)| {
                json!({ "kind": kind, "time": time, "paused": paused, "ms": ms, "running": running, "total": total })
            }),
            "today": today_list,
            "upcoming": upcoming_list,
            "doneToday": tasks.completed_today(),
            "focusMin": day.focus_min,
            "streak": streak,
        },
    });
    (value, running)
}

pub fn run(watch: bool) -> i32 {
    let mut out = std::io::stdout();
    if !watch {
        let (value, _) = snapshot();
        let _ = writeln!(out, "{value}");
        return 0;
    }
    let path = default_path();
    let mtime = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut last_line = String::new();
    let mut last_mtime: Option<SystemTime> = None;
    let mut running = true;
    let mut last_check = std::time::Instant::now();
    loop {
        let m = mtime();
        // Re-read at least once a minute so date changes (midnight) show up.
        if running || m != last_mtime || last_check.elapsed() >= Duration::from_secs(60) {
            last_mtime = m;
            last_check = std::time::Instant::now();
            let (value, is_running) = snapshot();
            running = is_running;
            let line = value.to_string();
            if line != last_line {
                if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
                    return 0; // The bar went away.
                }
                last_line = line;
            }
        }
        if running {
            // Wake right after the next whole second so the display stays in step.
            let ms = 1000 - (now_ms() % 1000) as u64 + 5;
            std::thread::sleep(Duration::from_millis(ms));
        } else {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

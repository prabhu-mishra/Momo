//! Cozy Tasks: offline task list stored as validated JSON in settings.ini.

use crate::clock;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_TASKS: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub priority: String,
    pub due: String,
    pub completed: bool,
    pub created_at: i64,
    pub completed_at: i64,
    pub order: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Today,
    Upcoming,
    All,
    History,
}

#[derive(Debug, Default)]
pub struct Tasks {
    pub tasks: Vec<Task>,
    pub storage_warning: String,
    id_counter: u64,
}

/// Validates `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`; `Ok("")` for empty input.
pub fn normalize_due(value: &str) -> Result<String, ()> {
    let text = value.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    let shape_ok = (text.len() == 10 || text.len() == 16)
        && digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10)
        && (text.len() == 10
            || ((bytes[10] == b' ' || bytes[10] == b'T')
                && digits(11..13)
                && bytes[13] == b':'
                && digits(14..16)));
    if !shape_ok {
        return Err(());
    }
    clock::parse_date_key(text).ok_or(())?;
    if text.len() == 10 {
        return Ok(text.to_string());
    }
    let hour: u32 = text[11..13].parse().map_err(|_| ())?;
    let minute: u32 = text[14..16].parse().map_err(|_| ())?;
    if hour > 23 || minute > 59 {
        return Err(());
    }
    Ok(format!("{} {:02}:{:02}", &text[..10], hour, minute))
}

fn num(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|v: &f64| v.is_finite())
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn sanitize(raw: &Value, index: usize) -> Option<Task> {
    let obj = raw.as_object()?;
    let title = truncate(text(obj.get("title")).trim(), 180);
    if title.is_empty() {
        return None;
    }
    let mut priority = text(obj.get("priority")).to_lowercase();
    if !matches!(priority.as_str(), "low" | "normal" | "high") {
        priority = "normal".into();
    }
    let due = normalize_due(&text(obj.get("due"))).unwrap_or_default();
    let created_at = num(obj.get("createdAt")).filter(|v| *v > 0.0);
    let completed_at = num(obj.get("completedAt")).filter(|v| *v > 0.0);
    let order = num(obj.get("order")).filter(|v| *v >= 0.0 && *v <= 1_000_000.0);
    let id = text(obj.get("id"));
    Some(Task {
        id: truncate(&if id.is_empty() { format!("legacy-{index}") } else { id }, 80),
        title,
        notes: truncate(&text(obj.get("notes")), 2000),
        priority,
        due,
        completed: obj.get("completed") == Some(&Value::Bool(true)),
        created_at: created_at.map(|v| v as i64).unwrap_or_else(clock::now_ms),
        completed_at: completed_at.map(|v| v as i64).unwrap_or(0),
        order: order.map(|v| v.floor() as i64).unwrap_or(index as i64),
    })
}

/// Epoch ms at which an unfinished task becomes expired (0 = never).
pub fn expiration_time(task: &Task) -> i64 {
    let Some(date) = clock::parse_date_key(&task.due) else { return 0 };
    if task.due.len() > 10 {
        let hour = task.due[11..13].parse().unwrap_or(0);
        let minute = task.due[14..16].parse().unwrap_or(0);
        clock::local_epoch_ms(date, hour, minute)
    } else {
        // Date-only tasks expire after their local calendar day has ended.
        date.succ_opt().map(|d| clock::local_epoch_ms(d, 0, 0)).unwrap_or(0)
    }
}

pub fn is_expired(task: &Task, now_ms: i64) -> bool {
    !task.completed && !task.due.is_empty() && now_ms >= expiration_time(task)
}

impl Tasks {
    pub fn load(json: &str) -> Self {
        let mut result = Tasks::default();
        let parsed: Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => {
                result.storage_warning = "Saved tasks could not be read. A fresh list is ready.".into();
                return result;
            }
        };
        let Some(array) = parsed.as_array() else {
            result.storage_warning =
                "Saved tasks had an unexpected format. A fresh list is ready.".into();
            return result;
        };
        let mut seen = HashSet::new();
        let mut entries: Vec<(Task, usize)> = Vec::new();
        for (i, raw) in array.iter().enumerate() {
            if entries.len() >= MAX_TASKS {
                break;
            }
            if let Some(task) = sanitize(raw, i) {
                if seen.insert(task.id.clone()) {
                    entries.push((task, i));
                }
            }
        }
        entries.sort_by(|a, b| a.0.order.cmp(&b.0.order).then(a.1.cmp(&b.1)));
        result.tasks = entries
            .into_iter()
            .enumerate()
            .map(|(i, (mut t, _))| {
                t.order = i as i64;
                t
            })
            .collect();
        result.id_counter = result.tasks.len() as u64;
        result
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.tasks).unwrap_or_else(|_| "[]".into())
    }

    pub fn completed_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.completed).count()
    }

    pub fn active_count(&self) -> usize {
        self.tasks.len() - self.completed_count()
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.tasks.iter().position(|t| t.id == id)
    }


    pub fn for_view(&self, view: View, now_ms: i64) -> Vec<Task> {
        let today = clock::today_key();
        let active = self.tasks.iter().filter(|t| !t.completed && !is_expired(t, now_ms));
        match view {
            View::All => active.cloned().collect(),
            View::Today => active
                .filter(|t| t.due.is_empty() || t.due[..10] == today)
                .cloned()
                .collect(),
            View::Upcoming => active
                .filter(|t| !t.due.is_empty() && t.due[..10] > *today)
                .cloned()
                .collect(),
            View::History => Vec::new(),
        }
    }

    pub fn for_date(&self, key: &str, now_ms: i64) -> Vec<Task> {
        let mut list: Vec<Task> = self
            .tasks
            .iter()
            .filter(|t| !t.completed && !is_expired(t, now_ms) && t.due.get(..10) == Some(key))
            .cloned()
            .collect();
        list.sort_by_key(|t| t.order);
        list
    }

    pub fn counts_by_date(&self) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        for t in self.tasks.iter().filter(|t| !t.completed && t.due.len() >= 10) {
            *counts.entry(t.due[..10].to_string()).or_insert(0) += 1;
        }
        counts
    }

    pub fn completed_tasks(&self) -> Vec<Task> {
        let mut list: Vec<Task> = self.tasks.iter().filter(|t| t.completed).cloned().collect();
        list.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        list
    }

    pub fn expired_tasks(&self, now_ms: i64) -> Vec<Task> {
        let mut list: Vec<Task> =
            self.tasks.iter().filter(|t| is_expired(t, now_ms)).cloned().collect();
        list.sort_by(|a, b| expiration_time(b).cmp(&expiration_time(a)));
        list
    }

    pub fn completed_today(&self) -> usize {
        let today = clock::today_key();
        self.tasks
            .iter()
            .filter(|t| t.completed && t.completed_at > 0 && clock::same_local_day(t.completed_at, &today))
            .count()
    }

    /// Create (`id == None`) or edit a task. Returns a friendly error message.
    pub fn save_task(
        &mut self,
        id: Option<&str>,
        title: &str,
        notes: &str,
        priority: &str,
        due: &str,
        creation_view: View,
    ) -> Result<(), String> {
        if id.is_none() && !matches!(creation_view, View::Today | View::Upcoming) {
            return Err("Open Today or Upcoming to add a task.".into());
        }
        let title = title.trim();
        if title.is_empty() {
            return Err("Give this task a little name first.".into());
        }
        if title.chars().count() > 180 {
            return Err("Keep the title under 180 characters.".into());
        }
        let due = normalize_due(due)
            .map_err(|_| "Use YYYY-MM-DD or YYYY-MM-DD HH:MM for the due date.".to_string())?;
        if id.is_none() && !due.is_empty() && due[..10] < *clock::today_key() {
            return Err("New tasks can be scheduled for today or a future date.".into());
        }
        let priority = match priority.to_lowercase().as_str() {
            p @ ("low" | "normal" | "high") => p.to_string(),
            _ => "normal".into(),
        };
        let notes = truncate(notes, 2000);
        match id {
            Some(id) => {
                let index = self
                    .index_of(id)
                    .ok_or_else(|| "That task is no longer in the list.".to_string())?;
                let task = &mut self.tasks[index];
                task.title = title.to_string();
                task.notes = notes;
                task.priority = priority;
                task.due = due;
            }
            None => {
                if self.tasks.len() >= MAX_TASKS {
                    return Err("This cozy list is full. Finish or remove a task first.".into());
                }
                let order = self.tasks.iter().map(|t| t.order).max().unwrap_or(-1) + 1;
                let now = clock::now_ms();
                let id = format!("{now}-{}", self.id_counter);
                self.id_counter += 1;
                self.tasks.push(Task {
                    id,
                    title: title.to_string(),
                    notes,
                    priority,
                    due,
                    completed: false,
                    created_at: now,
                    completed_at: 0,
                    order,
                });
            }
        }
        self.storage_warning.clear();
        Ok(())
    }

    /// Returns `Some(title)` when the task became completed.
    pub fn toggle_completed(&mut self, id: &str) -> Option<String> {
        let index = self.index_of(id)?;
        let task = &mut self.tasks[index];
        task.completed = !task.completed;
        task.completed_at = if task.completed { clock::now_ms() } else { 0 };
        task.completed.then(|| task.title.clone())
    }

    pub fn delete(&mut self, id: &str) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.tasks.remove(i);
                true
            }
            None => false,
        }
    }

    /// Reorder a subset of active tasks; their slots in the list are reused.
    pub fn reorder(&mut self, ordered_ids: &[String], now_ms: i64) -> bool {
        if ordered_ids.len() < 2 {
            return false;
        }
        let eligible: HashMap<&str, &Task> = self
            .tasks
            .iter()
            .filter(|t| !t.completed && !is_expired(t, now_ms))
            .map(|t| (t.id.as_str(), t))
            .collect();
        let mut selected = HashSet::new();
        for id in ordered_ids {
            if !eligible.contains_key(id.as_str()) || !selected.insert(id.as_str()) {
                return false;
            }
        }
        let slots: Vec<usize> = self
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| selected.contains(t.id.as_str()))
            .map(|(i, _)| i)
            .collect();
        if slots.len() != ordered_ids.len() {
            return false;
        }
        let mut reordered = self.tasks.clone();
        for (slot, id) in slots.iter().zip(ordered_ids) {
            reordered[*slot] = eligible[id.as_str()].clone();
        }
        for (i, t) in reordered.iter_mut().enumerate() {
            t.order = i as i64;
        }
        self.tasks = reordered;
        true
    }

    /// Move `dragged` so it sits right before `target` within `visible_ids`.
    pub fn move_before(&mut self, visible_ids: &[String], dragged: &str, target: &str, now_ms: i64) -> bool {
        if dragged == target {
            return false;
        }
        let mut ids: Vec<String> = visible_ids.to_vec();
        let Some(from) = ids.iter().position(|i| i == dragged) else { return false };
        let item = ids.remove(from);
        let Some(to) = ids.iter().position(|i| i == target) else { return false };
        let to = if from <= to { to + 1 } else { to };
        ids.insert(to.min(ids.len()), item);
        self.reorder(&ids, now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_validation() {
        assert_eq!(normalize_due(""), Ok(String::new()));
        assert_eq!(normalize_due("2026-02-03"), Ok("2026-02-03".into()));
        assert_eq!(normalize_due("2026-02-03T09:05"), Ok("2026-02-03 09:05".into()));
        assert!(normalize_due("2026-02-30").is_err());
        assert!(normalize_due("2026-2-3").is_err());
        assert!(normalize_due("2026-02-03 24:00").is_err());
    }

    #[test]
    fn load_sanitizes_and_orders() {
        let json = r#"[{"id":"b","title":"B","order":2},{"title":"  "},{"id":"a","title":"A","order":1,"priority":"HIGH"},{"id":"a","title":"dup"}]"#;
        let t = Tasks::load(json);
        assert_eq!(t.tasks.len(), 2);
        assert_eq!(t.tasks[0].id, "a");
        assert_eq!(t.tasks[0].priority, "high");
        assert_eq!(t.tasks[1].order, 1);
    }

    #[test]
    fn create_toggle_reorder() {
        let mut t = Tasks::load("[]");
        assert!(t.save_task(None, "", "", "normal", "", View::Today).is_err());
        assert!(t.save_task(None, "x", "", "normal", "", View::All).is_err());
        t.save_task(None, "one", "", "normal", "", View::Today).unwrap();
        t.save_task(None, "two", "", "low", "", View::Today).unwrap();
        t.save_task(None, "three", "", "high", "", View::Today).unwrap();
        let now = clock::now_ms();
        let ids: Vec<String> = t.for_view(View::Today, now).iter().map(|x| x.id.clone()).collect();
        assert!(t.move_before(&ids, &ids[2], &ids[0], now));
        let titles: Vec<String> = t.tasks.iter().map(|x| x.title.clone()).collect();
        assert_eq!(titles, ["three", "one", "two"]);
        assert_eq!(t.toggle_completed(&ids[0]), Some("one".into()));
        assert_eq!(t.completed_count(), 1);
        let back = Tasks::load(&t.to_json());
        assert_eq!(back.tasks, t.tasks);
    }

    #[test]
    fn past_dates_rejected_for_new_tasks() {
        let mut t = Tasks::load("[]");
        assert!(t.save_task(None, "old", "", "normal", "2000-01-01", View::Upcoming).is_err());
    }
}

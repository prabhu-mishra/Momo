//! Our Moments: a small local journal stored as `{"version":1,"records":[...]}`.

use crate::clock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub const MAX_MEMORIES: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub created_at: i64,
    pub category: String,
    pub title: String,
    pub description: String,
    pub source_event_id: String,
}

#[derive(Debug, Default)]
pub struct Memories {
    pub records: Vec<Memory>,
    pub available: bool,
    pub warning: String,
    id_sequence: u64,
}

pub fn allowed_category(category: &str) -> bool {
    matches!(category, "productivity" | "focus" | "bond" | "personal")
}

pub fn category_label(category: &str) -> &'static str {
    match category {
        "productivity" => "PRODUCTIVITY",
        "focus" => "FOCUS MILESTONE",
        "bond" => "OUR BOND",
        _ => "PERSONAL MOMENT",
    }
}

fn clip(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

fn validate(raw: &Value) -> Option<Memory> {
    let obj = raw.as_object()?;
    let s = |k: &str| match obj.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let id = s("id").trim().to_string();
    let category = s("category");
    let title = clip(&s("title"), 90);
    let created_at = match obj.get("createdAt") {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(v)) => v.trim().parse().ok(),
        _ => None,
    }
    .filter(|v: &f64| v.is_finite() && *v > 0.0)?;
    if id.is_empty() || id.chars().count() > 100 || !allowed_category(&category) || title.is_empty() {
        return None;
    }
    Some(Memory {
        id,
        created_at: created_at.floor() as i64,
        category,
        title,
        description: clip(&s("description"), 240),
        source_event_id: clip(&s("sourceEventId"), 140),
    })
}

impl Memories {
    pub fn load(json: &str) -> Self {
        let mut m = Memories { available: true, ..Default::default() };
        let parsed: Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => {
                m.available = false;
                m.warning = "Saved moments could not be read. Nothing was changed.".into();
                return m;
            }
        };
        let source = match &parsed {
            Value::Array(a) => a.clone(),
            Value::Object(o)
                if o.get("records").map(Value::is_array) == Some(true)
                    && matches!(o.get("version").and_then(Value::as_i64), None | Some(0) | Some(1)) =>
            {
                o["records"].as_array().cloned().unwrap_or_default()
            }
            _ => {
                m.available = false;
                m.warning = "Saved moments use an unknown format. Nothing was changed.".into();
                return m;
            }
        };
        let mut ids = HashSet::new();
        let mut sources = HashSet::new();
        for raw in &source {
            let Some(memory) = validate(raw) else {
                return m.invalid();
            };
            if !ids.insert(memory.id.clone())
                || (!memory.source_event_id.is_empty() && !sources.insert(memory.source_event_id.clone()))
            {
                return m.invalid();
            }
            m.records.push(memory);
        }
        m
    }

    fn invalid(mut self) -> Self {
        self.available = false;
        self.warning =
            "Saved moments contain an invalid or duplicate record. Nothing was changed.".into();
        self
    }

    pub fn to_json(&self) -> String {
        json!({ "version": 1, "records": self.records }).to_string()
    }

    pub fn newest_first(&self) -> Vec<Memory> {
        let mut list = self.records.clone();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
        list
    }

    pub fn has_source(&self, source: &str) -> bool {
        !source.is_empty() && self.records.iter().any(|r| r.source_event_id == source)
    }

    /// Ok(true) = added, Ok(false) = duplicate milestone (silently ignored).
    pub fn add(&mut self, category: &str, title: &str, description: &str, source: &str) -> Result<bool, String> {
        if !self.available {
            return Err(self.warning.clone());
        }
        let title = clip(title, 90);
        let description = clip(description, 240);
        let source = clip(source, 140);
        if !allowed_category(category) || title.is_empty() {
            return Err("Add a short title for this moment.".into());
        }
        if self.has_source(&source) {
            return Ok(false);
        }
        if self.records.len() >= MAX_MEMORIES {
            return Err("Your memory shelf is full. Delete a moment to make room.".into());
        }
        let now = clock::now_ms();
        let mut id;
        loop {
            self.id_sequence += 1;
            id = format!("memory-{now}-{}", self.id_sequence);
            if !self.records.iter().any(|r| r.id == id) {
                break;
            }
        }
        self.records.push(Memory {
            id,
            created_at: now,
            category: category.to_string(),
            title,
            description,
            source_event_id: source,
        });
        self.warning.clear();
        Ok(true)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        if !self.available {
            return false;
        }
        let before = self.records.len();
        self.records.retain(|r| r.id != id);
        self.records.len() != before
    }

    pub fn clear(&mut self) -> bool {
        if !self.available {
            return false;
        }
        self.records.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_and_add() {
        let mut m = Memories::load(r#"{"version":1,"records":[]}"#);
        assert!(m.available);
        assert_eq!(m.add("bond", "Hi", "", "affinity-10"), Ok(true));
        assert_eq!(m.add("bond", "Hi again", "", "affinity-10"), Ok(false));
        assert!(m.add("weird", "x", "", "").is_err());
        let back = Memories::load(&m.to_json());
        assert_eq!(back.records, m.records);
    }

    #[test]
    fn invalid_payload_locks_storage() {
        let m = Memories::load(r#"{"version":7,"records":[]}"#);
        assert!(!m.available);
        let m = Memories::load(r#"[{"id":"a","category":"bond","title":"x","createdAt":1},{"id":"a","category":"bond","title":"y","createdAt":2}]"#);
        assert!(!m.available);
    }
}

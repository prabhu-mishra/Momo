//! Tiny INI store compatible with the settings file written by the original
//! QML version of Momo (QtCore.Settings, `[Momo]` section).
//!
//! Values are kept as strings and validated on read, exactly like the old
//! string-backed properties, so a malformed hand edit falls back safely.
//! Writes are atomic (temp file + rename) and only happen when something
//! actually changed; the app batches them with a short debounce.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

const SECTION: &str = "Momo";

#[derive(Debug, Default)]
struct Section {
    name: String,
    entries: Vec<(String, String)>,
}

#[derive(Debug)]
pub struct Settings {
    path: PathBuf,
    sections: Vec<Section>,
    dirty: bool,
}

pub fn default_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("MOMO_SETTINGS_FILE") {
        let explicit = explicit.trim();
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home_dir().join(".config"));
    base.join("momo").join("settings.ini")
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let mut settings = Self::parse(&text);
        settings.path = path;
        settings
    }

    pub fn parse(text: &str) -> Self {
        let mut sections: Vec<Section> = Vec::new();
        let mut current: Option<usize> = None;
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let name = line[1..line.len() - 1].trim().to_string();
                let index = match sections.iter().position(|s| s.name == name) {
                    Some(i) => i,
                    None => {
                        sections.push(Section { name, entries: Vec::new() });
                        sections.len() - 1
                    }
                };
                current = Some(index);
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let index = match current {
                Some(i) => i,
                None => {
                    // QSettings puts keys without a section under [General].
                    sections.push(Section { name: "General".into(), entries: Vec::new() });
                    let i = sections.len() - 1;
                    current = Some(i);
                    i
                }
            };
            let key = key.trim().to_string();
            let value = decode_value(value.trim());
            let entries = &mut sections[index].entries;
            match entries.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = value,
                None => entries.push((key, value)),
            }
        }
        Settings { path: PathBuf::new(), sections, dirty: false }
    }


    fn momo(&self) -> Option<&Section> {
        self.sections.iter().find(|s| s.name == SECTION)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.momo()?
            .entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn str_or(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or(default).to_string()
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        let index = match self.sections.iter().position(|s| s.name == SECTION) {
            Some(i) => i,
            None => {
                self.sections.insert(0, Section { name: SECTION.into(), entries: Vec::new() });
                0
            }
        };
        let entries = &mut self.sections[index].entries;
        match entries.iter_mut().find(|(k, _)| k == key) {
            Some(entry) if entry.1 == value => {}
            Some(entry) => {
                entry.1 = value;
                self.dirty = true;
            }
            None => {
                entries.push((key.to_string(), value));
                self.dirty = true;
            }
        }
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.set(key, if value { "true" } else { "false" });
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = String::with_capacity(4096);
        for section in &self.sections {
            out.push('[');
            out.push_str(&section.name);
            out.push_str("]\n");
            for (key, value) in &section.entries {
                out.push_str(key);
                out.push('=');
                out.push_str(&encode_value(value));
                out.push('\n');
            }
            out.push('\n');
        }
        let tmp = self.path.with_extension("ini.tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(out.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp, &self.path)?;
        self.dirty = false;
        Ok(())
    }

    // ---- validated readers -------------------------------------------------

    pub fn bool_or(&self, key: &str, fallback: bool) -> bool {
        validated_bool(self.get(key).unwrap_or(""), fallback)
    }

    pub fn int_or(&self, key: &str, fallback: i64) -> i64 {
        self.get(key)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v as i64)
            .unwrap_or(fallback)
    }


    pub fn float_or(&self, key: &str, fallback: f64) -> f64 {
        self.get(key)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(fallback)
    }
}

pub fn validated_bool(value: &str, fallback: bool) -> bool {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => true,
        "false" | "0" => false,
        _ => fallback,
    }
}

pub fn parse_count(value: &str, max: u64) -> Option<u64> {
    let value = value.trim();
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok().filter(|v| *v <= max)
}

fn encode_value(value: &str) -> String {
    let needs_quotes = value.starts_with('"')
        || value.starts_with(' ')
        || value.ends_with(' ')
        || value.starts_with(';')
        || value.starts_with('#');
    let mut out = String::with_capacity(value.len() + 2);
    if needs_quotes {
        out.push('"');
    }
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '"' if needs_quotes => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    if needs_quotes {
        out.push('"');
    }
    out
}

fn decode_value(raw: &str) -> String {
    let mut text = raw;
    if let Some(inner) = text.strip_prefix("@String(").and_then(|t| t.strip_suffix(')')) {
        text = inner;
    }
    let quoted = text.len() >= 2 && text.starts_with('"') && text.ends_with('"');
    if quoted {
        text = &text[1..text.len() - 1];
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('x') => {
                // QSettings writes non-Latin-1 characters as \xNNNN.
                let mut hex = String::new();
                while hex.len() < 4 {
                    match chars.peek() {
                        Some(h) if h.is_ascii_hexdigit() => {
                            hex.push(*h);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => {
                        out.push_str("\\x");
                        out.push_str(&hex);
                    }
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_values() {
        let mut s = Settings::parse("[Momo]\nexpression=idle\n");
        s.set("tasksJson", r#"[{"title":"a, b"}]"#);
        s.set("breakText", "\"quoted\" break\nline");
        assert!(s.is_dirty());
        let dir = std::env::temp_dir().join(format!("momo-test-{}", std::process::id()));
        s.path = dir.join("settings.ini");
        s.save().unwrap();
        let loaded = Settings::load(s.path.clone());
        assert_eq!(loaded.get("expression"), Some("idle"));
        assert_eq!(loaded.get("tasksJson"), Some(r#"[{"title":"a, b"}]"#));
        assert_eq!(loaded.get("breakText"), Some("\"quoted\" break\nline"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_qsettings_escapes() {
        let s = Settings::parse("[Momo]\nbreakText=\"Take a \\\"Brake\\\" \\x2661\"\n");
        assert_eq!(s.get("breakText"), Some("Take a \"Brake\" ♡"));
    }

    #[test]
    fn validates() {
        assert!(validated_bool(" TRUE ", false));
        assert!(!validated_bool("0", true));
        assert!(validated_bool("garbage", true));
        assert_eq!(parse_count("12", 100), Some(12));
        assert_eq!(parse_count("-1", 100), None);
        assert_eq!(parse_count("101", 100), None);
    }
}

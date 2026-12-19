//! Momo Link, the brain's side: which phones and tablets are paired, what
//! they're told, and what Momo does with what they send.
//!
//! The UI owns the actual server (`crate::link`). It hands device events to
//! `link_paired` / `link_connection` / `link_message`, and drains
//! `link_outbox` (device id, JSON text) after every change.

use super::{Brain, Expr};
use crate::sound::Sound;
use crate::stats::Stats;
use crate::status;
use crate::timer::{Mode, Phase, PomoPhase};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const PAIRING_MS: i64 = 5 * 60 * 1000;
const MAX_DEVICES: usize = 8;

/// When PC alerts (reminders, timers, breaks) go to a device.
pub const ALERT_MODES: [(&str, &str); 3] = [("off", "Off"), ("away", "When I'm away"), ("always", "Always")];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub token_hash: String,
    #[serde(default = "default_alerts")]
    pub alerts: String,
    #[serde(default)]
    pub battery: Option<u8>,
    #[serde(default)]
    pub charging: bool,
    #[serde(default)]
    pub last_seen_ms: i64,
}

/// Clipboard text larger than this isn't shared (a message is at most 64 KB).
pub const MAX_CLIP: usize = 48 * 1024;

/// A phone notification mirrored on the desktop.
#[derive(Debug, Clone, PartialEq)]
pub enum PhoneNote {
    Show { id: String, title: String, body: String, reply: bool },
    Withdraw { id: String },
}

/// What's needed to answer a phone notification from the PC.
#[derive(Debug, Clone, PartialEq)]
pub struct PhoneNoteInfo {
    pub device: String,
    pub key: String,
    /// "Rahul · WhatsApp"
    pub title: String,
    pub text: String,
    pub reply: bool,
    pub at: i64,
}

fn default_alerts() -> String {
    "away".into()
}

impl Brain {
    pub fn link_enabled(&self) -> bool {
        self.flag("linkEnabled", false)
    }

    pub fn set_link_enabled(&mut self, on: bool) {
        self.settings.set_bool("linkEnabled", on);
        if !on {
            self.link_pairing = None;
            self.link_online.clear();
        }
        self.link_rev += 1;
    }

    pub fn link_devices(&self) -> Vec<Device> {
        serde_json::from_str(&self.settings.str_or("linkDevices", "[]")).unwrap_or_default()
    }

    fn save_link_devices(&mut self, devices: &[Device]) {
        self.settings.set("linkDevices", serde_json::to_string(devices).unwrap_or_else(|_| "[]".into()));
        self.link_rev += 1;
    }

    /// token hash -> device id, for the server's auth check.
    pub fn link_auth(&self) -> HashMap<String, String> {
        self.link_devices().into_iter().map(|d| (d.token_hash, d.id)).collect()
    }

    /// Starts a 5-minute pairing window (switching the link on if needed).
    /// Returns the code.
    pub fn link_start_pairing(&mut self) -> Result<String, String> {
        if self.link_devices().len() >= MAX_DEVICES {
            return Err(format!("Momo can pair with up to {MAX_DEVICES} devices. Remove one first."));
        }
        if !self.link_enabled() {
            self.set_link_enabled(true);
        }
        let code = crate::link::pairing_code();
        self.link_pairing = Some((code.clone(), crate::clock::now_ms() + PAIRING_MS));
        self.link_rev += 1;
        Ok(code)
    }

    pub fn link_cancel_pairing(&mut self) {
        if self.link_pairing.take().is_some() {
            self.link_rev += 1;
        }
    }

    pub fn link_paired(&mut self, id: &str, name: &str, kind: &str, token_hash: &str) {
        let mut devices = self.link_devices();
        devices.retain(|d| d.id != id);
        devices.push(Device {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            token_hash: token_hash.into(),
            alerts: default_alerts(),
            battery: None,
            charging: false,
            last_seen_ms: crate::clock::now_ms(),
        });
        self.save_link_devices(&devices);
        self.link_pairing = None;
        self.play(Sound::Pop);
        let icon = if kind == "tablet" { "📲" } else { "📱" };
        self.show_interaction(&format!("{icon} {name} connected"), "Ab main tere saath wahan bhi hoon ♡", 3, None, 6000, false, true);
    }

    pub fn remove_link_device(&mut self, id: &str) -> bool {
        let mut devices = self.link_devices();
        let before = devices.len();
        devices.retain(|d| d.id != id);
        if devices.len() == before {
            return false;
        }
        self.save_link_devices(&devices);
        self.link_online.remove(id);
        true
    }

    pub fn set_link_device_alerts(&mut self, id: &str, mode: &str) {
        if !ALERT_MODES.iter().any(|(m, _)| *m == mode) {
            return;
        }
        let mut devices = self.link_devices();
        let Some(d) = devices.iter_mut().find(|d| d.id == id) else { return };
        if d.alerts == mode {
            return;
        }
        d.alerts = mode.into();
        self.save_link_devices(&devices);
        self.link_outbox.push((id.into(), json!({ "type": "prefs", "alerts": mode }).to_string()));
    }

    pub fn link_connection(&mut self, id: &str, online: bool) {
        if online {
            self.link_online.insert(id.into());
            self.link_resend = true;
            let alerts = self.link_devices().into_iter().find(|d| d.id == id).map(|d| d.alerts);
            if let Some(mode) = alerts {
                self.link_outbox.push((id.into(), json!({ "type": "prefs", "alerts": mode }).to_string()));
            }
        } else {
            self.link_online.remove(id);
        }
        let mut devices = self.link_devices();
        if let Some(d) = devices.iter_mut().find(|d| d.id == id) {
            d.last_seen_ms = crate::clock::now_ms();
            self.save_link_devices(&devices);
        } else {
            self.link_rev += 1;
        }
    }

    fn device_name(&self, id: &str) -> String {
        self.link_devices().into_iter().find(|d| d.id == id).map_or_else(|| "Phone".into(), |d| d.name)
    }

    fn link_reply(&mut self, id: &str, ok: bool, message: &str) {
        self.link_outbox.push((id.into(), json!({ "type": "result", "ok": ok, "message": message }).to_string()));
    }

    /// Something a device sent.
    pub fn link_message(&mut self, id: &str, msg: &Value) {
        match msg["type"].as_str().unwrap_or("") {
            "add_task" => {
                let text = msg["text"].as_str().unwrap_or("").to_string();
                match self.quick_add(&text) {
                    Ok(label) => self.link_reply(id, true, &format!("Added: {label}")),
                    Err(e) => self.link_reply(id, false, &e),
                }
            }
            "toggle_task" => {
                let task = msg["id"].as_str().unwrap_or("").to_string();
                if self.tasks.tasks.iter().any(|t| t.id == task) {
                    self.toggle_task(&task);
                } else {
                    self.link_reply(id, false, "That task is no longer in the list.");
                }
            }
            "timer" => match msg["action"].as_str() {
                Some("toggle") => self.toggle_timer(),
                Some("focus") if self.timer.pomo_state != Phase::Running => {
                    self.timer.mode = Mode::Pomodoro;
                    self.toggle_timer();
                }
                Some("stop") => self.stop_timer(),
                _ => {}
            },
            "prefs" => {
                if let Some(mode) = msg["alerts"].as_str() {
                    self.set_link_device_alerts(id, mode);
                }
            }
            "battery" => {
                let pct = msg["pct"].as_u64().map(|p| p.min(100) as u8);
                let charging = msg["charging"].as_bool().unwrap_or(false);
                self.link_battery(id, pct, charging);
            }
            "call" => {
                if msg["state"].as_str() == Some("ringing") && self.flag("linkDeviceAlerts", true) {
                    let name = self.device_name(id);
                    self.play(Sound::Timer);
                    self.show_interaction(&format!("📞 {name} baj raha hai"), "Koi call kar raha hai!", 2, None, 15_000, false, true);
                }
            }
            "notif" => self.link_phone_notification(id, msg),
            "notif_removed" => {
                if let Some(key) = msg["key"].as_str() {
                    let nid = note_id(id, key);
                    self.phone_note_info.remove(&nid);
                    self.phone_notes.push(PhoneNote::Withdraw { id: nid });
                }
            }
            "clip" => {
                let text = msg["text"].as_str().unwrap_or("");
                if self.flag("linkClipboard", true) && !text.is_empty() && text.len() <= MAX_CLIP && text != self.link_last_clip {
                    self.link_last_clip = text.to_string();
                    self.clip_out = Some(text.to_string());
                    // Pass it on to the other devices too (phone → PC → tablet).
                    self.link_broadcast_clip(Some(id));
                }
            }
            "replied" => {
                let to = msg["to"].as_str().unwrap_or("them");
                if msg["ok"].as_bool() == Some(true) {
                    self.show_interaction("↩ Reply sent ♡", &format!("To {to}"), 6, None, 4_000, false, true);
                } else {
                    let why = msg["message"].as_str().unwrap_or("The phone couldn't send it.");
                    self.show_interaction("↩ Reply not sent", why, 3, None, 8_000, false, true);
                }
            }
            "sync" => self.link_resend = true,
            _ => {}
        }
    }

    fn link_phone_notification(&mut self, id: &str, msg: &Value) {
        if !self.flag("linkNotifications", true) {
            return;
        }
        let key = msg["key"].as_str().unwrap_or("");
        let app = msg["appName"].as_str().unwrap_or("").trim();
        let title = msg["title"].as_str().unwrap_or("").trim();
        let text = msg["text"].as_str().unwrap_or("").trim();
        if key.is_empty() || (title.is_empty() && text.is_empty()) {
            return;
        }
        let clip = |s: &str, n: usize| -> String {
            if s.chars().count() > n { s.chars().take(n).collect::<String>() + "…" } else { s.to_string() }
        };
        let head = match (app.is_empty(), title.is_empty()) {
            (false, false) => format!("{title} · {app}"),
            (false, true) => app.to_string(),
            _ => title.to_string(),
        };
        let reply = msg["reply"].as_bool().unwrap_or(false);
        let nid = note_id(id, key);
        if self.phone_note_info.len() >= 100 {
            if let Some(old) = self.phone_note_info.iter().min_by_key(|(_, i)| i.at).map(|(k, _)| k.clone()) {
                self.phone_note_info.remove(&old);
            }
        }
        self.phone_note_info.insert(
            nid.clone(),
            PhoneNoteInfo {
                device: id.to_string(),
                key: key.to_string(),
                title: clip(&head, 80),
                text: clip(text, 400),
                reply,
                at: crate::clock::now_ms(),
            },
        );
        self.phone_notes.push(PhoneNote::Show { id: nid, title: clip(&head, 80), body: clip(text, 400), reply });
        if !self.panels.fullscreen && self.flag("linkNotificationBubbles", true) {
            let who = if title.is_empty() { app } else { title };
            self.show_interaction(&format!("📱 {}", clip(who, 40)), &clip(text, 120), 6, None, 7_000, false, true);
        }
    }

    /// Opens the reply box for a phone notification (its "Reply" button).
    pub fn open_phone_reply(&mut self, note: &str) {
        if self.phone_note_info.get(note).is_some_and(|i| i.reply) {
            self.phone_reply_to = Some(note.to_string());
            self.set_panel(|p| p.phone_reply = true);
        }
    }

    pub fn phone_reply_target(&self) -> Option<PhoneNoteInfo> {
        self.phone_reply_to.as_ref().and_then(|n| self.phone_note_info.get(n)).cloned()
    }

    /// Sends the reply typed on the PC to the phone, which answers the
    /// notification the way its own reply box would.
    pub fn send_phone_reply(&mut self, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("Type a reply first.".into());
        }
        let Some(info) = self.phone_reply_target() else {
            return Err("That notification is gone.".into());
        };
        if !self.link_online.contains(&info.device) {
            return Err(format!("{} is offline.", self.device_name(&info.device)));
        }
        let msg = json!({ "type": "reply", "key": info.key, "text": text.chars().take(2000).collect::<String>() });
        self.link_outbox.push((info.device, msg.to_string()));
        self.phone_reply_to = None;
        self.set_panel(|p| p.phone_reply = false);
        Ok(())
    }

    /// The PC clipboard changed (copied on the PC, or set from a device).
    /// `announce` is false for what was already there when watching began.
    pub fn link_pc_clipboard(&mut self, text: &str, announce: bool) {
        if text.is_empty() || text.len() > MAX_CLIP || text == self.link_last_clip {
            return;
        }
        self.link_last_clip = text.to_string();
        if announce {
            self.link_broadcast_clip(None);
        }
    }

    fn link_broadcast_clip(&mut self, except: Option<&str>) {
        if !self.link_enabled() || !self.flag("linkClipboard", true) {
            return;
        }
        let msg = json!({ "type": "clip", "text": self.link_last_clip }).to_string();
        let ids: Vec<String> = self.link_online.iter().filter(|d| Some(d.as_str()) != except).cloned().collect();
        for d in ids {
            self.link_outbox.push((d, msg.clone()));
        }
    }

    fn link_battery(&mut self, id: &str, pct: Option<u8>, charging: bool) {
        let mut devices = self.link_devices();
        let Some(d) = devices.iter_mut().find(|d| d.id == id) else { return };
        let changed = d.battery != pct || d.charging != charging;
        d.battery = pct;
        d.charging = charging;
        let name = d.name.clone();
        if changed {
            self.save_link_devices(&devices);
        }
        let warned = self.link_battery_warned.entry(id.into()).or_insert(0);
        let Some(pct) = pct else { return };
        if charging || pct > 20 {
            *warned = 0;
            return;
        }
        // Warn once at 20% and once more at 10%.
        let bit = if pct <= 10 { 2 } else { 1 };
        if *warned & bit != 0 {
            return;
        }
        *warned |= bit | (bit - 1);
        if self.flag("linkDeviceAlerts", true) {
            self.show_interaction(
                &format!("🔋 {name}: {pct}%"),
                "Phone ko charger pe laga de, warna wo bhi so jaayega. 😴",
                3,
                None,
                12_000,
                false,
                true,
            );
        }
    }

    /// Sends a PC alert to each online device that wants it right now.
    pub(super) fn link_alert(&mut self, kind: &str, title: &str, body: &str, task_id: Option<&str>) {
        if !self.link_enabled() || self.link_online.is_empty() {
            return;
        }
        let msg = json!({ "type": "alert", "kind": kind, "title": title, "body": body, "taskId": task_id }).to_string();
        for d in self.link_devices() {
            let wanted = match d.alerts.as_str() {
                "always" => true,
                "away" => self.away,
                _ => false,
            };
            if wanted && self.link_online.contains(&d.id) {
                self.link_outbox.push((d.id, msg.clone()));
            }
        }
    }

    /// The state sent to devices, and a key that changes only when something
    /// worth re-sending changed (not every millisecond of a running timer).
    pub fn link_state(&self) -> (String, String) {
        let stats: &Stats = &self.stats;
        let (value, _) = status::build(&self.timer, &self.tasks, stats);
        let mut state = value["momo"].clone();
        // A steady mood, not every blink or hover, so devices aren't spammed.
        let mood = match self.expression {
            _ if self.away => "sleepy",
            Expr::Happy | Expr::Headpat => "happy",
            Expr::Pout => "pout",
            Expr::Sleepy => "sleepy",
            Expr::Idle | Expr::Blink | Expr::Curious => "idle",
        };
        state["mood"] = json!(mood);
        state["away"] = json!(self.away);
        state["focus"] = json!(self.timer.pomo_state == Phase::Running && self.timer.pomo_phase == PomoPhase::Focus);
        let mut key_state = state.clone();
        if let Some(t) = key_state["timer"].as_object_mut() {
            t.remove("ms");
            t.remove("time");
        }
        let key = key_state.to_string();
        state["type"] = json!("state");
        (key, state.to_string())
    }
}

/// The desktop notification id for a device's notification.
fn note_id(device: &str, key: &str) -> String {
    let mut h = 0u64;
    for b in key.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as u64);
    }
    format!("phone-{device}-{h:x}")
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

    fn pair(b: &mut Brain, id: &str) {
        b.link_paired(id, &format!("Device {id}"), "phone", &crate::link::hash_token(id));
        b.link_connection(id, true);
    }

    #[test]
    fn pairing_and_registry() {
        let mut b = brain();
        assert!(!b.link_enabled());
        let code = b.link_start_pairing().unwrap();
        assert!(b.link_enabled(), "pairing switches the link on");
        assert_eq!(b.link_pairing.as_ref().unwrap().0, code);
        pair(&mut b, "a1");
        assert!(b.link_pairing.is_none());
        assert_eq!(b.link_auth().get(&crate::link::hash_token("a1")).map(String::as_str), Some("a1"));
        assert!(b.link_resend);
        assert!(b.remove_link_device("a1"));
        assert!(b.link_auth().is_empty());
        assert!(!b.remove_link_device("a1"));
    }

    #[test]
    fn alerts_follow_each_devices_mode() {
        let mut b = brain();
        b.set_link_enabled(true);
        pair(&mut b, "off");
        pair(&mut b, "away");
        pair(&mut b, "always");
        b.set_link_device_alerts("off", "off");
        b.set_link_device_alerts("always", "always");
        b.link_outbox.clear();

        b.link_alert("task", "⏰ Due now", "Submit", Some("t1"));
        let to: Vec<_> = b.link_outbox.drain(..).map(|(id, _)| id).collect();
        assert_eq!(to, vec!["always"]);

        b.away = true;
        b.link_alert("task", "⏰ Due now", "Submit", Some("t1"));
        let sent: Vec<_> = b.link_outbox.drain(..).collect();
        assert_eq!(sent.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), vec!["away", "always"]);
        let msg: Value = serde_json::from_str(&sent[0].1).unwrap();
        assert_eq!(msg["taskId"], "t1");

        // Offline devices get nothing.
        b.link_connection("always", false);
        b.away = false;
        b.link_alert("timer", "Done", "", None);
        assert!(b.link_outbox.is_empty());
    }

    #[test]
    fn device_messages() {
        let mut b = brain();
        b.set_link_enabled(true);
        pair(&mut b, "p");
        b.link_outbox.clear();
        b.link_message("p", &json!({ "type": "add_task", "text": "Gym kal 7pm !" }));
        let reply: Value = serde_json::from_str(&b.link_outbox.pop().unwrap().1).unwrap();
        assert_eq!(reply["ok"], true);
        let id = b.tasks.tasks[0].id.clone();
        b.link_message("p", &json!({ "type": "toggle_task", "id": id }));
        assert!(b.tasks.tasks[0].completed);
        b.link_message("p", &json!({ "type": "timer", "action": "focus" }));
        assert_eq!(b.timer.pomo_state, Phase::Running);
        let (_, state) = b.link_state();
        let state: Value = serde_json::from_str(&state).unwrap();
        assert_eq!(state["focus"], true);
        assert_eq!(state["timer"]["running"], true);

        // Battery: one warning at 20%, another at 10%, reset by charging.
        b.link_message("p", &json!({ "type": "battery", "pct": 19, "charging": false }));
        assert_eq!(b.link_devices()[0].battery, Some(19));
        assert_eq!(b.link_battery_warned["p"], 1);
        b.link_message("p", &json!({ "type": "battery", "pct": 18, "charging": false }));
        b.link_message("p", &json!({ "type": "battery", "pct": 9, "charging": false }));
        assert_eq!(b.link_battery_warned["p"], 3);
        b.link_message("p", &json!({ "type": "battery", "pct": 9, "charging": true }));
        assert_eq!(b.link_battery_warned["p"], 0);
    }

    #[test]
    fn phone_notifications_and_clipboard() {
        let mut b = brain();
        b.set_link_enabled(true);
        pair(&mut b, "phone");
        pair(&mut b, "tab");
        b.link_connection("phone", true);
        b.link_connection("tab", true);
        b.link_outbox.clear();

        b.link_message("phone", &json!({ "type": "notif", "key": "0|com.whatsapp|1", "appName": "WhatsApp", "title": "Rahul", "text": "kal milte hai" }));
        let PhoneNote::Show { id, title, body, reply } = b.phone_notes.remove(0) else { panic!("expected a notification") };
        assert_eq!((title.as_str(), body.as_str(), reply), ("Rahul · WhatsApp", "kal milte hai", false));
        b.link_message("phone", &json!({ "type": "notif_removed", "key": "0|com.whatsapp|1" }));
        assert_eq!(b.phone_notes.pop(), Some(PhoneNote::Withdraw { id }));
        b.link_message("phone", &json!({ "type": "notif", "key": "x", "title": "", "text": "" }));
        assert!(b.phone_notes.is_empty());

        // Reply from the PC.
        b.link_message("phone", &json!({ "type": "notif", "key": "k2", "appName": "WhatsApp", "title": "Rahul", "text": "aaja", "reply": true }));
        let Some(PhoneNote::Show { id, reply: true, .. }) = b.phone_notes.pop() else { panic!("expected a replyable note") };
        b.open_phone_reply(&id);
        assert!(b.panels.phone_reply);
        assert!(b.send_phone_reply("  ").is_err());
        b.link_outbox.clear();
        b.send_phone_reply("aa raha hu").unwrap();
        assert!(!b.panels.phone_reply);
        let (to, sent) = b.link_outbox.pop().unwrap();
        let sent: Value = serde_json::from_str(&sent).unwrap();
        assert_eq!((to.as_str(), sent["key"].as_str(), sent["text"].as_str()), ("phone", Some("k2"), Some("aa raha hu")));

        // Phone → PC clipboard, passed on to the tablet only.
        b.link_message("phone", &json!({ "type": "clip", "text": "hello" }));
        assert_eq!(b.clip_out.take().as_deref(), Some("hello"));
        let sent: Vec<_> = b.link_outbox.drain(..).map(|(d, _)| d).collect();
        assert_eq!(sent, vec!["tab".to_string()]);
        // The PC clipboard watcher then sees the same text: no echo.
        b.link_pc_clipboard("hello", true);
        assert!(b.link_outbox.is_empty());
        // Copied on the PC: both devices get it.
        b.link_pc_clipboard("from pc", true);
        assert_eq!(b.link_outbox.len(), 2);
        // Switched off: nothing moves.
        b.settings.set("linkClipboard", "false");
        b.link_outbox.clear();
        b.link_pc_clipboard("secret", true);
        assert!(b.link_outbox.is_empty());
    }

    #[test]
    fn state_key_ignores_ticking_time() {
        let mut b = brain();
        b.toggle_timer();
        let (k1, s1) = b.link_state();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let (k2, s2) = b.link_state();
        assert_eq!(k1, k2);
        assert_ne!(s1, s2);
    }
}

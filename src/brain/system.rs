//! Momo keeps an eye on the PC: she speaks up when it runs hot, the CPU is
//! stuck at full speed, memory or the disk is nearly full. Each warning has
//! a cooldown, and nothing is said over a fullscreen app (games, videos).

use super::Brain;

const HOT_C: f64 = 90.0;
const BUSY_PCT: f64 = 90.0;
const BUSY_FOR_MS: i64 = 2 * 60 * 1000;
const MEMORY_PCT: f64 = 92.0;
const DISK_PCT: f64 = 95.0;
const COOLDOWN_MS: i64 = 30 * 60 * 1000;
const DISK_COOLDOWN_MS: i64 = 6 * 60 * 60 * 1000;

/// One look at the PC (the UI samples it; the brain decides what to say).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SysReading {
    pub cpu: Option<f64>,
    pub mem_pct: f64,
    pub temp: Option<f64>,
    pub disk_pct: Option<f64>,
}

impl Brain {
    pub fn system_sample(&mut self, r: SysReading, now: i64) {
        let care = self.flag("systemCareEnabled", true) && !self.shutting_down;
        if r.cpu.is_some_and(|c| c >= BUSY_PCT) {
            self.system_busy_since.get_or_insert(now);
        } else if r.cpu.is_some() {
            self.system_busy_since = None;
        }
        if care {
            if let Some(t) = r.temp.filter(|t| *t >= HOT_C) {
                self.system_warn("hot", now, COOLDOWN_MS, &format!("🥵 PC {t:.0}°C pe hai!"), "Thoda aaram de de isko… main pankha jhal rahi hoon. 🪭");
            }
            if let (Some(c), Some(since)) = (r.cpu, self.system_busy_since) {
                if now - since >= BUSY_FOR_MS {
                    self.system_warn("busy", now, COOLDOWN_MS, &format!("💻 CPU {c:.0}% pe atka hai"), "Kaafi der se full speed pe hai. Koi app atak to nahi gaya?");
                }
            }
            if r.mem_pct >= MEMORY_PCT {
                let m = r.mem_pct;
                self.system_warn("memory", now, COOLDOWN_MS, &format!("🧠 RAM {m:.0}% bhar gayi"), "Kuch tabs ya apps band kar de, PC saans le payega.");
            }
            if let Some(d) = r.disk_pct.filter(|d| *d >= DISK_PCT) {
                self.system_warn("disk", now, DISK_COOLDOWN_MS, &format!("💾 Disk {d:.0}% full"), "Thodi safai kar de: Downloads aur cache dekh le.");
            }
        }
        self.system_reading = Some(r);
    }

    fn system_warn(&mut self, kind: &'static str, now: i64, cooldown: i64, title: &str, text: &str) {
        if self.panels.fullscreen || self.system_warned.get(kind).is_some_and(|t| now - t < cooldown) {
            return;
        }
        if self.show_interaction(title, text, 3, None, 12_000, false, true) {
            self.system_warned.insert(kind, now);
            if kind == "hot" {
                self.flash_pose(super::pose::Pose::Fan, 12_000);
            }
        }
    }

    /// Momo's one-line verdict for the PC health card.
    pub fn system_mood(&self) -> &'static str {
        let Some(r) = &self.system_reading else { return "Dekh rahi hoon… ✿" };
        if r.temp.is_some_and(|t| t >= HOT_C) {
            "Bahut garam hai! Thoda aaram de 🥵"
        } else if r.mem_pct >= MEMORY_PCT || r.disk_pct.is_some_and(|d| d >= DISK_PCT) {
            "Jagah kam pad rahi hai… 😣"
        } else if r.cpu.is_some_and(|c| c >= BUSY_PCT) {
            "Full speed pe kaam chal raha hai 💨"
        } else if r.temp.is_some_and(|t| t >= 75.0) || r.cpu.is_some_and(|c| c >= 60.0) {
            "Thoda busy hai, par sab theek ✿"
        } else {
            "Sab badhiya hai, PC khush hai ♡"
        }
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

    #[test]
    fn warns_once_per_cooldown() {
        let mut b = brain();
        let hot = SysReading { cpu: Some(20.0), mem_pct: 40.0, temp: Some(93.0), disk_pct: Some(50.0) };
        b.system_sample(hot.clone(), 1_000);
        assert!(b.system_warned.contains_key("hot"));
        let at = b.system_warned["hot"];
        b.system_sample(hot.clone(), at + 60_000);
        assert_eq!(b.system_warned["hot"], at, "still cooling down");
        assert_eq!(b.system_mood(), "Bahut garam hai! Thoda aaram de 🥵");
    }

    #[test]
    fn busy_only_after_two_minutes() {
        let mut b = brain();
        let busy = SysReading { cpu: Some(97.0), mem_pct: 30.0, temp: Some(60.0), disk_pct: None };
        b.system_sample(busy.clone(), 0);
        b.system_sample(busy.clone(), 60_000);
        assert!(!b.system_warned.contains_key("busy"));
        b.system_sample(busy.clone(), 121_000);
        assert!(b.system_warned.contains_key("busy"));
        // A calm sample resets the streak.
        b.system_sample(SysReading { cpu: Some(10.0), ..busy }, 130_000);
        assert_eq!(b.system_busy_since, None);
    }

    #[test]
    fn quiet_when_off_or_fullscreen() {
        let mut b = brain();
        let full = SysReading { cpu: Some(10.0), mem_pct: 97.0, temp: None, disk_pct: Some(99.0) };
        b.panels.fullscreen = true;
        b.system_sample(full.clone(), 1_000);
        assert!(b.system_warned.is_empty());
        b.panels.fullscreen = false;
        b.settings.set("systemCareEnabled", "false");
        b.system_sample(full, 2_000);
        assert!(b.system_warned.is_empty());
    }
}

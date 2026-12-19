//! How the PC is doing: CPU use, memory, CPU temperature, fans and uptime,
//! read straight from /proc and /sys (cheap file reads, no helper processes).
//! Disk usage comes from GIO in the UI. The GPU is left alone on purpose:
//! asking a sleeping laptop GPU (nvidia-smi) wakes it and costs battery.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    /// CPU use in percent since the previous sample (None on the first one).
    pub cpu: Option<f64>,
    pub mem_used: u64,
    pub mem_total: u64,
    /// CPU package temperature, °C.
    pub temp: Option<f64>,
    /// (label, rpm)
    pub fans: Vec<(String, u32)>,
    pub uptime_s: u64,
    pub cores: usize,
}

impl Snapshot {
    pub fn mem_pct(&self) -> f64 {
        if self.mem_total == 0 { 0.0 } else { self.mem_used as f64 * 100.0 / self.mem_total as f64 }
    }
}

#[derive(Default)]
pub struct Sampler {
    prev: Option<(u64, u64)>,
    temp_path: Option<Option<std::path::PathBuf>>,
}

impl Sampler {
    pub fn sample(&mut self) -> Snapshot {
        let mut s = Snapshot::default();
        if let Some((idle, total)) = fs::read_to_string("/proc/stat").ok().as_deref().and_then(parse_stat) {
            if let Some((pi, pt)) = self.prev {
                s.cpu = cpu_percent((pi, pt), (idle, total));
            }
            self.prev = Some((idle, total));
        }
        if let Some((used, total)) = fs::read_to_string("/proc/meminfo").ok().as_deref().and_then(parse_meminfo) {
            s.mem_used = used;
            s.mem_total = total;
        }
        let path = self.temp_path.get_or_insert_with(find_cpu_temp);
        s.temp = path.as_ref().and_then(|p| read_millideg(p));
        s.fans = read_fans();
        s.uptime_s = fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok())
            .map_or(0, |u| u as u64);
        s.cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        s
    }
}

/// (idle, total) jiffies from the aggregate "cpu" line of /proc/stat.
pub fn parse_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = line.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 4 {
        return None;
    }
    // user nice system idle iowait irq softirq steal (guest is already in user)
    let idle = v[3] + v.get(4).copied().unwrap_or(0);
    let total: u64 = v.iter().take(8).sum();
    Some((idle, total))
}

pub fn cpu_percent(prev: (u64, u64), now: (u64, u64)) -> Option<f64> {
    let dt = now.1.checked_sub(prev.1)?;
    let di = now.0.checked_sub(prev.0)?;
    if dt == 0 {
        return None;
    }
    Some(((dt - di.min(dt)) as f64 * 100.0 / dt as f64).clamp(0.0, 100.0))
}

/// (used, total) bytes; "used" is total minus MemAvailable, like `free`.
pub fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| -> Option<u64> {
        let line = text.lines().find(|l| l.starts_with(name))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
    };
    let total = field("MemTotal:")?;
    let available = field("MemAvailable:")?;
    Some((total.saturating_sub(available), total))
}

fn read_millideg(path: &Path) -> Option<f64> {
    let v: f64 = fs::read_to_string(path).ok()?.trim().parse().ok()?;
    (v > 0.0 && v < 150_000.0).then_some(v / 1000.0)
}

/// The best CPU temperature sensor: the package sensor of coretemp (Intel)
/// or Tctl/Tdie of k10temp/zenpower (AMD), else a thermal zone.
fn find_cpu_temp() -> Option<std::path::PathBuf> {
    let mut best: Option<(u8, std::path::PathBuf)> = None;
    for dir in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let dir = dir.path();
        let name = fs::read_to_string(dir.join("name")).unwrap_or_default();
        let name = name.trim();
        let rank_chip = match name {
            "coretemp" | "k10temp" | "zenpower" => 3,
            "cpu_thermal" | "soc_thermal" => 2,
            "acpitz" => 1,
            _ => continue,
        };
        for i in 1..=64 {
            let input = dir.join(format!("temp{i}_input"));
            if !input.exists() {
                continue;
            }
            let label = fs::read_to_string(dir.join(format!("temp{i}_label"))).unwrap_or_default();
            let rank = temp_rank(rank_chip, label.trim());
            if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                best = Some((rank, input));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Ranks a sensor: the chip's rank, raised for package-level labels.
pub fn temp_rank(chip: u8, label: &str) -> u8 {
    let package = label.starts_with("Package") || label == "Tctl" || label == "Tdie" || label.is_empty();
    chip * 2 + u8::from(package)
}

fn read_fans() -> Vec<(String, u32)> {
    let mut fans = Vec::new();
    let Ok(dirs) = fs::read_dir("/sys/class/hwmon") else { return fans };
    for dir in dirs.flatten() {
        let dir = dir.path();
        for i in 1..=8 {
            let Ok(rpm) = fs::read_to_string(dir.join(format!("fan{i}_input"))) else { continue };
            let Ok(rpm) = rpm.trim().parse::<u32>() else { continue };
            let label = fs::read_to_string(dir.join(format!("fan{i}_label")))
                .map(|l| pretty_fan(l.trim()))
                .unwrap_or_else(|_| format!("Fan {i}"));
            fans.push((label, rpm));
        }
    }
    fans
}

fn pretty_fan(label: &str) -> String {
    match label {
        "cpu_fan" => "CPU fan".into(),
        "gpu_fan" => "GPU fan".into(),
        "" => "Fan".into(),
        other => other.replace('_', " "),
    }
}

pub fn human_bytes(b: u64) -> String {
    let gb = b as f64 / 1024.0 / 1024.0 / 1024.0;
    if gb >= 10.0 { format!("{gb:.0} GB") } else { format!("{gb:.1} GB") }
}

pub fn human_uptime(s: u64) -> String {
    let (d, h, m) = (s / 86_400, s / 3600 % 24, s / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_from_proc_stat() {
        let a = parse_stat("cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 1 2 3 4\n").unwrap();
        let b = parse_stat("cpu  150 0 150 900 0 0 0 0 0 0\n").unwrap();
        assert_eq!(a, (800, 1000));
        assert_eq!(cpu_percent(a, b), Some(50.0));
        assert_eq!(cpu_percent(a, a), None);
    }

    #[test]
    fn memory_uses_available() {
        let m = parse_meminfo("MemTotal:       16000000 kB\nMemFree:  1000 kB\nMemAvailable:    4000000 kB\n").unwrap();
        assert_eq!(m, (12_000_000 * 1024, 16_000_000 * 1024));
    }

    #[test]
    fn package_sensor_wins() {
        assert!(temp_rank(3, "Package id 0") > temp_rank(3, "Core 8"));
        assert!(temp_rank(3, "Tctl") > temp_rank(1, ""));
        assert_eq!(human_uptime(3 * 3600 + 5 * 60), "3h 5m");
        assert_eq!(human_bytes(8 * 1024 * 1024 * 1024 / 10 * 10), "8.0 GB");
    }
}

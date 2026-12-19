//! PC health: a small card with CPU, memory, temperature, disk, fans and
//! uptime, and Momo's verdict. It samples every 2 s only while open.

use super::panel::{label, Panel, PanelOptions};
use super::{Ctx, Window};
use crate::sysinfo::{human_bytes, human_uptime};
use gtk::prelude::*;
use std::rc::Rc;

pub struct SystemCard {
    panel: Panel,
    mood: gtk::Label,
    rows: Vec<Row>,
    fans: gtk::Label,
    uptime: gtk::Label,
}

struct Row {
    value: gtk::Label,
    bar: gtk::LevelBar,
}

fn row(body: &gtk::Box, name: &str) -> Row {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = label(name, "momo-heading");
    title.set_hexpand(true);
    line.append(&title);
    let value = label("…", "momo-muted");
    value.set_xalign(1.0);
    line.append(&value);
    body.append(&line);
    let bar = gtk::LevelBar::for_interval(0.0, 100.0);
    bar.add_css_class("momo-level");
    // Colour steps: calm, busy, too much.
    bar.add_offset_value("calm", 60.0);
    bar.add_offset_value("busy", 85.0);
    bar.add_offset_value("hot", 100.0);
    body.append(&bar);
    Row { value, bar }
}

impl SystemCard {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<SystemCard> {
        let weak = Rc::downgrade(ctx);
        let panel = Panel::new(
            &ctx.app,
            ctx.monitor.borrow().as_ref(),
            PanelOptions { namespace: "momo-system", title: "PC health", subtitle: "", width: 300, icon: None },
            move || {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.system = false));
                }
            },
            |_, _| {},
        );
        let body = &panel.body;
        let mood = label("", "momo-accent");
        body.append(&mood);
        let rows = ["CPU", "Memory", "Temperature", "Disk"].iter().map(|n| row(body, n)).collect();
        let fans = label("", "momo-muted");
        body.append(&fans);
        let uptime = label("", "momo-muted");
        body.append(&uptime);

        let card = Rc::new(SystemCard { panel, mood, rows, fans, uptime });
        card.refresh(ctx);
        let size = card.panel.natural_size();
        let (aw, ah) = ctx.work_area();
        let (x, y) = {
            let b = ctx.brain.borrow();
            let mut x = b.pet_x + 250.0 * b.scale;
            if x + size.0 as f64 > aw as f64 {
                x = b.pet_x - size.0 as f64 - 12.0;
            }
            (x.round() as i32, (b.pet_y + 10.0).round() as i32)
        };
        card.panel.place(x.clamp(0, (aw - size.0).max(0)), y.clamp(0, (ah - size.1).max(0)));
        card.panel.window.present();
        card
    }
}

impl Window for SystemCard {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        self.mood.set_text(ctx.brain.borrow().system_mood());
        let snap = ctx.system.borrow();
        let Some((s, disk)) = snap.as_ref() else { return };
        let set = |i: usize, pct: Option<f64>, text: String| {
            let r: &Row = &self.rows[i];
            r.value.set_text(&text);
            r.bar.set_value(pct.unwrap_or(0.0).clamp(0.0, 100.0));
            r.bar.set_sensitive(pct.is_some());
        };
        set(0, s.cpu, s.cpu.map_or("…".into(), |c| format!("{c:.0}% · {} cores", s.cores)));
        set(1, Some(s.mem_pct()), format!("{} / {}", human_bytes(s.mem_used), human_bytes(s.mem_total)));
        // 100 °C fills the bar.
        set(2, s.temp, s.temp.map_or("no sensor".into(), |t| format!("{t:.0} °C")));
        let disk_pct = disk.map(|(used, total)| if total == 0 { 0.0 } else { used as f64 * 100.0 / total as f64 });
        set(3, disk_pct, disk.map_or("…".into(), |(used, total)| format!("{} / {}", human_bytes(used), human_bytes(total))));
        let fans: Vec<String> = s.fans.iter().map(|(n, rpm)| format!("{n} {rpm} rpm")).collect();
        self.fans.set_text(&if fans.is_empty() { String::new() } else { format!("🌀 {}", fans.join(" · ")) });
        self.fans.set_visible(!fans.is_empty());
        self.uptime.set_text(&format!("⏱ On for {}", human_uptime(s.uptime_s)));
    }

    fn close(&self) {
        self.panel.window.destroy();
    }
}

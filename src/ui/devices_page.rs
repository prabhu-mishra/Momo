//! Settings → Devices: Momo Link for phones and tablets. Switch it on, pair
//! a device with a QR code, and choose per device when PC alerts go to it.

use super::panel::{button, label, wrap_label};
use super::Ctx;
use crate::brain::link::ALERT_MODES;
use crate::clock;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct DevicesPage {
    pub root: gtk::Box,
    allow: gtk::Switch,
    status: gtk::Label,
    list: gtk::Box,
    add: gtk::Button,
    pairing: gtk::Box,
    qr: gtk::DrawingArea,
    qr_modules: Rc<RefCell<Vec<Vec<bool>>>>,
    countdown: gtk::Label,
    device_alerts: gtk::Switch,
    /// Settings flags shown as switches: (key, default, switch).
    flags: Vec<(&'static str, bool, gtk::Switch)>,
    updating: Rc<Cell<bool>>,
    seen: Cell<u64>,
    seen_uri: RefCell<String>,
    tick: RefCell<Option<glib::SourceId>>,
}

fn row(title: &str, detail: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.append(&label(title, "momo-heading"));
    if !detail.is_empty() {
        text.append(&wrap_label(detail, "momo-tiny"));
    }
    row.append(&text);
    control.set_valign(gtk::Align::Center);
    row.append(control);
    row
}

fn ago(ms: i64) -> String {
    let mins = (clock::now_ms() - ms).max(0) / 60_000;
    match mins {
        0 => "just now".into(),
        1..=59 => format!("{mins} min ago"),
        60..=1439 => format!("{}h ago", mins / 60),
        _ => format!("{} days ago", mins / 1440),
    }
}

impl DevicesPage {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<DevicesPage> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_valign(gtk::Align::Start);

        // Phones and tablets
        let sec = gtk::Box::new(gtk::Orientation::Vertical, 10);
        sec.add_css_class("momo-section");
        sec.append(&label("Phones and tablets", "momo-heading"));
        sec.append(&wrap_label(
            "The Momo Link app shows your tasks and timer on Android and brings Momo's reminders with you. \
             It connects over Wi-Fi, or over Tailscale when you're out. The connection is encrypted, \
             and only devices you pair can join.",
            "momo-muted",
        ));
        let allow = gtk::Switch::new();
        sec.append(&row("Allow phones and tablets", "Momo listens on port 47800", &allow));
        let status = wrap_label("", "momo-tiny");
        sec.append(&status);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
        sec.append(&list);

        let add = button("Add device", true);
        add.set_halign(gtk::Align::Start);
        sec.append(&add);

        // Pairing: QR + countdown.
        let pairing = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        pairing.set_visible(false);
        let qr_modules: Rc<RefCell<Vec<Vec<bool>>>> = Rc::new(RefCell::new(Vec::new()));
        let qr = gtk::DrawingArea::new();
        qr.set_content_width(180);
        qr.set_content_height(180);
        {
            let modules = qr_modules.clone();
            qr.set_draw_func(move |_, cr, w, h| {
                let m = modules.borrow();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.rectangle(0.0, 0.0, w as f64, h as f64);
                let _ = cr.fill();
                if m.is_empty() {
                    return;
                }
                let n = m.len() as f64;
                let cell = (w.min(h) as f64 / n).floor();
                let off = ((w.min(h) as f64) - cell * n) / 2.0;
                cr.set_source_rgb(0.29, 0.2, 0.19);
                for (y, r) in m.iter().enumerate() {
                    for (x, dark) in r.iter().enumerate() {
                        if *dark {
                            cr.rectangle(off + x as f64 * cell, off + y as f64 * cell, cell, cell);
                        }
                    }
                }
                let _ = cr.fill();
            });
        }
        pairing.append(&qr);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
        side.set_valign(gtk::Align::Center);
        side.append(&label("Scan with Momo Link", "momo-heading"));
        side.append(&wrap_label(
            "Open the app on your phone or tablet and tap “Pair with a PC”. The code works once.",
            "momo-tiny",
        ));
        let countdown = label("", "momo-accent");
        side.append(&countdown);
        let cancel = button("Cancel", false);
        cancel.add_css_class("momo-small");
        cancel.set_halign(gtk::Align::Start);
        side.append(&cancel);
        pairing.append(&side);
        sec.append(&pairing);
        root.append(&sec);

        // From your devices
        let from = gtk::Box::new(gtk::Orientation::Vertical, 10);
        from.add_css_class("momo-section");
        from.append(&label("From your devices", "momo-heading"));
        let device_alerts = gtk::Switch::new();
        from.append(&row(
            "Phone alerts on the PC",
            "A low phone battery or an incoming call shows up as a bubble. Each device chooses what it sends.",
            &device_alerts,
        ));
        let mut flags = Vec::new();
        for (key, title, detail) in [
            (
                "linkNotifications",
                "Phone notifications on the PC",
                "Notifications from the apps you pick in Momo Link show up on the desktop, and go away when you clear them on the phone.",
            ),
            ("linkNotificationBubbles", "Momo reads them out", "Momo also shows each one in a short bubble."),
            (
                "linkClipboard",
                "Share the clipboard",
                "Text you copy on the PC goes to your devices, and text sent from a device lands on the PC clipboard. Passwords from password managers are never sent.",
            ),
        ] {
            let sw = gtk::Switch::new();
            from.append(&row(title, detail, &sw));
            flags.push((key, true, sw));
        }
        root.append(&from);

        let page = Rc::new(DevicesPage {
            root,
            allow,
            status,
            list,
            add,
            pairing,
            qr,
            qr_modules,
            countdown,
            device_alerts,
            flags,
            updating: Rc::new(Cell::new(false)),
            seen: Cell::new(u64::MAX),
            seen_uri: RefCell::new(String::new()),
            tick: RefCell::new(None),
        });

        {
            let guard = page.updating.clone();
            let w = Rc::downgrade(ctx);
            page.allow.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let on = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_link_enabled(on));
                }
            });
        }
        {
            let guard = page.updating.clone();
            let w = Rc::downgrade(ctx);
            page.device_alerts.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let on = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.settings.set_bool("linkDeviceAlerts", on));
                }
            });
        }
        for (key, _, sw) in &page.flags {
            let guard = page.updating.clone();
            let w = Rc::downgrade(ctx);
            let key = *key;
            sw.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let on = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.settings.set_bool(key, on));
                }
            });
        }
        {
            let w = Rc::downgrade(ctx);
            let p = Rc::downgrade(&page);
            page.add.connect_clicked(move |_| {
                let (Some(ctx), Some(page)) = (w.upgrade(), p.upgrade()) else { return };
                if let Some(Err(e)) = ctx.act_now(|b| b.link_start_pairing().map(|_| ())) {
                    page.status.set_text(&e);
                }
                page.refresh(&ctx);
            });
        }
        {
            let w = Rc::downgrade(ctx);
            cancel.connect_clicked(move |_| {
                if let Some(ctx) = w.upgrade() {
                    ctx.act(|b| b.link_cancel_pairing());
                }
            });
        }
        page.refresh(ctx);
        page
    }

    fn stop_tick(&self) {
        if let Some(id) = self.tick.borrow_mut().take() {
            id.remove();
        }
    }

    pub fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (rev, enabled, devices, online, pairing, device_alerts) = {
            let b = ctx.brain.borrow();
            (
                b.link_rev,
                b.link_enabled(),
                b.link_devices(),
                b.link_online.clone(),
                b.link_pairing.clone(),
                b.flag("linkDeviceAlerts", true),
            )
        };

        // The pairing QR: drawn as soon as the server is up.
        match &pairing {
            Some((_, until)) => {
                let uri = ctx.link_pairing_uri().unwrap_or_default();
                if !uri.is_empty() && *self.seen_uri.borrow() != uri {
                    *self.qr_modules.borrow_mut() = crate::link::qr_matrix(&uri);
                    *self.seen_uri.borrow_mut() = uri;
                    self.qr.queue_draw();
                }
                let left = ((until - clock::now_ms()) / 1000).max(0);
                self.countdown.set_text(&format!("Expires in {}:{:02}", left / 60, left % 60));
                self.pairing.set_visible(true);
                self.add.set_visible(false);
                if self.tick.borrow().is_none() {
                    let w = Rc::downgrade(ctx);
                    let p = Rc::downgrade(self);
                    let id = glib::timeout_add_seconds_local(1, move || {
                        let (Some(ctx), Some(page)) = (w.upgrade(), p.upgrade()) else { return glib::ControlFlow::Break };
                        let expired = ctx.brain.borrow().link_pairing.as_ref().is_none_or(|(_, u)| *u <= clock::now_ms());
                        if expired {
                            page.tick.borrow_mut().take();
                            ctx.act(|b| b.link_cancel_pairing());
                            return glib::ControlFlow::Break;
                        }
                        page.refresh(&ctx);
                        glib::ControlFlow::Continue
                    });
                    *self.tick.borrow_mut() = Some(id);
                }
            }
            None => {
                self.stop_tick();
                self.pairing.set_visible(false);
                self.add.set_visible(enabled);
                self.seen_uri.borrow_mut().clear();
            }
        }

        if rev == self.seen.get() {
            return;
        }
        self.seen.set(rev);
        self.updating.set(true);
        self.allow.set_active(enabled);
        self.device_alerts.set_active(device_alerts);
        {
            let b = ctx.brain.borrow();
            for (key, default, sw) in &self.flags {
                sw.set_active(b.flag(key, *default));
            }
        }
        self.updating.set(false);

        let error = ctx.link_error();
        let status = if !enabled {
            "Off. Nothing is listening.".to_string()
        } else if !error.is_empty() {
            format!("⚠ {error}")
        } else {
            let addrs = crate::link::local_addresses();
            let tailscale = addrs.iter().any(|a| a.starts_with("100."));
            format!(
                "On · reachable at {}{}",
                if addrs.is_empty() { "no network yet".to_string() } else { addrs.join(", ") },
                if tailscale { " (Tailscale works away from home)" } else { " · install Tailscale to stay connected away from home" }
            )
        };
        self.status.set_text(&status);

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        for d in devices {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            text.set_hexpand(true);
            let icon = if d.kind == "tablet" { "📲" } else { "📱" };
            text.append(&label(&format!("{icon} {}", d.name), "momo-heading"));
            let mut detail = if online.contains(&d.id) { "● Online".to_string() } else { format!("Last seen {}", ago(d.last_seen_ms)) };
            if let Some(p) = d.battery {
                detail.push_str(&format!(" · 🔋 {p}%{}", if d.charging { " ⚡" } else { "" }));
            }
            text.append(&label(&detail, if online.contains(&d.id) { "momo-tiny momo-accent" } else { "momo-tiny" }));
            r.append(&text);

            let labels: Vec<&str> = ALERT_MODES.iter().map(|(_, l)| *l).collect();
            let mode = gtk::DropDown::from_strings(&labels);
            mode.add_css_class("momo-dropdown");
            mode.set_valign(gtk::Align::Center);
            mode.set_tooltip_text(Some("When Momo's reminders go to this device"));
            mode.set_selected(ALERT_MODES.iter().position(|(m, _)| *m == d.alerts).unwrap_or(1) as u32);
            {
                let w = Rc::downgrade(ctx);
                let id = d.id.clone();
                mode.connect_selected_notify(move |dd| {
                    let m = ALERT_MODES[(dd.selected() as usize).min(ALERT_MODES.len() - 1)].0;
                    if let Some(ctx) = w.upgrade() {
                        let id = id.clone();
                        ctx.act(move |b| b.set_link_device_alerts(&id, m));
                    }
                });
            }
            r.append(&mode);
            let remove = button("Remove", false);
            remove.add_css_class("momo-small");
            remove.set_valign(gtk::Align::Center);
            {
                let w = Rc::downgrade(ctx);
                let id = d.id.clone();
                remove.connect_clicked(move |_| {
                    if let Some(ctx) = w.upgrade() {
                        let id = id.clone();
                        ctx.act(move |b| {
                            b.remove_link_device(&id);
                        });
                    }
                });
            }
            r.append(&remove);
            self.list.append(&r);
        }
        self.list.set_visible(self.list.first_child().is_some());
    }
}

impl Drop for DevicesPage {
    fn drop(&mut self) {
        if let Some(id) = self.tick.borrow_mut().take() {
            id.remove();
        }
    }
}

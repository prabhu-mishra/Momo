//! Alarms: a big live clock, the list of alarms (switch, delete) and a form
//! to add one (time, weekdays, label). The clock ticks only while open.

use super::panel::{button, label, Panel, PanelOptions};
use super::{Ctx, Window};
use crate::clock::now_ms;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct AlarmWindow {
    panel: Panel,
    clock: gtk::Label,
    date: gtk::Label,
    list: gtk::Box,
    seen: Cell<u64>,
    ticker: RefCell<Option<glib::SourceId>>,
}

fn spin(max: f64, value: f64) -> gtk::SpinButton {
    let s = gtk::SpinButton::with_range(0.0, max, 1.0);
    s.set_value(value);
    s.set_wrap(true);
    s.set_numeric(true);
    s.add_css_class("momo-spin");
    // Two digits: 07, not 7.
    s.connect_output(|s| {
        s.set_text(&format!("{:02}", s.value() as i64));
        glib::Propagation::Stop
    });
    s
}

impl AlarmWindow {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<AlarmWindow> {
        let weak = Rc::downgrade(ctx);
        let panel = Panel::new(
            &ctx.app,
            ctx.monitor.borrow().as_ref(),
            PanelOptions { namespace: "momo-alarms", title: "Alarms", subtitle: "Momo will wake you ♡", width: 330, icon: None },
            move || {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.alarms = false));
                }
            },
            |_, _| {},
        );
        let body = &panel.body;
        let clock = label("", "momo-big-time");
        clock.set_xalign(0.5);
        body.append(&clock);
        let date = label("", "momo-muted");
        date.set_xalign(0.5);
        body.append(&date);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.append(&list);

        let divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        divider.add_css_class("momo-divider");
        body.append(&divider);

        // Add an alarm.
        body.append(&label("New alarm", "momo-heading"));
        let now = chrono::Local::now();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let hour = spin(23.0, chrono::Timelike::hour(&now) as f64);
        let minute = spin(59.0, 0.0);
        row.append(&hour);
        row.append(&label(":", "momo-heading"));
        row.append(&minute);
        let name = gtk::Entry::new();
        name.set_placeholder_text(Some("Label (optional)"));
        name.set_hexpand(true);
        name.set_max_length(60);
        row.append(&name);
        body.append(&row);

        let days = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        days.set_homogeneous(true);
        let day_buttons: Vec<gtk::ToggleButton> = ["M", "T", "W", "T", "F", "S", "S"]
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let b = gtk::ToggleButton::with_label(d);
                b.add_css_class("momo-tab");
                b.set_tooltip_text(Some(["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][i]));
                days.append(&b);
                b
            })
            .collect();
        body.append(&days);
        let hint = label("No days picked: rings once.", "momo-tiny");
        body.append(&hint);
        let add = button("Add alarm", true);
        body.append(&add);
        {
            let weak = Rc::downgrade(ctx);
            let (hour, minute, name, day_buttons) = (hour.clone(), minute.clone(), name.clone(), day_buttons.clone());
            add.connect_clicked(move |_| {
                let Some(ctx) = weak.upgrade() else { return };
                let (h, m) = (hour.value() as u32, minute.value() as u32);
                let mask = day_buttons.iter().enumerate().filter(|(_, b)| b.is_active()).fold(0u8, |acc, (i, _)| acc | (1 << i));
                let text = name.text().to_string();
                name.set_text("");
                day_buttons.iter().for_each(|b| b.set_active(false));
                ctx.act(move |b| {
                    b.add_alarm(h, m, mask, &text);
                });
            });
        }

        let win = Rc::new(AlarmWindow { panel, clock, date, list, seen: Cell::new(u64::MAX), ticker: RefCell::new(None) });
        win.tick();
        {
            let weak = Rc::downgrade(&win);
            *win.ticker.borrow_mut() = Some(glib::timeout_add_seconds_local(1, move || match weak.upgrade() {
                Some(w) => {
                    w.tick();
                    glib::ControlFlow::Continue
                }
                None => glib::ControlFlow::Break,
            }));
        }
        win.refresh(ctx);
        let size = win.panel.natural_size();
        let (aw, ah) = ctx.work_area();
        let (x, y) = {
            let b = ctx.brain.borrow();
            let mut x = b.pet_x + 250.0 * b.scale;
            if x + size.0 as f64 > aw as f64 {
                x = b.pet_x - size.0 as f64 - 12.0;
            }
            (x.round() as i32, (b.pet_y + 10.0).round() as i32)
        };
        win.panel.place(x.clamp(0, (aw - size.0).max(0)), y.clamp(0, (ah - size.1).max(0)));
        win.panel.window.present();
        win
    }

    fn tick(&self) {
        let now = chrono::Local::now();
        self.clock.set_text(&now.format("%H:%M:%S").to_string());
        self.date.set_text(&now.format("%A, %-d %B").to_string());
    }

    fn rebuild(&self, ctx: &Rc<Ctx>) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let alarms = ctx.brain.borrow().alarms();
        if alarms.is_empty() {
            self.list.append(&label("No alarms yet. Add one below ✿", "momo-muted"));
            return;
        }
        let now = now_ms();
        for a in alarms {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.add_css_class("momo-alarm-row");
            let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
            text.set_hexpand(true);
            let time = label(&a.time_label(), "momo-alarm-time");
            if !a.enabled {
                time.add_css_class("momo-off");
            }
            text.append(&time);
            let mut detail = a.days_label();
            if !a.label.is_empty() {
                detail = format!("{} · {}", a.label, detail);
            }
            if let Some(at) = a.next_at(now) {
                let snoozed = if a.snooze_until.is_some() { "snoozed, " } else { "" };
                detail = format!("{detail} · {snoozed}{}", crate::brain::alarm::in_label(at - now));
            }
            text.append(&label(&detail, "momo-tiny"));
            row.append(&text);
            let sw = gtk::Switch::new();
            sw.set_active(a.enabled);
            sw.set_valign(gtk::Align::Center);
            {
                let weak = Rc::downgrade(ctx);
                let id = a.id.clone();
                sw.connect_state_set(move |_, on| {
                    if let Some(ctx) = weak.upgrade() {
                        let id = id.clone();
                        ctx.act(move |b| b.set_alarm_enabled(&id, on));
                    }
                    glib::Propagation::Proceed
                });
            }
            row.append(&sw);
            let del = gtk::Button::with_label("×");
            del.add_css_class("momo-close");
            del.set_valign(gtk::Align::Center);
            del.set_tooltip_text(Some("Delete"));
            {
                let weak = Rc::downgrade(ctx);
                let id = a.id.clone();
                del.connect_clicked(move |_| {
                    if let Some(ctx) = weak.upgrade() {
                        let id = id.clone();
                        ctx.act(move |b| b.remove_alarm(&id));
                    }
                });
            }
            row.append(&del);
            self.list.append(&row);
        }
    }
}

impl Window for AlarmWindow {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let rev = ctx.brain.borrow().alarm_rev;
        if self.seen.get() != rev {
            self.seen.set(rev);
            self.rebuild(ctx);
        }
    }

    fn close(&self) {
        if let Some(id) = self.ticker.borrow_mut().take() {
            id.remove();
        }
        self.panel.window.destroy();
    }
}

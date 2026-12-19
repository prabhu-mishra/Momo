//! Settings → Care → Calendar: the calendars Momo follows (.ics files or
//! links), how far ahead to import, and the last sync result.

use super::panel::{button, label, wrap_label};
use super::Ctx;
use crate::calendar::{is_url, source_label};
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct CalendarSection {
    pub root: gtk::Box,
    list: gtk::Box,
    entry: gtk::Entry,
    error: gtk::Label,
    status: gtk::Label,
    days: gtk::SpinButton,
    updating: Rc<Cell<bool>>,
    seen: Cell<u64>,
}

impl CalendarSection {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<CalendarSection> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("momo-section");
        root.append(&label("Calendar", "momo-heading"));
        root.append(&wrap_label(
            "Events from your calendars become tasks, with reminders. For Google Calendar, copy \
             “Secret address in iCal format” from the calendar's settings.",
            "momo-muted",
        ));

        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.append(&list);

        let add_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let entry = gtk::Entry::new();
        entry.set_hexpand(true);
        entry.set_placeholder_text(Some("https://…/basic.ics or ~/exams.ics"));
        let add = button("Add", true);
        add_row.append(&entry);
        add_row.append(&add);
        root.append(&add_row);
        let error = wrap_label("", "momo-warning");
        error.set_visible(false);
        root.append(&error);

        let days = gtk::SpinButton::with_range(1.0, 30.0, 1.0);
        days.add_css_class("momo-hms");
        days.set_width_chars(3);
        let days_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        days.set_valign(gtk::Align::Center);
        days_box.append(&days);
        days_box.append(&label("days", "momo-tiny"));
        let look = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let look_text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        look_text.set_hexpand(true);
        look_text.append(&label("Look ahead", "momo-heading"));
        look_text.append(&wrap_label("Import events starting in the next…", "momo-tiny"));
        look.append(&look_text);
        days_box.set_valign(gtk::Align::Center);
        look.append(&days_box);
        root.append(&look);

        let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let status = wrap_label("", "momo-tiny");
        status.set_hexpand(true);
        let sync = button("Sync now", false);
        sync.add_css_class("momo-small");
        sync.set_valign(gtk::Align::Center);
        status_row.append(&status);
        status_row.append(&sync);
        root.append(&status_row);

        let section = Rc::new(CalendarSection {
            root,
            list,
            entry,
            error,
            status,
            days,
            updating: Rc::new(Cell::new(false)),
            seen: Cell::new(u64::MAX),
        });

        let submit = {
            let weak_ctx = Rc::downgrade(ctx);
            let weak = Rc::downgrade(&section);
            move || {
                let (Some(ctx), Some(s)) = (weak_ctx.upgrade(), weak.upgrade()) else { return };
                let text = s.entry.text().trim().to_string();
                let result = ctx
                    .act_now(|b| b.add_calendar_source(&text))
                    .unwrap_or_else(|| Err("Momo is busy, try again.".into()));
                match result {
                    Ok(()) => {
                        s.entry.set_text("");
                        s.error.set_visible(false);
                    }
                    Err(e) => {
                        s.error.set_text(&e);
                        s.error.set_visible(true);
                    }
                }
            }
        };
        let submit = Rc::new(submit);
        {
            let submit = submit.clone();
            add.connect_clicked(move |_| submit());
        }
        section.entry.connect_activate(move |_| submit());
        {
            let w = Rc::downgrade(ctx);
            sync.connect_clicked(move |_| {
                if let Some(ctx) = w.upgrade() {
                    ctx.act(|b| b.request_calendar_sync(true));
                }
            });
        }
        {
            let guard = section.updating.clone();
            let w = Rc::downgrade(ctx);
            section.days.connect_value_changed(move |sp| {
                if guard.get() {
                    return;
                }
                let v = sp.value() as i64;
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_calendar_days(v));
                }
            });
        }
        section.refresh(ctx);
        section
    }

    pub fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (rev, sources, status, days) = {
            let b = ctx.brain.borrow();
            (b.calendar_rev, b.calendar_sources(), b.calendar_status(), b.calendar_days())
        };
        if rev == self.seen.get() {
            return;
        }
        self.seen.set(rev);
        self.updating.set(true);
        self.days.set_value(days as f64);
        self.updating.set(false);

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        for source in sources {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            text.set_hexpand(true);
            let icon = if is_url(&source) { "🔗" } else { "📄" };
            text.append(&label(&format!("{icon} {}", source_label(&source)), "momo-heading"));
            let full = label(&source, "momo-tiny");
            full.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            full.set_max_width_chars(44);
            text.append(&full);
            row.append(&text);
            let remove = button("Remove", false);
            remove.add_css_class("momo-small");
            remove.set_valign(gtk::Align::Center);
            let w = Rc::downgrade(ctx);
            remove.connect_clicked(move |_| {
                if let Some(ctx) = w.upgrade() {
                    let source = source.clone();
                    ctx.act(move |b| b.remove_calendar_source(&source));
                }
            });
            row.append(&remove);
            self.list.append(&row);
        }
        self.list.set_visible(self.list.first_child().is_some());
        let status = if status.is_empty() { "No calendars yet.".to_string() } else { status };
        self.status.set_text(&status);
    }
}

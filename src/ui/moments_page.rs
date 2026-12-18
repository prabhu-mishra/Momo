//! Our Moments: the local journal, shown as a page in the Settings Center.

use super::panel::{button, label, wrap_label};
use super::Ctx;
use crate::clock;
use crate::memories::category_label;
use crate::stats::{minutes_label, Day};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

enum Pending {
    None,
    Delete(String, String),
    ClearAll,
}

pub struct MomentsPage {
    pub root: gtk::Box,
    count: gtk::Label,
    clear_all: gtk::Button,
    warning: gtk::Label,
    list: gtk::Box,
    confirm: gtk::Box,
    confirm_title: gtk::Label,
    confirm_text: gtk::Label,
    confirm_btn: gtk::Button,
    title: gtk::Entry,
    note: gtk::Entry,
    message: gtk::Label,
    pending: RefCell<Pending>,
    seen_rev: Cell<u64>,
    streak: gtk::Label,
    today: gtk::Label,
    chart: gtk::DrawingArea,
    week: Rc<RefCell<Vec<(&'static str, Day, bool)>>>,
    seen_stats: Cell<u64>,
}

impl MomentsPage {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<MomentsPage> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_valign(gtk::Align::Start);
        let body = &root;

        // Your rhythm: streak, today, and this week as little bars.
        let rhythm = gtk::Box::new(gtk::Orientation::Vertical, 6);
        rhythm.add_css_class("momo-section");
        let rhead = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let rtitle = label("Your rhythm", "momo-heading");
        rtitle.set_hexpand(true);
        rhead.append(&rtitle);
        let streak = label("", "momo-accent");
        rhead.append(&streak);
        rhythm.append(&rhead);
        let today = label("", "momo-muted");
        rhythm.append(&today);
        let week: Rc<RefCell<Vec<(&'static str, Day, bool)>>> = Rc::new(RefCell::new(Vec::new()));
        let chart = gtk::DrawingArea::new();
        chart.set_content_height(74);
        chart.set_hexpand(true);
        {
            let week = week.clone();
            chart.set_draw_func(move |area, cr, w, h| draw_week(area, cr, w as f64, h as f64, &week.borrow()));
        }
        rhythm.append(&chart);
        rhythm.append(&label("Bars: focus minutes · dots: tasks finished", "momo-tiny"));
        body.append(&rhythm);

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let count = label("", "momo-heading");
        count.set_hexpand(true);
        top.append(&count);
        let clear_all = button("Clear all", false);
        top.append(&clear_all);
        body.append(&top);

        let warning = wrap_label("", "momo-warning");
        body.append(&warning);

        let confirm = gtk::Box::new(gtk::Orientation::Vertical, 6);
        confirm.add_css_class("momo-section");
        let confirm_title = label("", "momo-heading");
        let confirm_text = wrap_label("", "momo-muted");
        let crow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let cancel = button("Cancel", false);
        let confirm_btn = button("Delete moment", true);
        cancel.set_hexpand(true);
        confirm_btn.set_hexpand(true);
        crow.append(&cancel);
        crow.append(&confirm_btn);
        confirm.append(&confirm_title);
        confirm.append(&confirm_text);
        confirm.append(&crow);
        confirm.set_visible(false);
        body.append(&confirm);

        let form = gtk::Box::new(gtk::Orientation::Vertical, 6);
        form.add_css_class("momo-section");
        form.append(&label("Save a personal moment", "momo-heading"));
        let title = gtk::Entry::new();
        title.set_placeholder_text(Some("A short title"));
        title.set_max_length(90);
        let note = gtk::Entry::new();
        note.set_placeholder_text(Some("A little note (optional)"));
        note.set_max_length(240);
        form.append(&title);
        form.append(&note);
        let frow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let message = wrap_label("", "momo-warning");
        message.set_hexpand(true);
        let save = button("Save moment ♡", true);
        frow.append(&message);
        frow.append(&save);
        form.append(&frow);
        body.append(&form);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.append(&list);

        let win = Rc::new(MomentsPage {
            root: root.clone(),
            count,
            clear_all,
            warning,
            list,
            confirm,
            confirm_title,
            confirm_text,
            confirm_btn,
            title,
            note,
            message,
            pending: RefCell::new(Pending::None),
            seen_rev: Cell::new(0),
            streak,
            today,
            chart,
            week,
            seen_stats: Cell::new(0),
        });

        {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            let submit = Rc::new(move || {
                if let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) {
                    win.save(&ctx);
                }
            });
            let s = submit.clone();
            save.connect_clicked(move |_| s());
            let s = submit.clone();
            win.title.connect_activate(move |_| s());
            win.note.connect_activate(move |_| submit());
        }
        {
            let w = Rc::downgrade(&win);
            win.clear_all.connect_clicked(move |_| {
                if let Some(win) = w.upgrade() {
                    *win.pending.borrow_mut() = Pending::ClearAll;
                    win.show_confirm();
                }
            });
        }
        {
            let w = Rc::downgrade(&win);
            cancel.connect_clicked(move |_| {
                if let Some(win) = w.upgrade() {
                    *win.pending.borrow_mut() = Pending::None;
                    win.confirm.set_visible(false);
                }
            });
        }
        {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            win.confirm_btn.connect_clicked(move |_| {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                let pending = std::mem::replace(&mut *win.pending.borrow_mut(), Pending::None);
                win.confirm.set_visible(false);
                ctx.act(move |b| {
                    let changed = match pending {
                        Pending::Delete(id, _) => b.memories.remove(&id),
                        Pending::ClearAll => b.memories.clear(),
                        Pending::None => false,
                    };
                    if changed {
                        b.persist_memories();
                    }
                });
            });
        }

        win
    }

    fn show_confirm(&self) {
        match &*self.pending.borrow() {
            Pending::Delete(_, title) => {
                self.confirm_title.set_text("Delete this moment?");
                self.confirm_text.set_text(&format!("“{title}” will be removed from Our Moments."));
                self.confirm_btn.set_label("Delete moment");
            }
            Pending::ClearAll => {
                self.confirm_title.set_text("Clear every moment?");
                self.confirm_text.set_text("Every saved moment will be removed. This cannot be undone.");
                self.confirm_btn.set_label("Clear all memories");
            }
            Pending::None => return,
        }
        self.confirm.set_visible(true);
    }

    fn save(&self, ctx: &Rc<Ctx>) {
        let title = self.title.text().to_string();
        let note = self.note.text().to_string();
        let result = {
            let mut b = ctx.brain.borrow_mut();
            let r = b.memories.add("personal", &title, &note, "");
            if r.is_ok() {
                b.persist_memories();
            }
            r
        };
        match result {
            Ok(_) => {
                self.title.set_text("");
                self.note.set_text("");
                self.message.set_text("");
                ctx.act(|_| {});
            }
            Err(message) => self.message.set_text(&message),
        }
    }

    fn rebuild(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (records, warning, available) = {
            let b = ctx.brain.borrow();
            (b.memories.newest_first(), b.memories.warning.clone(), b.memories.available)
        };
        self.count.set_text(&format!(
            "{} saved moment{}",
            records.len(),
            if records.len() == 1 { "" } else { "s" }
        ));
        self.clear_all.set_sensitive(available && !records.is_empty());
        self.warning.set_text(&warning);
        self.warning.set_visible(!warning.is_empty());
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        if records.is_empty() {
            let empty = gtk::Box::new(gtk::Orientation::Vertical, 4);
            empty.set_margin_top(10);
            empty.append(&label("No moments saved just yet ♡", "momo-heading"));
            empty.append(&wrap_label(
                "Little milestones and personal memories will find a cozy home here.",
                "momo-muted",
            ));
            self.list.append(&empty);
            return;
        }
        for m in records {
            let card = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            card.add_css_class("momo-task");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
            col.set_hexpand(true);
            let meta = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            meta.append(&label(category_label(&m.category), "momo-caps"));
            meta.append(&label(&clock::timestamp_label(m.created_at), "momo-tiny"));
            col.append(&meta);
            col.append(&wrap_label(&m.title, "momo-task-title"));
            if !m.description.is_empty() {
                col.append(&wrap_label(&m.description, "momo-muted"));
            }
            card.append(&col);
            let del = button("⌫", false);
            del.set_valign(gtk::Align::Start);
            del.set_tooltip_text(Some("Delete this moment"));
            del.set_sensitive(available);
            let w = Rc::downgrade(self);
            let (id, title) = (m.id.clone(), m.title.clone());
            del.connect_clicked(move |_| {
                if let Some(win) = w.upgrade() {
                    *win.pending.borrow_mut() = Pending::Delete(id.clone(), title.clone());
                    win.show_confirm();
                }
            });
            card.append(&del);
            self.list.append(&card);
        }
    }
}

impl MomentsPage {
    pub fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let stats_rev = ctx.brain.borrow().stats_rev + ctx.brain.borrow().tasks_rev;
        if self.seen_stats.get() != stats_rev {
            self.seen_stats.set(stats_rev);
            let b = ctx.brain.borrow();
            let key = clock::today_key();
            let streak = b.stats.streak(&key);
            let best = b.stats.best_streak();
            self.streak.set_text(&match streak {
                0 => "Start a streak today ✿".to_string(),
                n => format!("🔥 {n}-day streak{}", if best > n { format!(" · best {best}") } else { String::new() }),
            });
            let day = b.stats.day(&key);
            self.today.set_text(&format!(
                "Today: {} task{} done · {} focus",
                day.tasks,
                if day.tasks == 1 { "" } else { "s" },
                minutes_label(day.focus_min)
            ));
            *self.week.borrow_mut() = b.stats.week(&key);
            self.chart.queue_draw();
        }
        let rev = ctx.brain.borrow().memories_rev;
        if self.seen_rev.get() != rev {
            self.seen_rev.set(rev);
            self.rebuild(ctx);
        }
    }
}

fn draw_week(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, h: f64, week: &[(&'static str, Day, bool)]) {
    if week.is_empty() {
        return;
    }
    let max_focus = week.iter().map(|d| d.1.focus_min).max().unwrap_or(0).max(30) as f64;
    let slot = w / week.len() as f64;
    let bar_w = (slot * 0.42).min(26.0);
    let base = h - 16.0;
    let top = 14.0;
    for (i, (name, day, is_today)) in week.iter().enumerate() {
        let cx = slot * (i as f64 + 0.5);
        // Track.
        rounded(cr, cx - bar_w / 2.0, top, bar_w, base - top, 5.0);
        cr.set_source_rgb(0.96, 0.91, 0.88);
        let _ = cr.fill();
        // Focus bar.
        if day.focus_min > 0 {
            let bh = ((day.focus_min as f64 / max_focus) * (base - top)).max(6.0);
            rounded(cr, cx - bar_w / 2.0, base - bh, bar_w, bh, 5.0);
            if *is_today {
                cr.set_source_rgb(0.85, 0.57, 0.55);
            } else {
                cr.set_source_rgb(0.91, 0.72, 0.68);
            }
            let _ = cr.fill();
        }
        // Task dots above the bar (max 5, then a plus).
        for n in 0..day.tasks.min(5) {
            cr.arc(cx - 8.0 + n as f64 * 4.0, top - 7.0, 1.6, 0.0, std::f64::consts::TAU);
        }
        cr.set_source_rgb(0.64, 0.40, 0.41);
        let _ = cr.fill();
        // Weekday letter.
        let layout = area.create_pango_layout(Some(name));
        let mut font = gtk::pango::FontDescription::from_string("Sans Bold");
        font.set_absolute_size(10.0 * gtk::pango::SCALE as f64);
        layout.set_font_description(Some(&font));
        let (_, ext) = layout.pixel_extents();
        cr.move_to(cx - ext.width() as f64 / 2.0, base + 3.0);
        if *is_today {
            cr.set_source_rgb(0.64, 0.40, 0.41);
        } else {
            cr.set_source_rgb(0.56, 0.47, 0.44);
        }
        pangocairo::functions::show_layout(cr, &layout);
    }
}

fn rounded(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
}

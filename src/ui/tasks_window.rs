//! Cozy Tasks: Today, Upcoming (calendar), All Tasks and History.

use super::assets::Art;
use super::panel::{button, label, tab_row, wrap_label, Panel, PanelOptions};
use super::{initial_panel_position, Ctx, Window};
use crate::clock::{self, now_ms};
use crate::tasks::{Task, View};
use chrono::Datelike;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct State {
    view: View,
    selected_date: String,
    editing: Option<String>,
    editor_open: bool,
    due_date: String,
    seen_rev: u64,
    status: String,
}

pub struct TasksWindow {
    panel: Panel,
    state: RefCell<State>,
    warning: gtk::Label,
    progress_text: gtk::Label,
    progress: gtk::ProgressBar,
    progress_glyph: gtk::Label,
    rhythm: gtk::Label,
    tabs: Vec<gtk::ToggleButton>,
    status: gtk::Label,
    today_bar: gtk::Box,
    today_label: gtk::Label,
    upcoming_box: gtk::Box,
    calendar: gtk::Calendar,
    add_date_btn: gtk::Button,
    sel_date: gtk::Label,
    past_note: gtk::Label,
    editor: gtk::Box,
    editor_title: gtk::Label,
    title_entry: gtk::Entry,
    notes: gtk::TextView,
    due_btn: gtk::MenuButton,
    due_calendar: gtk::Calendar,
    due_clear: gtk::Button,
    time_check: gtk::CheckButton,
    hour: gtk::SpinButton,
    minute: gtk::SpinButton,
    time_box: gtk::Box,
    priority: Vec<gtk::ToggleButton>,
    save_btn: gtk::Button,
    error: gtk::Label,
    list: gtk::Box,
    updating: Cell<bool>,
}

fn date_from_calendar(c: &gtk::Calendar) -> String {
    let d = c.date();
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day_of_month())
}

fn select_calendar(c: &gtk::Calendar, key: &str) {
    if let Some(d) = clock::parse_date_key(key) {
        if let Ok(dt) = glib::DateTime::from_local(d.year(), d.month() as i32, d.day() as i32, 12, 0, 0.0) {
            c.select_day(&dt);
        }
    }
}

fn priority_label(p: &str) -> &'static str {
    match p {
        "high" => "High priority",
        "low" => "Low priority",
        _ => "Normal priority",
    }
}

fn due_label(due: &str) -> String {
    if due.is_empty() {
        return String::new();
    }
    let date = clock::long_date_label(&due[..10]);
    if due.len() > 10 {
        format!("{date} · {}", &due[11..16])
    } else {
        date
    }
}

fn mini_momo(ctx: &Rc<Ctx>, w: i32, h: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(w);
    area.set_content_height(h);
    let weak = Rc::downgrade(ctx);
    area.set_draw_func(move |_, cr, w, h| {
        let Some(ctx) = weak.upgrade() else { return };
        let Some(img) = ctx.art.get(Art::Idle) else { return };
        let s = (w as f64 / img.w).min(h as f64 / img.h);
        cr.translate((w as f64 - img.w * s) / 2.0, h as f64 - img.h * s);
        cr.scale(s * img.w / img.surface.width() as f64, s * img.h / img.surface.height() as f64);
        if cr.set_source_surface(&img.surface, 0.0, 0.0).is_ok() {
            cr.source().set_filter(cairo::Filter::Good);
            let _ = cr.paint();
        }
    });
    area
}

impl TasksWindow {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<TasksWindow> {
        let weak = Rc::downgrade(ctx);
        let weak2 = Rc::downgrade(ctx);
        let panel = Panel::new(
            &ctx.app,
            ctx.monitor.borrow().as_ref(),
            PanelOptions {
                namespace: "momo-tasks",
                title: "Cozy Tasks",
                subtitle: "A little plan for a softer day ♡   ·   Drag here to move",
                width: 488,
                icon: Some(mini_momo(ctx, 36, 52).upcast()),
            },
            move || {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.tasks = false));
                }
            },
            move |x, y| {
                if let Some(ctx) = weak2.upgrade() {
                    ctx.act(move |b| {
                        b.settings.set("taskWindowX", x.to_string());
                        b.settings.set("taskWindowY", y.to_string());
                    });
                }
            },
        );
        let body = &panel.body;

        let warning = wrap_label("", "momo-warning");
        body.append(&warning);

        let progress_card = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        progress_card.add_css_class("momo-section");
        let pcol = gtk::Box::new(gtk::Orientation::Vertical, 6);
        pcol.set_hexpand(true);
        let progress_text = label("", "momo-heading");
        let progress = gtk::ProgressBar::new();
        pcol.append(&progress_text);
        pcol.append(&progress);
        let rhythm = label("", "momo-tiny");
        pcol.append(&rhythm);
        progress_card.append(&pcol);
        let progress_glyph = label("♡", "momo-heart");
        progress_glyph.set_valign(gtk::Align::Center);
        progress_card.append(&progress_glyph);
        body.append(&progress_card);

        let (tab_box, tabs) = tab_row(&["Today", "Upcoming", "All Tasks", "History"]);
        tab_box.set_homogeneous(true);
        body.append(&tab_box);

        // Everything below the tabs lives in one fixed-height scrolling page,
        // so the window keeps its size across views and with the editor open.
        let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let status = wrap_label("", "momo-muted");
        page.append(&status);

        // Today header.
        let today_bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        today_bar.add_css_class("momo-section");
        let today_label = label("", "momo-heading");
        today_label.set_hexpand(true);
        today_bar.append(&today_label);
        let add_today = button("Add task for today +", true);
        today_bar.append(&add_today);
        page.append(&today_bar);

        // Upcoming header with calendar.
        let upcoming_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let calendar = gtk::Calendar::new();
        upcoming_box.append(&calendar);
        let sel_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        sel_row.add_css_class("momo-section");
        let sel_col = gtk::Box::new(gtk::Orientation::Vertical, 1);
        sel_col.set_valign(gtk::Align::Center);
        sel_col.append(&label("Selected date", "momo-tiny"));
        let sel_date = label("", "momo-heading");
        sel_col.append(&sel_date);
        sel_row.append(&sel_col);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        sel_row.append(&spacer);
        let add_date_btn = button("Add +", true);
        sel_row.append(&add_date_btn);
        upcoming_box.append(&sel_row);
        let past_note = wrap_label(
            "That date has passed. Choose today or a future date to add a task.",
            "momo-warning",
        );
        upcoming_box.append(&past_note);
        page.append(&upcoming_box);

        // Editor.
        let editor = gtk::Box::new(gtk::Orientation::Vertical, 8);
        editor.add_css_class("momo-section");
        let editor_title = label("A little task", "momo-heading");
        editor.append(&editor_title);
        let title_entry = gtk::Entry::new();
        title_entry.set_placeholder_text(Some("What would you like to do?"));
        title_entry.set_max_length(180);
        editor.append(&title_entry);
        let notes = gtk::TextView::new();
        notes.set_wrap_mode(gtk::WrapMode::WordChar);
        notes.set_size_request(-1, 54);
        let notes_hint = label("Notes, if you need them (optional)", "momo-tiny");
        editor.append(&notes_hint);
        editor.append(&notes);
        let due_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let due_btn = gtk::MenuButton::new();
        due_btn.set_hexpand(true);
        due_btn.set_label("Choose due date · optional");
        let due_calendar = gtk::Calendar::new();
        let due_pop = gtk::Popover::new();
        due_pop.set_child(Some(&due_calendar));
        due_btn.set_popover(Some(&due_pop));
        let due_clear = button("×", false);
        due_clear.set_tooltip_text(Some("Clear due date"));
        due_row.append(&due_btn);
        due_row.append(&due_clear);
        editor.append(&due_row);
        let time_check = gtk::CheckButton::with_label("Add a specific time");
        editor.append(&time_check);
        let time_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        time_box.append(&label("Due time", "momo-tiny"));
        let hour = gtk::SpinButton::with_range(0.0, 23.0, 1.0);
        hour.set_wrap(true);
        hour.set_value(9.0);
        let minute = gtk::SpinButton::with_range(0.0, 59.0, 5.0);
        minute.set_wrap(true);
        let fmt = |s: &gtk::SpinButton| {
            s.set_text(&format!("{:02}", s.value() as i64));
            glib::Propagation::Stop
        };
        hour.connect_output(fmt);
        minute.connect_output(fmt);
        time_box.append(&hour);
        time_box.append(&label(":", "momo-heading"));
        time_box.append(&minute);
        time_box.append(&label("(24-hour)", "momo-tiny"));
        editor.append(&time_box);
        let prow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        prow.append(&label("Priority", "momo-tiny"));
        let (pbox, priority) = tab_row(&["Low", "Normal", "High"]);
        pbox.set_hexpand(true);
        prow.append(&pbox);
        editor.append(&prow);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let save_btn = button("Add task", true);
        save_btn.set_hexpand(true);
        let cancel_btn = button("Cancel", false);
        actions.append(&save_btn);
        actions.append(&cancel_btn);
        editor.append(&actions);
        let error = wrap_label("", "momo-warning");
        editor.append(&error);
        page.append(&editor);

        // Task list.
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        page.append(&list);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_min_content_height(470);
        scroller.set_max_content_height(470);
        scroller.set_child(Some(&page));
        body.append(&scroller);

        let today = clock::today_key();
        let win = Rc::new(TasksWindow {
            panel,
            state: RefCell::new(State {
                view: View::Today,
                selected_date: today.clone(),
                editing: None,
                editor_open: false,
                due_date: String::new(),
                seen_rev: 0,
                status: String::new(),
            }),
            warning,
            progress_text,
            progress,
            progress_glyph,
            rhythm,
            tabs,
            status,
            today_bar,
            today_label,
            upcoming_box,
            calendar,
            add_date_btn,
            sel_date,
            past_note,
            editor,
            editor_title,
            title_entry,
            notes,
            due_btn,
            due_calendar,
            due_clear,
            time_check,
            hour,
            minute,
            time_box,
            priority,
            save_btn,
            error,
            list,
            updating: Cell::new(false),
        });
        win.tabs[0].set_active(true);
        win.priority[1].set_active(true);
        select_calendar(&win.calendar, &today);
        win.connect(ctx, add_today, cancel_btn);

        let size = win.panel.natural_size();
        let saved = {
            let b = ctx.brain.borrow();
            (b.settings.int_or("taskWindowX", -1), b.settings.int_or("taskWindowY", -1))
        };
        let (x, y) = initial_panel_position(ctx, saved, (size.0, size.1.max(560)), 260.0);
        win.panel.place(x, y);
        win.panel.window.present();
        win
    }

    fn connect(self: &Rc<Self>, ctx: &Rc<Ctx>, add_today: gtk::Button, cancel: gtk::Button) {
        let views = [View::Today, View::Upcoming, View::All, View::History];
        for (i, tab) in self.tabs.iter().enumerate() {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            let view = views[i];
            tab.connect_toggled(move |t| {
                if !t.is_active() {
                    return;
                }
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    win.switch_view(&ctx, view);
                }
            });
        }
        {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            add_today.connect_clicked(move |_| {
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    win.open_editor(&ctx, None, Some(clock::today_key()));
                }
            });
        }
        {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            self.add_date_btn.connect_clicked(move |_| {
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    let date = win.state.borrow().selected_date.clone();
                    win.open_editor(&ctx, None, Some(date));
                }
            });
        }
        {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            self.calendar.connect_day_selected(move |c| {
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    if win.updating.get() {
                        return;
                    }
                    win.state.borrow_mut().selected_date = date_from_calendar(c);
                    win.rebuild(&ctx);
                }
            });
        }
        for signal in ["next-month", "prev-month", "next-year", "prev-year"] {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            self.calendar.connect_local(signal, false, move |_| {
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    win.mark_calendar(&ctx);
                }
                None
            });
        }
        {
            let win = Rc::downgrade(self);
            self.due_calendar.connect_day_selected(move |c| {
                if let Some(win) = win.upgrade() {
                    if win.updating.get() {
                        return;
                    }
                    win.state.borrow_mut().due_date = date_from_calendar(c);
                    win.update_due_widgets();
                    if let Some(p) = win.due_btn.popover() {
                        p.popdown();
                    }
                }
            });
        }
        {
            let win = Rc::downgrade(self);
            self.due_clear.connect_clicked(move |_| {
                if let Some(win) = win.upgrade() {
                    win.state.borrow_mut().due_date.clear();
                    win.time_check.set_active(false);
                    win.update_due_widgets();
                }
            });
        }
        {
            let win = Rc::downgrade(self);
            self.time_check.connect_toggled(move |_| {
                if let Some(win) = win.upgrade() {
                    win.update_due_widgets();
                }
            });
        }
        {
            let (win, ctx) = (Rc::downgrade(self), Rc::downgrade(ctx));
            let save = move || {
                if let (Some(win), Some(ctx)) = (win.upgrade(), ctx.upgrade()) {
                    win.save(&ctx);
                }
            };
            let save = Rc::new(save);
            let s = save.clone();
            self.save_btn.connect_clicked(move |_| s());
            self.title_entry.connect_activate(move |_| save());
        }
        {
            let win = Rc::downgrade(self);
            cancel.connect_clicked(move |_| {
                if let Some(win) = win.upgrade() {
                    win.close_editor();
                }
            });
        }
    }

    fn switch_view(self: &Rc<Self>, ctx: &Rc<Ctx>, view: View) {
        {
            let mut s = self.state.borrow_mut();
            s.view = view;
            s.status.clear();
            if matches!(view, View::All | View::History) && s.editing.is_none() {
                s.editor_open = false;
            }
            if view == View::Today && s.editor_open && s.editing.is_none() {
                s.due_date = clock::today_key();
            }
        }
        self.update_due_widgets();
        self.rebuild(ctx);
    }

    fn open_editor(self: &Rc<Self>, ctx: &Rc<Ctx>, task: Option<&Task>, date: Option<String>) {
        self.updating.set(true);
        {
            let mut s = self.state.borrow_mut();
            s.editor_open = true;
            s.editing = task.map(|t| t.id.clone());
            s.due_date = match task {
                Some(t) if t.due.len() >= 10 => t.due[..10].to_string(),
                Some(_) => String::new(),
                None => date.unwrap_or_default(),
            };
        }
        self.title_entry.set_text(task.map(|t| t.title.as_str()).unwrap_or(""));
        self.notes.buffer().set_text(task.map(|t| t.notes.as_str()).unwrap_or(""));
        let has_time = task.is_some_and(|t| t.due.len() > 10);
        self.time_check.set_active(has_time);
        if let Some(t) = task.filter(|_| has_time) {
            self.hour.set_value(t.due[11..13].parse().unwrap_or(9.0));
            self.minute.set_value(t.due[14..16].parse().unwrap_or(0.0));
        }
        let p = task.map(|t| t.priority.as_str()).unwrap_or("normal");
        let index = match p {
            "low" => 0,
            "high" => 2,
            _ => 1,
        };
        self.priority[index].set_active(true);
        self.error.set_text("");
        self.editor_title.set_text(if task.is_some() { "Edit a little plan" } else { "A little task" });
        self.save_btn.set_label(if task.is_some() { "Save changes" } else { "Add task" });
        self.updating.set(false);
        self.update_due_widgets();
        self.rebuild(ctx);
        self.title_entry.grab_focus();
    }

    fn close_editor(&self) {
        {
            let mut s = self.state.borrow_mut();
            s.editor_open = false;
            s.editing = None;
        }
        self.editor.set_visible(false);
        self.error.set_text("");
    }

    fn update_due_widgets(&self) {
        let due = self.state.borrow().due_date.clone();
        self.due_btn.set_label(&if due.is_empty() {
            "Choose due date · optional".to_string()
        } else {
            clock::long_date_label(&due)
        });
        self.due_clear.set_visible(!due.is_empty());
        self.time_check.set_sensitive(!due.is_empty());
        self.time_box.set_visible(!due.is_empty() && self.time_check.is_active());
        if !due.is_empty() {
            self.updating.set(true);
            select_calendar(&self.due_calendar, &due);
            self.updating.set(false);
        }
    }

    fn save(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (editing, view, date) = {
            let s = self.state.borrow();
            (s.editing.clone(), s.view, s.due_date.clone())
        };
        let title = self.title_entry.text().to_string();
        let buffer = self.notes.buffer();
        let notes = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
        let priority = ["low", "normal", "high"][self.priority.iter().position(|b| b.is_active()).unwrap_or(1)];
        let due = if date.is_empty() {
            String::new()
        } else if self.time_check.is_active() {
            format!("{date} {:02}:{:02}", self.hour.value() as i64, self.minute.value() as i64)
        } else {
            date
        };
        let result = {
            let mut b = ctx.brain.borrow_mut();
            let r = b.tasks.save_task(editing.as_deref(), &title, &notes, priority, &due, view);
            if r.is_ok() {
                b.persist_tasks();
            }
            r
        };
        match result {
            Ok(()) => {
                self.state.borrow_mut().status =
                    if editing.is_some() { "Saved ♡".into() } else { "Added to your list ♡".into() };
                self.close_editor();
                ctx.act(|_| {});
            }
            Err(message) => self.error.set_text(&message),
        }
    }

    fn mark_calendar(&self, ctx: &Ctx) {
        self.calendar.clear_marks();
        let d = self.calendar.date();
        let prefix = format!("{:04}-{:02}-", d.year(), d.month());
        let counts = ctx.brain.borrow().tasks.counts_by_date();
        for (key, _) in counts.iter().filter(|(k, _)| k.starts_with(&prefix)) {
            if let Ok(day) = key[8..10].parse::<u32>() {
                self.calendar.mark_day(day);
            }
        }
    }

    fn rebuild(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let ctx_rc = ctx.clone();
        let now = now_ms();
        let (view, selected, editor_open, status) = {
            let s = self.state.borrow();
            (s.view, s.selected_date.clone(), s.editor_open, s.status.clone())
        };
        let today = clock::today_key();
        let b = ctx.brain.borrow();
        let tasks = &b.tasks;

        self.warning.set_text(&tasks.storage_warning);
        self.warning.set_visible(!tasks.storage_warning.is_empty());
        let total = tasks.tasks.len();
        let done = tasks.completed_count();
        self.progress_text.set_text(&format!("{done} of {total} tasks complete"));
        self.progress.set_fraction(if total > 0 { done as f64 / total as f64 } else { 0.0 });
        self.progress_glyph.set_text(if tasks.active_count() == 0 { "♡" } else { "✿\u{FE0E}" });
        let mut rhythm = format!("{} done today · {}", tasks.completed_today(), b.rhythm_line());
        if let Some((title, when)) = b.next_deadline() {
            rhythm.push_str(&format!("\n⏳ Next: {title} — {when}"));
        }
        self.rhythm.set_text(&rhythm);
        self.status.set_text(&status);
        self.status.set_visible(!status.is_empty());

        self.today_bar.set_visible(view == View::Today);
        self.today_label.set_text(&clock::long_date_label(&today));
        self.upcoming_box.set_visible(view == View::Upcoming);
        let past = selected < today;
        self.add_date_btn.set_label(&format!("Add {} +", clock::short_date_label(&selected)));
        self.sel_date.set_text(&clock::long_date_label(&selected));
        self.add_date_btn.set_sensitive(!past);
        self.past_note.set_visible(view == View::Upcoming && past);
        self.editor.set_visible(editor_open);

        let (active, empty_title, empty_detail): (Vec<Task>, &str, &str) = match view {
            View::Today => (tasks.for_view(View::Today, now), "Nothing due today ♡", "Add a small task and Momo will keep you company."),
            View::Upcoming => (
                tasks.for_date(&selected, now),
                "Nothing planned for this day ♡",
                "Pick a date on the calendar and add a little plan.",
            ),
            View::All => (tasks.for_view(View::All, now), "No active tasks ♡", "A little breathing room for now."),
            View::History => (Vec::new(), "", ""),
        };
        let completed = tasks.completed_tasks();
        let expired = tasks.expired_tasks(now);
        drop(b);
        if view == View::Upcoming {
            self.mark_calendar(ctx);
        }

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        if view == View::History {
            self.list.append(&label(&format!("Completed · {}", completed.len()), "momo-heading"));
            if completed.is_empty() {
                self.list.append(&wrap_label("No completed tasks yet. Every little win counts. ♡", "momo-muted"));
            }
            for t in &completed {
                let status = format!("Completed {}", clock::timestamp_label(t.completed_at));
                self.list.append(&self.history_card(&ctx_rc, t, &status, "Restore"));
            }
            self.list.append(&label(&format!("Expired · {}", expired.len()), "momo-heading"));
            if expired.is_empty() {
                self.list.append(&wrap_label("No overdue tasks. Momo is proud of you. ✿", "momo-muted"));
            }
            for t in &expired {
                let status = format!("Expired · due {}", due_label(&t.due));
                self.list.append(&self.history_card(&ctx_rc, t, &status, "Reschedule"));
            }
            return;
        }
        if active.is_empty() {
            let empty = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            empty.set_margin_top(8);
            empty.append(&mini_momo(ctx, 40, 60));
            let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
            col.set_valign(gtk::Align::Center);
            col.append(&label(empty_title, "momo-heading"));
            col.append(&wrap_label(empty_detail, "momo-muted"));
            empty.append(&col);
            self.list.append(&empty);
            return;
        }
        let ids: Rc<Vec<String>> = Rc::new(active.iter().map(|t| t.id.clone()).collect());
        for t in &active {
            self.list.append(&self.task_row(&ctx_rc, t, ids.clone()));
        }
    }

    fn task_row(self: &Rc<Self>, ctx: &Rc<Ctx>, t: &Task, ids: Rc<Vec<String>>) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("momo-task");

        let handle = label("⠿", "momo-muted");
        handle.set_valign(gtk::Align::Center);
        handle.set_tooltip_text(Some("Drag to reorder"));
        handle.set_cursor_from_name(Some("grab"));
        let source = gtk::DragSource::new();
        source.set_actions(gtk::gdk::DragAction::MOVE);
        let id = t.id.clone();
        source.connect_prepare(move |_, _, _| Some(gtk::gdk::ContentProvider::for_value(&id.to_value())));
        handle.add_controller(source);
        row.append(&handle);

        let check = gtk::CheckButton::new();
        check.add_css_class("momo-check");
        check.set_valign(gtk::Align::Start);
        check.set_tooltip_text(Some("Mark complete"));
        let weak = Rc::downgrade(ctx);
        let id = t.id.clone();
        check.connect_toggled(move |_| {
            if let Some(ctx) = weak.upgrade() {
                let id = id.clone();
                ctx.act(move |b| b.toggle_task(&id));
            }
        });
        row.append(&check);

        let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
        col.set_hexpand(true);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = wrap_label(&t.title, "momo-task-title");
        title.set_hexpand(true);
        top.append(&title);
        let edit = button("Edit", false);
        let del = button("Delete", false);
        for b in [&edit, &del] {
            b.add_css_class("momo-small");
            b.set_valign(gtk::Align::Start);
        }
        top.append(&edit);
        top.append(&del);
        col.append(&top);
        if !t.notes.trim().is_empty() {
            col.append(&wrap_label(&t.notes, "momo-muted"));
        }
        let meta = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        meta.append(&label(priority_label(&t.priority), &format!("momo-priority-{}", t.priority)));
        if !t.due.is_empty() {
            meta.append(&label(&format!("Due {}", due_label(&t.due)), "momo-tiny"));
            let when = crate::tasks::due_relative(&t.due, now_ms(), chrono::Local::now().date_naive());
            let urgent = when == "overdue" || when.ends_with("min") || when.ends_with('h') || when == "today";
            let chip = label(&when, if urgent { "momo-chip-urgent" } else { "momo-chip" });
            meta.append(&chip);
        }
        col.append(&meta);
        row.append(&col);

        let task = t.clone();
        let win = Rc::downgrade(self);
        let weak = Rc::downgrade(ctx);
        edit.connect_clicked(move |_| {
            if let (Some(win), Some(ctx)) = (win.upgrade(), weak.upgrade()) {
                win.open_editor(&ctx, Some(&task), None);
            }
        });
        let weak = Rc::downgrade(ctx);
        let id = t.id.clone();
        del.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                let id = id.clone();
                ctx.act(move |b| {
                    if b.tasks.delete(&id) {
                        b.persist_tasks();
                    }
                });
            }
        });

        let target = gtk::DropTarget::new(String::static_type(), gtk::gdk::DragAction::MOVE);
        {
            let row = row.clone();
            target.connect_enter(move |_, _, _| {
                row.add_css_class("drop-target");
                gtk::gdk::DragAction::MOVE
            });
        }
        {
            let row = row.clone();
            target.connect_leave(move |_| row.remove_css_class("drop-target"));
        }
        let weak = Rc::downgrade(ctx);
        let target_id = t.id.clone();
        target.connect_drop(move |_, value, _, _| {
            let Ok(dragged) = value.get::<String>() else { return false };
            let Some(ctx) = weak.upgrade() else { return false };
            let (ids, target_id) = (ids.clone(), target_id.clone());
            ctx.act(move |b| {
                if b.tasks.move_before(&ids, &dragged, &target_id, now_ms()) {
                    b.persist_tasks();
                }
            });
            true
        });
        row.add_controller(target);
        row
    }

    fn history_card(self: &Rc<Self>, ctx: &Rc<Ctx>, t: &Task, status: &str, primary: &str) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 3);
        card.add_css_class("momo-task");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = wrap_label(&t.title, "momo-task-title");
        title.set_hexpand(true);
        top.append(&title);
        let main = button(primary, false);
        let del = button("Delete", false);
        for b in [&main, &del] {
            b.add_css_class("momo-small");
            b.set_valign(gtk::Align::Start);
        }
        top.append(&main);
        top.append(&del);
        card.append(&top);
        if !t.notes.trim().is_empty() {
            card.append(&wrap_label(&t.notes, "momo-muted"));
        }
        let meta = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        meta.append(&label(status, "momo-tiny"));
        meta.append(&label(&t.priority.to_uppercase(), &format!("momo-priority-{}", t.priority)));
        card.append(&meta);

        let weak = Rc::downgrade(ctx);
        let task = t.clone();
        let win = Rc::downgrade(self);
        main.connect_clicked(move |_| {
            let Some(ctx) = weak.upgrade() else { return };
            if task.completed {
                let id = task.id.clone();
                ctx.act(move |b| {
                    b.tasks.toggle_completed(&id);
                    b.persist_tasks();
                });
            } else {
                if let Some(win) = win.upgrade() {
                    win.open_editor(&ctx, Some(&task), None);
                }
            }
        });
        let weak = Rc::downgrade(ctx);
        let id = t.id.clone();
        del.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                let id = id.clone();
                ctx.act(move |b| {
                    if b.tasks.delete(&id) {
                        b.persist_tasks();
                    }
                });
            }
        });
        card
    }
}

impl Window for TasksWindow {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let rev = ctx.brain.borrow().tasks_rev;
        if self.state.borrow().seen_rev != rev {
            self.state.borrow_mut().seen_rev = rev;
            self.rebuild(ctx);
        }
    }

    fn close(&self) {
        self.panel.window.destroy();
    }
}

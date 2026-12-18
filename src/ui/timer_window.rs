//! Momo Timer (Countdown, Stopwatch, Brake Time) and its fullscreen view.

use super::panel::{button, label, tab_row, Panel, PanelOptions};
use super::{Ctx, Window};
use crate::brain::Brain;
use crate::timer::{Mode, Phase, PomoPhase, MAX_DURATION_MS};
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

fn spin(max: f64) -> gtk::SpinButton {
    let s = gtk::SpinButton::with_range(0.0, max, 1.0);
    s.set_wrap(false);
    s.add_css_class("momo-hms");
    s.set_width_chars(2);
    s.set_numeric(true);
    s.connect_output(|s| {
        s.set_text(&format!("{:02}", s.value() as i64));
        glib::Propagation::Stop
    });
    s
}

fn hms_row(labels: bool) -> (gtk::Box, [gtk::SpinButton; 3]) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.set_homogeneous(true);
    let spins = [spin(23.0), spin(59.0), spin(59.0)];
    for (i, s) in spins.iter().enumerate() {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        col.append(s);
        if labels {
            let l = label(["HOURS", "MINUTES", "SECONDS"][i], "momo-tiny");
            l.set_xalign(0.5);
            col.append(&l);
        }
        row.append(&col);
    }
    (row, spins)
}

fn hms_value(spins: &[gtk::SpinButton; 3]) -> i64 {
    (spins[0].value() as i64 * 3600 + spins[1].value() as i64 * 60 + spins[2].value() as i64) * 1000
}

fn set_hms(spins: &[gtk::SpinButton; 3], ms: i64) {
    let total = (ms.max(0) + 999) / 1000;
    spins[0].set_value((total / 3600).min(23) as f64);
    spins[1].set_value(((total % 3600) / 60) as f64);
    spins[2].set_value((total % 60) as f64);
}

fn primary_action_label(b: &Brain) -> &'static str {
    let t = &b.timer;
    let state = match t.mode {
        Mode::Pomodoro => t.pomo_state,
        Mode::Stopwatch => t.stopwatch_phase,
        Mode::Countdown => t.phase,
    };
    match state {
        Phase::Running => "Pause",
        Phase::Paused => "Resume",
        Phase::Completed => "Start again",
        Phase::Idle => "Start",
    }
}

fn primary_action(b: &mut Brain) {
    let t = &mut b.timer;
    let events = match t.mode {
        Mode::Pomodoro if t.pomo_state == Phase::Running => t.pause_pomo(),
        Mode::Pomodoro => {
            t.start_pomo();
            Vec::new()
        }
        Mode::Stopwatch => {
            if t.stopwatch_phase == Phase::Running {
                t.pause_stopwatch()
            } else {
                t.start_stopwatch()
            }
            Vec::new()
        }
        Mode::Countdown if t.phase == Phase::Running => t.pause(),
        Mode::Countdown => t.start(),
    };
    b.after_timer_change(events);
}

fn reset_action(b: &mut Brain) {
    match b.timer.mode {
        Mode::Pomodoro => b.timer.reset_pomo_phase(),
        Mode::Stopwatch => b.timer.reset_stopwatch(),
        Mode::Countdown => b.timer.reset(),
    }
    b.after_timer_change(Vec::new());
}

pub struct TimerWindow {
    panel: Panel,
    tabs: Vec<gtk::ToggleButton>,
    status: gtk::Label,
    time: gtk::Label,
    break_label: gtk::Label,
    progress: gtk::ProgressBar,
    sessions: gtk::Label,
    countdown_box: gtk::Box,
    countdown_spins: [gtk::SpinButton; 3],
    pomo_box: gtk::Box,
    phase_tabs: Vec<gtk::ToggleButton>,
    pomo_spins: [gtk::SpinButton; 3],
    pomo_duration_label: gtk::Label,
    pomo_save: gtk::Button,
    interval_label: gtk::Label,
    break_box: gtk::Box,
    break_entry: gtk::Entry,
    break_save: gtk::Button,
    start: gtk::Button,
    fullscreen: gtk::Button,
    updating: Cell<bool>,
    selected_phase: Cell<PomoPhase>,
    seen_rev: Cell<u64>,
    ticker: RefCell<Option<glib::SourceId>>,
}

impl TimerWindow {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<TimerWindow> {
        let weak = Rc::downgrade(ctx);
        let panel = Panel::new(
            &ctx.app,
            ctx.monitor.borrow().as_ref(),
            PanelOptions {
                namespace: "momo-timer",
                title: "Momo Timer",
                subtitle: "",
                width: 340,
                icon: None,
            },
            move || {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.timer = false));
                }
            },
            |_, _| {},
        );
        let body = &panel.body;
        let (tab_box, tabs) = tab_row(&["Countdown", "Stopwatch", "Brake Time"]);
        tab_box.set_homogeneous(true);
        body.append(&tab_box);
        let status = label("", "momo-muted");
        status.set_xalign(0.5);
        body.append(&status);
        let time = label("05:00", "momo-big-time");
        time.set_xalign(0.5);
        body.append(&time);
        let break_label = label("", "momo-accent");
        break_label.set_xalign(0.5);
        body.append(&break_label);
        let progress = gtk::ProgressBar::new();
        body.append(&progress);
        let sessions = label("", "momo-muted");
        sessions.set_xalign(0.5);
        body.append(&sessions);
        let divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        divider.add_css_class("momo-divider");
        body.append(&divider);

        // Countdown controls.
        let countdown_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let (row, countdown_spins) = hms_row(true);
        countdown_box.append(&row);
        let presets = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        presets.set_homogeneous(true);
        for minutes in [1i64, 5, 10, 25] {
            let b = button(&format!("{minutes}m"), false);
            let weak = Rc::downgrade(ctx);
            b.connect_clicked(move |_| {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(move |b| {
                        b.timer.set_duration(minutes * 60_000);
                        b.after_timer_change(Vec::new());
                    });
                }
            });
            presets.append(&b);
        }
        countdown_box.append(&presets);
        body.append(&countdown_box);

        // Brake Time controls.
        let pomo_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        pomo_box.append(&label("BRAKE TIME PHASE LENGTH · H:M:S", "momo-caps"));
        let (phase_box, phase_tabs) = tab_row(&["Focus", "Short break", "Long break"]);
        phase_box.set_homogeneous(true);
        pomo_box.append(&phase_box);
        let (prow, pomo_spins) = hms_row(true);
        pomo_box.append(&prow);
        let save_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let pomo_duration_label = label("Focus duration", "momo-tiny");
        pomo_duration_label.set_hexpand(true);
        let pomo_save = button("Saved", false);
        save_row.append(&pomo_duration_label);
        save_row.append(&pomo_save);
        pomo_box.append(&save_row);
        let interval_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let il = label("LONG BREAK AFTER FOCUS SESSIONS", "momo-caps");
        il.set_hexpand(true);
        let minus = button("−", false);
        minus.add_css_class("momo-mini");
        let interval_label = label("4", "momo-heading");
        let plus = button("+", false);
        plus.add_css_class("momo-mini");
        interval_row.append(&il);
        interval_row.append(&minus);
        interval_row.append(&interval_label);
        interval_row.append(&plus);
        pomo_box.append(&interval_row);
        body.append(&pomo_box);

        // Break message.
        let break_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        break_box.append(&label("BREAK MESSAGE", "momo-caps"));
        let brow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let break_entry = gtk::Entry::new();
        break_entry.set_placeholder_text(Some("Take a Brake!"));
        break_entry.set_max_length(80);
        break_entry.set_hexpand(true);
        let break_save = button("Saved", false);
        brow.append(&break_entry);
        brow.append(&break_save);
        break_box.append(&brow);
        body.append(&break_box);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let start = button("Start", true);
        start.set_hexpand(true);
        let reset = button("Reset", false);
        let fullscreen = button("Fullscreen", false);
        actions.append(&start);
        actions.append(&reset);
        actions.append(&fullscreen);
        body.append(&actions);

        let win = Rc::new(TimerWindow {
            panel,
            tabs,
            status,
            time,
            break_label,
            progress,
            sessions,
            countdown_box,
            countdown_spins,
            pomo_box,
            phase_tabs,
            pomo_spins,
            pomo_duration_label,
            pomo_save,
            interval_label,
            break_box,
            break_entry,
            break_save,
            start,
            fullscreen,
            updating: Cell::new(false),
            selected_phase: Cell::new(PomoPhase::Focus),
            seen_rev: Cell::new(0),
            ticker: RefCell::new(None),
        });

        // Wire controls.
        for (i, mode) in [Mode::Countdown, Mode::Stopwatch, Mode::Pomodoro].into_iter().enumerate() {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            win.tabs[i].connect_toggled(move |t| {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                if !t.is_active() || win.updating.get() {
                    return;
                }
                ctx.act(move |b| {
                    b.timer.select_mode(mode);
                    b.after_timer_change(Vec::new());
                });
            });
        }
        for spin in &win.countdown_spins {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            spin.connect_value_changed(move |_| {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                if win.updating.get() {
                    return;
                }
                let ms = hms_value(&win.countdown_spins);
                ctx.act(move |b| {
                    b.timer.set_duration(ms);
                    b.after_timer_change(Vec::new());
                });
            });
        }
        for (i, phase) in [PomoPhase::Focus, PomoPhase::ShortBreak, PomoPhase::LongBreak].into_iter().enumerate() {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            win.phase_tabs[i].connect_toggled(move |t| {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                if !t.is_active() {
                    return;
                }
                win.selected_phase.set(phase);
                win.load_pomo_draft(&ctx);
            });
        }
        for spin in &win.pomo_spins {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            spin.connect_value_changed(move |_| {
                if let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) {
                    if !win.updating.get() {
                        win.update_pomo_save(&ctx);
                    }
                }
            });
        }
        {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            win.pomo_save.connect_clicked(move |_| {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                let (phase, ms) = (win.selected_phase.get(), hms_value(&win.pomo_spins));
                ctx.act(move |b| {
                    if b.timer.set_pomo_duration(phase, ms) {
                        b.after_timer_change(Vec::new());
                    }
                });
            });
        }
        for (button, delta) in [(minus, -1i64), (plus, 1)] {
            let c = Rc::downgrade(ctx);
            button.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(move |b| {
                        b.timer.adjust_long_break_interval(delta);
                        b.after_timer_change(Vec::new());
                    });
                }
            });
        }
        {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            win.break_entry.connect_changed(move |_| {
                if let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) {
                    win.update_break_save(&ctx);
                }
            });
        }
        {
            let (w, c) = (Rc::downgrade(&win), Rc::downgrade(ctx));
            let save = Rc::new(move || {
                let (Some(win), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
                let text = win.break_entry.text().trim().to_string();
                let text = if text.is_empty() { "Take a Brake!".to_string() } else { text };
                ctx.act(move |b| b.set_break_text(&text));
            });
            let s = save.clone();
            win.break_save.connect_clicked(move |_| s());
            win.break_entry.connect_activate(move |_| save());
        }
        {
            let c = Rc::downgrade(ctx);
            win.start.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(primary_action);
                }
            });
        }
        {
            let c = Rc::downgrade(ctx);
            reset.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(reset_action);
                }
            });
        }
        {
            let c = Rc::downgrade(ctx);
            win.fullscreen.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.fullscreen = true));
                }
            });
        }

        win.break_entry.set_text(&ctx.brain.borrow().break_text());
        win.phase_tabs[0].set_active(true);
        win.load(ctx);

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

    fn load_pomo_draft(&self, ctx: &Ctx) {
        let ms = ctx.brain.borrow().timer.pomo_duration_for(self.selected_phase.get());
        self.updating.set(true);
        set_hms(&self.pomo_spins, ms);
        self.updating.set(false);
        self.pomo_duration_label.set_text(&format!("{} duration", self.selected_phase.get().label()));
        self.update_pomo_save(ctx);
    }

    fn update_pomo_save(&self, ctx: &Ctx) {
        let b = ctx.brain.borrow();
        let draft = hms_value(&self.pomo_spins);
        let dirty = draft != b.timer.pomo_duration_for(self.selected_phase.get());
        let valid = (1000..=MAX_DURATION_MS).contains(&draft) && b.timer.pomo_state != Phase::Running;
        self.pomo_save.set_label(if dirty { "Save" } else { "Saved" });
        self.pomo_save.set_sensitive(dirty && valid);
    }

    fn update_break_save(&self, ctx: &Ctx) {
        let current = ctx.brain.borrow().break_text();
        let dirty = self.break_entry.text().trim() != current.trim();
        self.break_save.set_label(if dirty { "Save" } else { "Saved" });
        self.break_save.set_sensitive(dirty);
    }

    /// Full refresh of every control (on state changes).
    fn load(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let b = ctx.brain.borrow();
        let t = &b.timer;
        self.updating.set(true);
        let index = match t.mode {
            Mode::Countdown => 0,
            Mode::Stopwatch => 1,
            Mode::Pomodoro => 2,
        };
        self.tabs[index].set_active(true);
        set_hms(&self.countdown_spins, t.duration_ms);
        for s in &self.countdown_spins {
            s.set_sensitive(t.can_edit_duration());
        }
        self.updating.set(false);
        self.countdown_box.set_visible(t.mode == Mode::Countdown);
        self.pomo_box.set_visible(t.mode == Mode::Pomodoro);
        self.break_box.set_visible(t.mode != Mode::Stopwatch);
        self.progress.set_visible(t.mode == Mode::Pomodoro);
        self.sessions.set_visible(t.mode == Mode::Pomodoro);
        self.sessions.set_text(&format!("Completed focus sessions: {}", t.completed_focus_sessions));
        self.interval_label.set_text(&t.long_break_interval.to_string());
        self.fullscreen.set_visible(t.mode != Mode::Stopwatch);
        self.start.set_label(primary_action_label(&b));
        let running = t.anything_running();
        drop(b);
        self.load_pomo_draft(ctx);
        self.update_break_save(ctx);
        self.update_live(ctx);
        self.set_ticker(ctx, running);
    }

    /// Cheap per-tick update of the time display only.
    fn update_live(&self, ctx: &Ctx) {
        let b = ctx.brain.borrow();
        let t = &b.timer;
        self.status.set_text(&t.status_text());
        self.time.set_text(&t.time_text());
        let visible = t.break_message_visible(t.mode);
        self.break_label.set_visible(visible);
        self.break_label.set_text(&b.break_text());
        self.progress.set_fraction(t.pomo_progress());
    }

    fn set_ticker(self: &Rc<Self>, ctx: &Rc<Ctx>, running: bool) {
        let mut ticker = self.ticker.borrow_mut();
        if !running {
            if let Some(id) = ticker.take() {
                id.remove();
            }
            return;
        }
        if ticker.is_some() {
            return;
        }
        let stopwatch = ctx.brain.borrow().timer.mode == Mode::Stopwatch;
        let (w, c) = (Rc::downgrade(self), Rc::downgrade(ctx));
        *ticker = Some(glib::timeout_add_local(
            Duration::from_millis(if stopwatch { 100 } else { 250 }),
            move || match (w.upgrade(), c.upgrade()) {
                (Some(win), Some(ctx)) => {
                    win.update_live(&ctx);
                    glib::ControlFlow::Continue
                }
                _ => glib::ControlFlow::Break,
            },
        ));
    }
}

impl Window for TimerWindow {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let rev = ctx.brain.borrow().timer_rev;
        if self.seen_rev.get() != rev {
            self.seen_rev.set(rev);
            // Mode switches change the tick rate.
            if let Some(id) = self.ticker.borrow_mut().take() {
                id.remove();
            }
            self.load(ctx);
        }
    }

    fn close(&self) {
        if let Some(id) = self.ticker.borrow_mut().take() {
            id.remove();
        }
        self.panel.window.destroy();
    }
}

// ---- fullscreen -----------------------------------------------------------------------

pub struct Fullscreen {
    window: gtk::Window,
    mode_label: gtk::Label,
    time: gtk::Label,
    break_label: gtk::Label,
    progress: gtk::ProgressBar,
    toggle: gtk::Button,
    seen_rev: Cell<u64>,
    ticker: RefCell<Option<glib::SourceId>>,
}

impl Fullscreen {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Fullscreen> {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).build();
        window.add_css_class("momo-fullscreen");
        window.init_layer_shell();
        window.set_namespace(Some("momo-fullscreen"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_exclusive_zone(-1);
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            window.set_anchor(edge, true);
        }
        window.set_monitor(ctx.monitor.borrow().as_ref());

        let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
        root.set_valign(gtk::Align::Fill);
        root.set_halign(gtk::Align::Fill);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 14);
        inner.set_valign(gtk::Align::Center);
        inner.set_halign(gtk::Align::Center);
        inner.set_vexpand(true);
        let caps = gtk::Label::new(Some("MOMO TIMER"));
        caps.add_css_class("momo-caps");
        let mode_label = gtk::Label::new(None);
        mode_label.add_css_class("momo-fs-mode");
        let time = gtk::Label::new(Some("00:00"));
        time.add_css_class("momo-huge-time");
        let break_label = gtk::Label::new(None);
        break_label.add_css_class("momo-break");
        let progress = gtk::ProgressBar::new();
        progress.set_size_request(520, -1);
        progress.set_margin_top(6);
        progress.set_margin_bottom(10);
        progress.set_halign(gtk::Align::Center);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        actions.set_halign(gtk::Align::Center);
        let toggle = gtk::Button::with_label("Start");
        toggle.add_css_class("momo-primary");
        let reset = gtk::Button::with_label("Reset");
        let back = gtk::Button::with_label("Return");
        actions.append(&toggle);
        actions.append(&reset);
        actions.append(&back);
        for w in [caps.upcast_ref::<gtk::Widget>(), mode_label.upcast_ref(), time.upcast_ref(), break_label.upcast_ref(), progress.upcast_ref(), actions.upcast_ref()] {
            inner.append(w);
        }
        root.append(&inner);
        window.set_child(Some(&root));

        let close = {
            let c = Rc::downgrade(ctx);
            Rc::new(move || {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(|b| b.set_panel(|p| p.fullscreen = false));
                }
            })
        };
        {
            let close = close.clone();
            back.connect_clicked(move |_| close());
        }
        {
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
        }
        {
            let c = Rc::downgrade(ctx);
            toggle.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(primary_action);
                }
            });
        }
        {
            let c = Rc::downgrade(ctx);
            reset.connect_clicked(move |_| {
                if let Some(ctx) = c.upgrade() {
                    ctx.act(reset_action);
                }
            });
        }
        let fs = Rc::new(Fullscreen {
            window,
            mode_label,
            time,
            break_label,
            progress,
            toggle,
            seen_rev: Cell::new(0),
            ticker: RefCell::new(None),
        });
        reset.set_label(if ctx.brain.borrow().timer.mode == Mode::Pomodoro { "Reset phase" } else { "Reset" });
        fs.window.present();
        let (w, c) = (Rc::downgrade(&fs), Rc::downgrade(ctx));
        *fs.ticker.borrow_mut() = Some(glib::timeout_add_local(Duration::from_millis(250), move || {
            match (w.upgrade(), c.upgrade()) {
                (Some(fs), Some(ctx)) => {
                    fs.update(&ctx);
                    glib::ControlFlow::Continue
                }
                _ => glib::ControlFlow::Break,
            }
        }));
        fs
    }

    fn update(&self, ctx: &Ctx) {
        let b = ctx.brain.borrow();
        let t = &b.timer;
        let pomo = t.mode == Mode::Pomodoro;
        self.mode_label.set_text(&if pomo {
            format!("BRAKE TIME · {}", t.pomo_phase.label().to_uppercase())
        } else {
            "COUNTDOWN".to_string()
        });
        self.time.set_text(&t.time_text());
        let text = b.break_text();
        self.break_label.set_text(if text.trim().is_empty() { "Take a Brake!" } else { text.trim() });
        self.break_label.set_visible(t.break_message_visible(t.mode));
        let fraction = if pomo {
            t.pomo_progress()
        } else if t.duration_ms > 0 {
            1.0 - t.remaining_ms() as f64 / t.duration_ms as f64
        } else {
            0.0
        };
        self.progress.set_fraction(fraction.clamp(0.0, 1.0));
        self.toggle.set_label(primary_action_label(&b));
    }
}

impl Window for Fullscreen {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let rev = ctx.brain.borrow().timer_rev;
        if self.seen_rev.get() != rev {
            self.seen_rev.set(rev);
            self.update(ctx);
        }
    }

    fn close(&self) {
        if let Some(id) = self.ticker.borrow_mut().take() {
            id.remove();
        }
        self.window.destroy();
    }
}

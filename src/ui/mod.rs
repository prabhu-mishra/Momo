//! GTK front-end. One shared [`Ctx`] owns the brain and every surface.
//!
//! Event flow: a widget callback calls [`Ctx::act`], which mutates the brain,
//! re-evaluates its bindings and then [`Ctx::sync`]s the widgets. A single
//! GLib timeout is armed for the brain's next deadline, so nothing polls.

pub mod assets;
pub mod bubble;
pub mod calendar_section;
pub mod devices_page;
pub mod moments_page;
pub mod panel;
pub mod pet;
pub mod alarm_ring;
pub mod alarm_window;
pub mod phone_reply;
pub mod system_card;
pub mod quick_add;
pub mod settings_window;
pub mod tasks_window;
pub mod timer_window;

use crate::battery::Battery;
use crate::brain::Brain;
use crate::idle::Idle;
use crate::mpris::Mpris;
use crate::sound::SoundPlayer;
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Instant;

pub struct Ctx {
    pub app: gtk::Application,
    pub brain: RefCell<Brain>,
    pub art: assets::ArtCache,
    sound: RefCell<SoundPlayer>,
    pub monitor: RefCell<Option<gdk::Monitor>>,
    pub pet: OnceCell<pet::PetView>,
    pub bubble: OnceCell<bubble::BubbleView>,
    settings_win: RefCell<Option<Rc<settings_window::SettingsWindow>>>,
    tasks_win: RefCell<Option<Rc<tasks_window::TasksWindow>>>,
    timer_win: RefCell<Option<Rc<timer_window::TimerWindow>>>,
    fullscreen: RefCell<Option<Rc<timer_window::Fullscreen>>>,
    quick_win: RefCell<Option<Rc<quick_add::QuickAdd>>>,
    reply_win: RefCell<Option<Rc<phone_reply::PhoneReply>>>,
    system_win: RefCell<Option<Rc<system_card::SystemCard>>>,
    alarm_win: RefCell<Option<Rc<alarm_window::AlarmWindow>>>,
    ring_win: RefCell<Option<Rc<alarm_ring::AlarmRing>>>,
    /// The latest PC sample and the disk (used, total), for the health card.
    pub system: RefCell<Option<(crate::sysinfo::Snapshot, Option<(u64, u64)>)>>,
    sampler: RefCell<crate::sysinfo::Sampler>,
    /// The sampling timer and its period in seconds.
    sys_timer: RefCell<Option<(u32, glib::SourceId)>>,
    idle: RefCell<Option<Idle>>,
    battery: RefCell<Option<Battery>>,
    calendar_busy: Cell<bool>,
    link: RefCell<Option<crate::link::Server>>,
    link_error: RefCell<String>,
    link_seen_rev: Cell<u64>,
    link_sent_key: RefCell<String>,
    clip_watch: RefCell<Option<std::process::Child>>,
    probes: RefCell<Vec<gtk::Window>>,
    probe_retire: Cell<Option<glib::SourceId>>,
    area: Cell<(i32, i32)>,
    mpris: RefCell<Option<Mpris>>,
    syncing: Cell<bool>,
    again: Cell<bool>,
    armed: RefCell<Option<(Instant, glib::SourceId)>>,
}

pub fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Prefer an explicitly configured output, then the built-in panel, then the first.
fn pick_monitor(preferred: &str) -> Option<gdk::Monitor> {
    let display = gdk::Display::default()?;
    let monitors: Vec<gdk::Monitor> = display
        .monitors()
        .iter::<gdk::Monitor>()
        .filter_map(Result::ok)
        .collect();
    let connector = |m: &gdk::Monitor| m.connector().map(|c| c.to_string()).unwrap_or_default();
    let preferred = preferred.trim();
    if !preferred.is_empty() {
        if let Some(m) = monitors.iter().find(|m| connector(m) == preferred) {
            return Some(m.clone());
        }
    }
    monitors
        .iter()
        .find(|m| connector(m).starts_with("eDP"))
        .or_else(|| monitors.first())
        .cloned()
}

impl Ctx {
    pub fn new(app: &gtk::Application, brain: Brain) -> Rc<Ctx> {
        let dir = assets::assets_dir();
        let preferred = std::env::var("MOMO_MONITOR")
            .ok()
            .unwrap_or_else(|| brain.settings.str_or("monitor", ""));
        Rc::new(Ctx {
            app: app.clone(),
            brain: RefCell::new(brain),
            art: assets::ArtCache::new(&dir),
            sound: RefCell::new(SoundPlayer::new(&dir)),
            monitor: RefCell::new(pick_monitor(&preferred)),
            pet: OnceCell::new(),
            bubble: OnceCell::new(),
            settings_win: RefCell::new(None),
            tasks_win: RefCell::new(None),
            timer_win: RefCell::new(None),
            fullscreen: RefCell::new(None),
            quick_win: RefCell::new(None),
            reply_win: RefCell::new(None),
            system_win: RefCell::new(None),
            alarm_win: RefCell::new(None),
            ring_win: RefCell::new(None),
            system: RefCell::new(None),
            sampler: RefCell::new(Default::default()),
            sys_timer: RefCell::new(None),
            idle: RefCell::new(None),
            battery: RefCell::new(None),
            calendar_busy: Cell::new(false),
            link: RefCell::new(None),
            link_error: RefCell::new(String::new()),
            link_seen_rev: Cell::new(u64::MAX),
            link_sent_key: RefCell::new(String::new()),
            clip_watch: RefCell::new(None),
            probes: RefCell::new(Vec::new()),
            probe_retire: Cell::new(None),
            area: Cell::new((0, 0)),
            mpris: RefCell::new(None),
            syncing: Cell::new(false),
            again: Cell::new(false),
            armed: RefCell::new(None),
        })
    }

    pub fn start(self: &Rc<Self>) {
        self.create_area_probes();
        let pet = pet::PetView::new(self);
        let _ = self.pet.set(pet);
        let bubble = bubble::BubbleView::new(self);
        let _ = self.bubble.set(bubble);
        {
            let monitor = self.monitor.borrow().clone();
            if let Some(m) = monitor {
                let g = m.geometry();
                // Until the probes report the work area, assume the full output.
                self.brain.borrow_mut().set_area(g.width() as f64, g.height() as f64);
            }
        }
        self.act(|b| b.begin_session());
        if let Some(display) = gdk::Display::default() {
            let ctx = Rc::downgrade(self);
            display.monitors().connect_items_changed(move |_, _, _, _| {
                if let Some(ctx) = ctx.upgrade() {
                    ctx.monitors_changed();
                }
            });
        }
    }

    fn monitors_changed(self: &Rc<Self>) {
        let preferred = self.brain.borrow().settings.str_or("monitor", "");
        let next = pick_monitor(&preferred);
        let current = self.monitor.borrow().clone();
        if next == current {
            return;
        }
        *self.monitor.borrow_mut() = next.clone();
        for probe in self.probes.borrow_mut().drain(..) {
            probe.destroy();
        }
        self.create_area_probes();
        if let Some(pet) = self.pet.get() {
            pet.window.set_monitor(next.as_ref());
        }
        if let Some(bubble) = self.bubble.get() {
            bubble.window.set_monitor(next.as_ref());
        }
    }

    /// Two 1-pixel transparent strips report the compositor's usable work
    /// area (respecting bars), without a full-screen surface.
    fn create_area_probes(self: &Rc<Self>) {
        let monitor = self.monitor.borrow().clone();
        for horizontal in [true, false] {
            let window = gtk::Window::builder().application(&self.app).decorated(false).build();
            window.add_css_class("momo-transparent");
            window.init_layer_shell();
            window.set_namespace(Some("momo-probe"));
            window.set_layer(Layer::Background);
            window.set_keyboard_mode(KeyboardMode::None);
            window.set_anchor(Edge::Top, true);
            window.set_anchor(Edge::Left, true);
            if horizontal {
                window.set_anchor(Edge::Right, true);
            } else {
                window.set_anchor(Edge::Bottom, true);
            }
            window.set_monitor(monitor.as_ref());
            window.set_default_size(1, 1);
            let area = gtk::DrawingArea::new();
            area.set_size_request(1, 1);
            let ctx = Rc::downgrade(self);
            area.connect_resize(move |_, w, h| {
                let Some(ctx) = ctx.upgrade() else { return };
                let (mut aw, mut ah) = ctx.area.get();
                if horizontal {
                    aw = w;
                } else {
                    ah = h;
                }
                ctx.area.set((aw, ah));
                if aw > 1 && ah > 1 {
                    ctx.act(move |b| b.set_area(aw as f64, ah as f64));
                }
                ctx.retire_probes_soon();
            });
            window.set_child(Some(&area));
            window.connect_realize(|w| {
                if let Some(surface) = w.surface() {
                    surface.set_input_region(Some(&cairo::Region::create()));
                }
            });
            window.present();
            self.probes.borrow_mut().push(window);
        }
    }

    /// Probe surfaces keep the compositor and GTK exchanging frames, so they
    /// only live long enough to report the work area (recreated on monitor
    /// changes).
    fn retire_probes_soon(self: &Rc<Self>) {
        if let Some(id) = self.probe_retire.take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            if let Some(ctx) = weak.upgrade() {
                ctx.probe_retire.set(None);
                for probe in ctx.probes.borrow_mut().drain(..) {
                    probe.destroy();
                }
            }
        });
        self.probe_retire.set(Some(id));
    }

    /// Mutate the brain and refresh the UI. Re-entrant calls are deferred.
    pub fn act(self: &Rc<Self>, f: impl FnOnce(&mut Brain) + 'static) {
        match self.brain.try_borrow_mut() {
            Ok(mut brain) => {
                f(&mut brain);
                brain.reconcile();
                drop(brain);
                self.sync();
            }
            Err(_) => {
                let ctx = self.clone();
                glib::idle_add_local_once(move || ctx.act(f));
            }
        }
    }

    /// Like `act`, but runs now and returns the result; `None` if the brain
    /// is busy (only possible from inside another brain call).
    pub fn act_now<R>(self: &Rc<Self>, f: impl FnOnce(&mut Brain) -> R) -> Option<R> {
        let result = {
            let mut brain = self.brain.try_borrow_mut().ok()?;
            let result = f(&mut brain);
            brain.reconcile();
            result
        };
        self.sync();
        Some(result)
    }

    pub fn sync(self: &Rc<Self>) {
        if self.syncing.get() {
            self.again.set(true);
            return;
        }
        self.syncing.set(true);
        loop {
            self.again.set(false);
            self.sync_once();
            if !self.again.get() {
                break;
            }
        }
        self.syncing.set(false);
    }

    /// Reads the calendars the brain asked for on a worker thread (files or
    /// `curl`), then hands the text back. One read at a time; a request made
    /// meanwhile is picked up when it finishes.
    fn sync_calendars(self: &Rc<Self>) {
        if self.calendar_busy.get() {
            return;
        }
        let Some(sources) = self.brain.borrow_mut().calendar_fetch.take() else { return };
        self.calendar_busy.set(true);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let results = gio::spawn_blocking(move || {
                sources
                    .into_iter()
                    .map(|s| {
                        let r = crate::calendar::fetch(&s);
                        (s, r)
                    })
                    .collect::<Vec<_>>()
            })
            .await;
            let Some(ctx) = weak.upgrade() else { return };
            ctx.calendar_busy.set(false);
            match results {
                Ok(results) => ctx.act(move |b| {
                    b.apply_calendar(results);
                }),
                Err(_) => ctx.act(|_| {}),
            }
        });
    }

    /// Starts or stops the Momo Link server, keeps its device list and
    /// pairing code current, and sends whatever the brain queued.
    fn sync_link(self: &Rc<Self>) {
        let enabled = {
            let b = self.brain.borrow();
            b.link_enabled() && !b.shutting_down
        };
        let want_clip = enabled && self.brain.borrow().flag("linkClipboard", true);
        if want_clip != self.clip_watch.borrow().is_some() {
            if want_clip {
                match self.start_clip_watch() {
                    Ok(child) => *self.clip_watch.borrow_mut() = Some(child),
                    Err(e) => eprintln!("momo: link: clipboard: {e}"),
                }
            } else if let Some(mut child) = self.clip_watch.borrow_mut().take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if !enabled {
            if self.link.borrow_mut().take().is_some() {
                self.link_sent_key.borrow_mut().clear();
                self.link_seen_rev.set(u64::MAX);
            }
            return;
        }
        if self.link.borrow().is_none() {
            if let Err(e) = self.start_link() {
                let msg = format!("Couldn't start: {e}");
                if *self.link_error.borrow() != msg {
                    eprintln!("momo: link: {msg}");
                    *self.link_error.borrow_mut() = msg;
                }
                return;
            }
            self.link_error.borrow_mut().clear();
        }
        let link = self.link.borrow();
        let Some(server) = link.as_ref() else { return };
        let mut b = self.brain.borrow_mut();
        if b.link_rev != self.link_seen_rev.get() {
            self.link_seen_rev.set(b.link_rev);
            server.set_devices(b.link_auth());
            let left = b.link_pairing.as_ref().map(|(code, until)| {
                (code.clone(), std::time::Duration::from_millis((until - crate::clock::now_ms()).max(0) as u64))
            });
            server.set_pairing(left);
        }
        for (id, text) in b.link_outbox.drain(..) {
            server.send(&id, text);
        }
        if !b.link_online.is_empty() {
            let (key, state) = b.link_state();
            let resend = std::mem::take(&mut b.link_resend);
            if resend || *self.link_sent_key.borrow() != key {
                *self.link_sent_key.borrow_mut() = key;
                for id in b.link_online.iter() {
                    server.send(id, state.clone());
                }
            }
        }
    }

    fn start_link(self: &Rc<Self>) -> std::io::Result<()> {
        let dir = crate::link::identity_dir(&crate::settings::default_path());
        let identity = crate::link::load_or_create_identity(&dir)?;
        let (tx, rx) = async_channel::unbounded();
        let server = crate::link::Server::start(crate::link::PORT, &identity, tx)?;
        *self.link.borrow_mut() = Some(server);
        self.link_seen_rev.set(u64::MAX);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            while let Ok(event) = rx.recv().await {
                let Some(ctx) = weak.upgrade() else { break };
                ctx.act(move |b| match event {
                    crate::link::Event::Paired { id, name, kind, token_hash } => b.link_paired(&id, &name, &kind, &token_hash),
                    crate::link::Event::Connected(id) => b.link_connection(&id, true),
                    crate::link::Event::Disconnected(id) => b.link_connection(&id, false),
                    crate::link::Event::Message(id, msg) => b.link_message(&id, &msg),
                });
            }
        });
        Ok(())
    }

    /// Watches the Wayland clipboard (wl-paste, which needs no focus) and
    /// hands each new text to the brain, which shares it with devices.
    fn start_clip_watch(self: &Rc<Self>) -> std::io::Result<std::process::Child> {
        use std::io::BufRead;
        // Each change: skip what password managers mark as secret, else the
        // text followed by a NUL as separator.
        let script = "if wl-paste --list-types 2>/dev/null | grep -q -e passwordManagerHint -e x-kde-passwordManager; \
                      then cat >/dev/null; else cat; printf '\\0'; fi";
        let mut child = std::process::Command::new("wl-paste")
            .args(["--type", "text", "--watch", "sh", "-c", script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        let stdout = child.stdout.take().expect("piped");
        let (tx, rx) = async_channel::unbounded::<String>();
        std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(0, &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if buf.last() == Some(&0) {
                            buf.pop();
                        }
                        if let Ok(text) = String::from_utf8(buf.clone()) {
                            if tx.send_blocking(text).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });
        let weak = Rc::downgrade(self);
        let started = std::time::Instant::now();
        glib::spawn_future_local(async move {
            while let Ok(text) = rx.recv().await {
                let Some(ctx) = weak.upgrade() else { break };
                // wl-paste reports the current clipboard right away: remember
                // it, but don't push old copies to the devices.
                let announce = started.elapsed() > std::time::Duration::from_millis(1500);
                ctx.act(move |b| b.link_pc_clipboard(&text, announce));
            }
        });
        Ok(child)
    }

    /// The pairing link for the QR code, while a pairing window is open.
    pub fn link_pairing_uri(&self) -> Option<String> {
        let code = self.brain.borrow().link_pairing.as_ref().map(|(c, _)| c.clone())?;
        let link = self.link.borrow();
        let server = link.as_ref()?;
        Some(crate::link::pairing_uri(
            &crate::link::local_addresses(),
            server.port,
            &server.fingerprint,
            &code,
            &crate::link::hostname(),
        ))
    }

    pub fn link_error(&self) -> String {
        self.link_error.borrow().clone()
    }

    fn sync_once(self: &Rc<Self>) {
        let (sounds, quit, volume, panels, music_on, notes, idle_ms, battery_on) = {
            let mut b = self.brain.borrow_mut();
            let sounds: Vec<_> = b.sounds.drain(..).collect();
            let notes: Vec<_> = b.notifications.drain(..).collect();
            let phone_notes = std::mem::take(&mut b.phone_notes);
            if let Some(text) = b.clip_out.take() {
                set_clipboard(text);
            }
            for note in phone_notes {
                match note {
                    crate::brain::link::PhoneNote::Show { id, title, body, reply } => {
                        let n = gio::Notification::new(&title);
                        n.set_body(Some(&body));
                        if reply {
                            n.add_button_with_target_value("Reply", "app.phone-reply", Some(&id.to_variant()));
                            n.set_default_action_and_target_value("app.phone-reply", Some(&id.to_variant()));
                        }
                        self.app.send_notification(Some(&id), &n);
                    }
                    crate::brain::link::PhoneNote::Withdraw { id } => self.app.withdraw_notification(&id),
                }
            }
            let idle_ms = (b.flag("awayDetectionEnabled", true) && !b.shutting_down)
                .then(|| (b.away_minutes() * 60_000) as u32);
            let battery_on = b.flag("batteryWarningsEnabled", true) && !b.shutting_down;
            (sounds, b.quit, b.sound_volume(), b.panels, b.music_awareness() && !b.shutting_down, notes, idle_ms, battery_on)
        };
        for (title, body) in notes {
            let n = gio::Notification::new(&title);
            n.set_body(Some(&body));
            n.set_priority(gio::NotificationPriority::High);
            self.app.send_notification(None, &n);
        }
        {
            let mut player = self.sound.borrow_mut();
            player.reap();
            for s in sounds {
                player.play(s, volume);
            }
        }
        if quit {
            self.app.quit();
            return;
        }
        if let Some(pet) = self.pet.get() {
            pet.sync(self);
        }
        if let Some(bubble) = self.bubble.get() {
            bubble.sync(self);
        }

        self.sync_window(&self.settings_win, panels.settings, settings_window::SettingsWindow::new);
        self.sync_window(&self.tasks_win, panels.tasks, tasks_window::TasksWindow::new);
        self.sync_window(&self.timer_win, panels.timer && !panels.fullscreen, timer_window::TimerWindow::new);
        self.sync_window(&self.fullscreen, panels.fullscreen, timer_window::Fullscreen::new);
        self.sync_window(&self.quick_win, panels.quick_add, quick_add::QuickAdd::new);
        self.sync_window(&self.reply_win, panels.phone_reply, phone_reply::PhoneReply::new);
        self.sync_window(&self.system_win, panels.system, system_card::SystemCard::new);
        self.sync_window(&self.alarm_win, panels.alarms, alarm_window::AlarmWindow::new);
        self.sync_window(&self.ring_win, panels.alarm_ring, alarm_ring::AlarmRing::new);
        self.sync_system(panels.system);
        self.sync_watchers(idle_ms, battery_on);
        self.sync_calendars();
        self.sync_link();

        let music_running = self.mpris.borrow().is_some();
        if music_on && !music_running {
            let ctx = Rc::downgrade(self);
            *self.mpris.borrow_mut() = Mpris::start(move |playing, title, artist| {
                if let Some(ctx) = ctx.upgrade() {
                    ctx.act(move |b| b.set_music(playing, title, artist));
                }
            });
        } else if !music_on && music_running {
            self.mpris.borrow_mut().take();
            self.act(|b| b.set_music(false, String::new(), String::new()));
        }

        self.arm_scheduler();
    }

    /// PC health sampling: every 2 s while the card is open, every 30 s in
    /// the background for Momo's warnings, and not at all when both are off.
    fn sync_system(self: &Rc<Self>, card_open: bool) {
        let care = {
            let b = self.brain.borrow();
            b.flag("systemCareEnabled", true) && !b.shutting_down
        };
        let want = if card_open { Some(2) } else if care { Some(30) } else { None };
        let current = self.sys_timer.borrow().as_ref().map(|(s, _)| *s);
        if want == current {
            return;
        }
        if let Some((_, id)) = self.sys_timer.borrow_mut().take() {
            id.remove();
        }
        let Some(secs) = want else { return };
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_seconds_local(secs, move || match weak.upgrade() {
            Some(ctx) => {
                ctx.sample_system();
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        *self.sys_timer.borrow_mut() = Some((secs, id));
        // A first look right away (the CPU figure needs two samples).
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(ctx) = weak.upgrade() {
                ctx.sample_system();
            }
        });
    }

    fn sample_system(self: &Rc<Self>) {
        let snap = self.sampler.borrow_mut().sample();
        let disk = gio::File::for_path("/")
            .query_filesystem_info("filesystem::size,filesystem::free", gio::Cancellable::NONE)
            .ok()
            .map(|info| {
                let size = info.attribute_uint64("filesystem::size");
                let free = info.attribute_uint64("filesystem::free");
                (size.saturating_sub(free), size)
            })
            .filter(|(_, size)| *size > 0);
        let reading = crate::brain::system::SysReading {
            cpu: snap.cpu,
            mem_pct: snap.mem_pct(),
            temp: snap.temp,
            disk_pct: disk.map(|(u, t)| u as f64 * 100.0 / t as f64),
        };
        *self.system.borrow_mut() = Some((snap, disk));
        self.act(move |b| b.system_sample(reading, crate::clock::now_ms()));
    }

    /// Away detection and battery watchers live only while enabled.
    fn sync_watchers(self: &Rc<Self>, idle_ms: Option<u32>, battery_on: bool) {
        let current = self.idle.borrow().as_ref().map(|i| i.timeout_ms);
        if current != idle_ms {
            let was_running = current.is_some();
            self.idle.borrow_mut().take();
            if let Some(ms) = idle_ms {
                let ctx = Rc::downgrade(self);
                *self.idle.borrow_mut() = Idle::start(ms, move |idle| {
                    if let Some(ctx) = ctx.upgrade() {
                        ctx.act(move |b| b.set_away(idle));
                    }
                });
            }
            if was_running {
                // A new watcher starts from "active"; never leave Momo stuck away.
                let ctx = self.clone();
                glib::idle_add_local_once(move || ctx.act(|b| b.set_away(false)));
            }
        }
        let battery_running = self.battery.borrow().is_some();
        if battery_on && !battery_running {
            let ctx = Rc::downgrade(self);
            *self.battery.borrow_mut() = Battery::start(move |percent, discharging| {
                if let Some(ctx) = ctx.upgrade() {
                    ctx.act(move |b| b.set_battery(percent, discharging));
                }
            });
        } else if !battery_on && battery_running {
            self.battery.borrow_mut().take();
        }
    }

    fn sync_window<W: Window>(
        self: &Rc<Self>,
        slot: &RefCell<Option<Rc<W>>>,
        open: bool,
        create: fn(&Rc<Ctx>) -> Rc<W>,
    ) {
        let existing = slot.borrow().clone();
        match (open, existing) {
            (true, Some(w)) => w.refresh(self),
            (true, None) => {
                let w = create(self);
                *slot.borrow_mut() = Some(w.clone());
                w.refresh(self);
            }
            (false, Some(w)) => {
                slot.borrow_mut().take();
                w.close();
            }
            (false, None) => {}
        }
    }

    fn arm_scheduler(self: &Rc<Self>) {
        let next = self.brain.borrow().timers.next_deadline();
        let mut armed = self.armed.borrow_mut();
        if armed.as_ref().map(|(t, _)| Some(*t)) == Some(next) {
            return;
        }
        if let Some((_, id)) = armed.take() {
            id.remove();
        }
        let Some(deadline) = next else { return };
        let wait = deadline.saturating_duration_since(Instant::now());
        let ctx = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(wait, move || {
            let Some(ctx) = ctx.upgrade() else { return };
            ctx.armed.borrow_mut().take();
            ctx.act(|b| b.tick());
        });
        *armed = Some((deadline, id));
    }

    /// Work area in logical pixels (falls back to the monitor size).
    pub fn work_area(&self) -> (i32, i32) {
        let b = self.brain.borrow();
        (b.area_w as i32, b.area_h as i32)
    }

    pub fn shutdown(&self) {
        self.mpris.borrow_mut().take();
        self.idle.borrow_mut().take();
        self.battery.borrow_mut().take();
        self.link.borrow_mut().take();
        if let Some(mut child) = self.clip_watch.borrow_mut().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Ok(mut b) = self.brain.try_borrow_mut() {
            b.save_position();
            b.settings.set("lastSessionTimestampMs", crate::clock::now_ms().to_string());
            b.flush_settings();
        }
    }
}

/// Common interface of the lazily created panel windows. They are destroyed
/// when closed so an idle Momo holds no hidden widget trees.
pub trait Window {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>);
    fn close(&self);
}

/// Place a panel beside Momo (or at its saved spot) inside the work area.
pub fn initial_panel_position(ctx: &Ctx, saved: (i64, i64), size: (i32, i32), dx: f64) -> (i32, i32) {
    let (aw, ah) = ctx.work_area();
    if saved.0 >= 0 && saved.1 >= 0 {
        return (
            (saved.0 as i32).clamp(0, (aw - size.0).max(0)),
            (saved.1 as i32).clamp(0, (ah - size.1).max(0)),
        );
    }
    let b = ctx.brain.borrow();
    let mut x = b.pet_x + dx * b.scale;
    if x + size.0 as f64 > aw as f64 {
        x = b.pet_x - size.0 as f64 - 12.0;
    }
    let y = b.pet_y + 20.0;
    (
        (x.round() as i32).clamp(0, (aw - size.0).max(0)),
        (y.round() as i32).clamp(0, (ah - size.1).max(0)),
    )
}

/// Puts text on the Wayland clipboard with wl-copy (which keeps serving it).
fn set_clipboard(text: String) {
    std::thread::spawn(move || {
        use std::io::Write;
        let child = std::process::Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        match child {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
            }
            Err(e) => eprintln!("momo: link: wl-copy: {e}"),
        }
    });
}

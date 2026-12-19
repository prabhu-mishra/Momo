//! Settings Center: General, Appearance, Behaviour and Personality.

use super::calendar_section::CalendarSection;
use super::devices_page::DevicesPage;
use super::panel::{button, label, tab_row, wrap_label, Panel, PanelOptions};
use super::moments_page::MomentsPage;
use super::{initial_panel_position, Ctx, Window};
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

const PERSONALITY: [(&str, &str, &str, bool); 9] = [
    ("livingPersonalityEnabled", "Living Personality", "Occasional idle reactions", true),
    ("pointerAwarenessEnabled", "Pointer Awareness", "Curious reaction on entry", true),
    ("welcomeBackGreetingsEnabled", "Welcome-back Greetings", "Greeting on the next launch", true),
    ("personalityDialogueEnabled", "Personality Dialogue", "Ordinary reaction and pat lines", true),
    ("musicAwarenessEnabled", "Music Awareness", "Notes and now-playing bubble", true),
    ("dailyGreetingsEnabled", "Daily Greeting", "A warm hello after time away", true),
    ("focusNudgesEnabled", "Focus Nudges", "One gentle task reminder each day", false),
    ("dailySummaryEnabled", "Daily Summary", "Show a recap from Momo's menu", false),
    ("memoryCallbacksEnabled", "Memory Callbacks", "Occasional callbacks to saved moments", false),
];

const PAGES: [&str; 7] = ["General", "Appearance", "Behaviour", "Personality", "Care", "Devices", "Our Moments"];

/// Care switches: (key, title, detail, default, optional minutes spinner (key, default, min, max)).
type Spin = Option<(&'static str, f64, f64, f64)>;
const CARE: [(&str, &str, &str, bool, Spin); 10] = [
    ("taskRemindersEnabled", "Task reminders", "15 min before and when a timed task is due", true, None),
    ("desktopNotificationsEnabled", "Desktop notifications", "Also send reminders and low battery as notifications", true, None),
    ("waterReminderEnabled", "Water", "A gentle paani reminder", true, Some(("waterReminderMinutes", 60.0, 15.0, 240.0))),
    ("stretchReminderEnabled", "Stretch", "Stand up, roll your shoulders", true, Some(("stretchReminderMinutes", 50.0, 15.0, 240.0))),
    ("eyeReminderEnabled", "Eye break (20-20-20)", "Every 20 min, look 20 feet away for 20 seconds", false, None),
    ("bedtimeReminderEnabled", "Bedtime", "Momo gets sleepy and nudges you to rest", true, None),
    ("awayDetectionEnabled", "Away detection", "Momo naps when you step away; breaks restart", true, Some(("awayMinutes", 5.0, 1.0, 60.0))),
    ("pauseFocusWhenAway", "Pause focus when away", "Brake Time focus pauses until you're back", true, None),
    ("batteryWarningsEnabled", "Battery warnings", "At 20%, 10% and 5% while unplugged", true, None),
    ("systemCareEnabled", "PC health", "Momo speaks up when the PC runs hot or memory or the disk is nearly full", true, None),
];
const BEDTIME_HOURS: [i64; 7] = [21, 22, 23, 0, 1, 2, 3];

pub struct SettingsWindow {
    panel: Panel,
    updating: Rc<Cell<bool>>,
    sound_switch: gtk::Switch,
    volume: gtk::Scale,
    volume_label: gtk::Label,
    scale: gtk::Scale,
    scale_label: gtk::Label,
    roaming: gtk::Switch,
    speed: gtk::Scale,
    speed_label: gtk::Label,
    reduced: gtk::Switch,
    flags: Vec<(&'static str, gtk::Switch)>,
    care: Vec<(&'static str, gtk::Switch)>,
    care_spins: Vec<(&'static str, gtk::SpinButton)>,
    bedtime: gtk::DropDown,
    seen_rev: Cell<u64>,
    tabs: Vec<gtk::ToggleButton>,
    moments: Rc<MomentsPage>,
    calendar: Rc<CalendarSection>,
    devices: Rc<DevicesPage>,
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

fn section(title: &str, detail: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 10);
    b.add_css_class("momo-section");
    b.append(&label(title, "momo-heading"));
    if !detail.is_empty() {
        b.append(&wrap_label(detail, "momo-muted"));
    }
    b
}

fn slider(min: f64, max: f64, step: f64) -> gtk::Scale {
    let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, step);
    s.set_draw_value(false);
    s.set_hexpand(true);
    s
}

impl SettingsWindow {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<SettingsWindow> {
        let weak = Rc::downgrade(ctx);
        let weak2 = Rc::downgrade(ctx);
        let panel = Panel::new(
            &ctx.app,
            ctx.monitor.borrow().as_ref(),
            PanelOptions {
                namespace: "momo-settings",
                title: "Momo Settings",
                subtitle: "A few little comforts",
                width: 590,
                icon: None,
            },
            move || {
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(|b| b.set_panel(|p| {
                        p.settings = false;
                        p.personality_page = false;
                        p.memories = false;
                    }));
                }
            },
            move |x, y| {
                if let Some(ctx) = weak2.upgrade() {
                    ctx.act(move |b| {
                        b.settings.set("settingsWindowX", x.to_string());
                        b.settings.set("settingsWindowY", y.to_string());
                    });
                }
            },
        );

        let (tabs, buttons) = tab_row(&PAGES);
        panel.body.append(&tabs);

        let stack = gtk::Stack::new();
        stack.set_vhomogeneous(false);
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(120);

        // General
        let general = section(
            "Window behaviour",
            "Momo stays above regular windows. Settings open as a small floating panel and do not pause her.",
        );
        let sound_switch = gtk::Switch::new();
        general.append(&row("Sound effects", "Tiny offline cues for pats, reactions, tasks, and timers.", &sound_switch));
        let volume = slider(0.0, 1.0, 0.01);
        let volume_label = label("45%", "momo-accent");
        let vrow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        vrow.append(&label("Volume", "momo-heading"));
        vrow.append(&volume);
        vrow.append(&volume_label);
        general.append(&vrow);
        stack.add_named(&general, Some("General"));

        // Appearance
        let appearance = section("Momo's size", "Artwork and interaction area scale together.");
        let scale = slider(0.6, 1.25, 0.01);
        let scale_label = label("100%", "momo-accent");
        let reset = button("Reset", false);
        let srow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        srow.append(&label("60%", "momo-tiny"));
        srow.append(&scale);
        srow.append(&label("125%", "momo-tiny"));
        srow.append(&scale_label);
        srow.append(&reset);
        appearance.append(&srow);
        stack.add_named(&appearance, Some("Appearance"));

        // Behaviour
        let behaviour = section("Movement", "Momo wanders in short sessions and pauses whenever you interact.");
        let roaming = gtk::Switch::new();
        behaviour.append(&row("Autonomous roaming", "Short strolls around your desktop.", &roaming));
        let speed = slider(30.0, 140.0, 1.0);
        let speed_label = label("80 px/s", "momo-accent");
        let sprow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        sprow.append(&label("Walking speed", "momo-heading"));
        sprow.append(&speed);
        sprow.append(&speed_label);
        behaviour.append(&sprow);
        let reduced = gtk::Switch::new();
        behaviour.append(&row("Reduced Motion", "Stops bobbing, bouncing, walking, and floating glyphs.", &reduced));
        stack.add_named(&behaviour, Some("Behaviour"));

        // Personality
        let personality = section("Personality", "Choose how Momo responds and spends quiet moments.");
        let mut flags = Vec::new();
        for (key, title, detail, _) in PERSONALITY {
            let sw = gtk::Switch::new();
            personality.append(&row(title, detail, &sw));
            flags.push((key, sw));
        }
        personality.append(&label("Changes save automatically", "momo-tiny"));
        stack.add_named(&personality, Some("Personality"));

        // Care
        let care_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
        care_page.set_valign(gtk::Align::Start);
        let calendar = CalendarSection::new(ctx);
        let mut care = Vec::new();
        let mut care_spins = Vec::new();
        let bedtime = gtk::DropDown::from_strings(&["9 PM", "10 PM", "11 PM", "12 AM", "1 AM", "2 AM", "3 AM"]);
        bedtime.add_css_class("momo-dropdown");
        let groups: [(&str, &str, std::ops::Range<usize>); 4] = [
            ("Reminders", "Momo keeps an eye on the clock so you don't have to.", 0..2),
            ("Breaks", "Counted only while you're at the computer.", 2..5),
            ("Night & away", "", 5..8),
            ("Battery", "", 8..9),
        ];
        for (title, detail, range) in groups {
            let sec = section(title, detail);
            for (key, name, info, _, spin) in &CARE[range] {
                let sw = gtk::Switch::new();
                let control = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                if let Some((skey, _, min, max)) = spin {
                    let sp = gtk::SpinButton::with_range(*min, *max, 5.0);
                    sp.add_css_class("momo-hms");
                    sp.set_width_chars(3);
                    sp.set_valign(gtk::Align::Center);
                    control.append(&label(if *skey == "awayMinutes" { "after" } else { "every" }, "momo-tiny"));
                    control.append(&sp);
                    control.append(&label("min", "momo-tiny"));
                    care_spins.push((*skey, sp));
                }
                if *key == "bedtimeReminderEnabled" {
                    bedtime.set_valign(gtk::Align::Center);
                    control.append(&label("from", "momo-tiny"));
                    control.append(&bedtime);
                }
                sw.set_valign(gtk::Align::Center);
                control.append(&sw);
                sec.append(&row(name, info, &control));
                care.push((*key, sw));
            }
            care_page.append(&sec);
            if title == "Reminders" {
                care_page.append(&calendar.root);
            }
        }
        stack.add_named(&care_page, Some("Care"));

        // Devices
        let devices = DevicesPage::new(ctx);
        stack.add_named(&devices.root, Some("Devices"));

        // Our Moments
        let moments = MomentsPage::new(ctx);
        stack.add_named(&moments.root, Some("Our Moments"));

        // Fixed-height page area like the original: the window keeps its size
        // when switching tabs and long pages scroll.
        for page in [&general, &appearance, &behaviour] {
            page.set_valign(gtk::Align::Start);
        }
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_min_content_height(360);
        scroller.set_max_content_height(360);
        scroller.set_child(Some(&stack));
        panel.body.append(&scroller);

        let win = Rc::new(SettingsWindow {
            panel,
            updating: Rc::new(Cell::new(false)),
            sound_switch,
            volume,
            volume_label,
            scale,
            scale_label,
            roaming,
            speed,
            speed_label,
            reduced,
            flags,
            care,
            care_spins,
            bedtime,
            seen_rev: Cell::new(0),
            tabs: buttons.clone(),
            moments,
            calendar,
            devices,
        });
        win.load(ctx);

        // Navigation.
        buttons[0].set_active(true);
        for (i, b) in buttons.iter().enumerate() {
            let stack = stack.clone();
            let weak = Rc::downgrade(ctx);
            let name = PAGES[i];
            b.connect_toggled(move |b| {
                if !b.is_active() {
                    return;
                }
                stack.set_visible_child_name(name);
                let personality = name == "Personality";
                let moments = name == "Our Moments";
                if let Some(ctx) = weak.upgrade() {
                    ctx.act(move |br| {
                        br.panels.personality_page = personality;
                        br.panels.memories = moments;
                    });
                }
            });
        }

        // Controls.
        let guard = win.updating.clone();
        let w = Rc::downgrade(ctx);
        let (sw, vol) = (win.sound_switch.clone(), win.volume.clone());
        let on_sound = move || {
            if guard.get() {
                return;
            }
            let (enabled, v) = (sw.is_active(), vol.value());
            if let Some(ctx) = w.upgrade() {
                ctx.act(move |b| b.set_sound(enabled, v));
            }
        };
        let on_sound = Rc::new(on_sound);
        {
            let f = on_sound.clone();
            win.sound_switch.connect_active_notify(move |_| f());
        }
        {
            let f = on_sound.clone();
            let l = win.volume_label.clone();
            win.volume.connect_value_changed(move |s| {
                l.set_text(&format!("{}%", (s.value() * 100.0).round()));
                f();
            });
        }
        {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            let l = win.scale_label.clone();
            win.scale.connect_value_changed(move |s| {
                l.set_text(&format!("{}%", (s.value() * 100.0).round()));
                if guard.get() {
                    return;
                }
                let v = s.value();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_scale(v));
                }
            });
        }
        {
            let s = win.scale.clone();
            reset.connect_clicked(move |_| s.set_value(1.0));
        }
        {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            win.roaming.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let v = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_roaming(v));
                }
            });
        }
        {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            let l = win.speed_label.clone();
            win.speed.connect_value_changed(move |s| {
                l.set_text(&format!("{} px/s", s.value().round()));
                if guard.get() {
                    return;
                }
                let v = s.value();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_walking_speed(v));
                }
            });
        }
        {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            win.reduced.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let v = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| {
                        if b.reduced_motion() != v {
                            b.toggle_reduced_motion();
                        }
                    });
                }
            });
        }
        for (key, sw) in &win.flags {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            let key = *key;
            sw.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let v = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_personality_flag(key, v));
                }
            });
        }

        for (key, sw) in &win.care {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            let key = *key;
            sw.connect_active_notify(move |s| {
                if guard.get() {
                    return;
                }
                let v = s.is_active();
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_care_flag(key, v));
                }
            });
        }
        for (key, sp) in &win.care_spins {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            let key = *key;
            sp.connect_value_changed(move |s| {
                if guard.get() {
                    return;
                }
                let v = s.value() as i64;
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_care_number(key, v));
                }
            });
        }
        {
            let guard = win.updating.clone();
            let w = Rc::downgrade(ctx);
            win.bedtime.connect_selected_notify(move |d| {
                if guard.get() {
                    return;
                }
                let hour = BEDTIME_HOURS[(d.selected() as usize).min(BEDTIME_HOURS.len() - 1)];
                if let Some(ctx) = w.upgrade() {
                    ctx.act(move |b| b.set_care_number("bedtimeHour", hour));
                }
            });
        }

        // Position: saved spot or beside Momo.
        let size = win.panel.natural_size();
        let saved = {
            let b = ctx.brain.borrow();
            (b.settings.int_or("settingsWindowX", -1), b.settings.int_or("settingsWindowY", -1))
        };
        let (x, y) = initial_panel_position(ctx, saved, size, 230.0);
        win.panel.place(x, y);
        win.panel.window.present();
        win
    }

    fn load(&self, ctx: &Ctx) {
        let b = ctx.brain.borrow();
        self.updating.set(true);
        self.sound_switch.set_active(b.sound_enabled());
        self.volume.set_value(b.sound_volume());
        self.volume_label.set_text(&format!("{}%", (b.sound_volume() * 100.0).round()));
        self.scale.set_value(b.scale);
        self.scale_label.set_text(&format!("{}%", (b.scale * 100.0).round()));
        self.roaming.set_active(b.roaming_enabled());
        self.speed.set_value(b.walking_speed());
        self.speed_label.set_text(&format!("{} px/s", b.walking_speed()));
        self.reduced.set_active(b.reduced_motion());
        for (key, sw) in &self.flags {
            let fallback = PERSONALITY.iter().find(|p| p.0 == *key).map(|p| p.3).unwrap_or(false);
            sw.set_active(b.flag(key, fallback));
        }
        for (key, sw) in &self.care {
            let fallback = CARE.iter().find(|c| c.0 == *key).map(|c| c.3).unwrap_or(false);
            sw.set_active(b.flag(key, fallback));
        }
        for (key, sp) in &self.care_spins {
            let (fallback, min, max) = CARE
                .iter()
                .filter_map(|c| c.4)
                .find(|s| s.0 == *key)
                .map(|s| (s.1, s.2, s.3))
                .unwrap_or((60.0, 1.0, 240.0));
            sp.set_value(b.care_minutes(key, fallback as u64, min as u64, max as u64) as f64);
        }
        let hour = b.bedtime_hour() as i64;
        self.bedtime.set_selected(BEDTIME_HOURS.iter().position(|h| *h == hour).unwrap_or(4) as u32);
        self.updating.set(false);
        self.seen_rev.set(b.settings_rev);
    }
}

impl Window for SettingsWindow {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let rev = ctx.brain.borrow().settings_rev;
        if rev != self.seen_rev.get() {
            self.load(ctx);
        }
        self.moments.refresh(ctx);
        self.calendar.refresh(ctx);
        self.devices.refresh(ctx);
        // `momo --open memories` asks for the journal page.
        let wants_moments = ctx.brain.borrow().panels.memories;
        let moments_tab = &self.tabs[PAGES.len() - 1];
        if wants_moments && !moments_tab.is_active() {
            moments_tab.set_active(true);
        }
    }

    fn close(&self) {
        self.panel.window.destroy();
    }
}

//! A ringing alarm: a card at the top of the screen with the time, the
//! label, and Snooze / Stop. It doesn't grab the keyboard.

use super::panel::{button, label};
use super::{Ctx, Window};
use crate::brain::alarm::SNOOZE_MIN;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;

pub struct AlarmRing {
    window: gtk::Window,
    title: gtk::Label,
    name: gtk::Label,
}

impl AlarmRing {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<AlarmRing> {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).resizable(false).build();
        window.add_css_class("momo-panel");
        window.init_layer_shell();
        window.set_namespace(Some("momo-alarm-ring"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        window.set_anchor(Edge::Top, true);
        window.set_margin(Edge::Top, 90);
        window.set_monitor(ctx.monitor.borrow().as_ref());

        let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card.add_css_class("momo-card");
        card.add_css_class("momo-ring");
        card.set_size_request(360, -1);
        card.set_margin_start(8);
        card.set_margin_end(8);
        card.set_margin_top(8);
        card.set_margin_bottom(8);
        let bell = label("⏰", "momo-ring-bell");
        bell.set_xalign(0.5);
        card.append(&bell);
        let title = label("", "momo-big-time");
        title.set_xalign(0.5);
        title.set_wrap(true);
        title.set_justify(gtk::Justification::Center);
        card.append(&title);
        let name = label("", "momo-heading");
        name.set_xalign(0.5);
        name.set_wrap(true);
        name.set_justify(gtk::Justification::Center);
        card.append(&name);
        let line = label("Utho utho! Momo bula rahi hai ♡", "momo-accent");
        line.set_xalign(0.5);
        card.append(&line);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_homogeneous(true);
        let snooze = button(&format!("Snooze {SNOOZE_MIN} min"), false);
        let stop = button("Stop", true);
        row.append(&snooze);
        row.append(&stop);
        card.append(&row);
        window.set_child(Some(&card));

        let weak = Rc::downgrade(ctx);
        snooze.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                ctx.act(|b| b.snooze_alarm(SNOOZE_MIN));
            }
        });
        let weak = Rc::downgrade(ctx);
        stop.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                ctx.act(|b| b.stop_alarm());
            }
        });
        window.present();
        Rc::new(AlarmRing { window, title, name })
    }
}

impl Window for AlarmRing {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let text = ctx.brain.borrow().alarm_ring_label.clone();
        let (time, name) = text.split_once(" · ").unwrap_or((&text, ""));
        self.title.set_text(time);
        self.name.set_text(name);
        self.name.set_visible(!name.is_empty());
    }

    fn close(&self) {
        self.window.destroy();
    }
}

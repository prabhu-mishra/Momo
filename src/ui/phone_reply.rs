//! The reply box for a phone notification: opened by "Reply" on the desktop
//! notification, sends the text to the phone, which answers the chat.

use super::panel::{label, wrap_label};
use super::{Ctx, Window};
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;

pub struct PhoneReply {
    window: gtk::Window,
    title: gtk::Label,
    message: gtk::Label,
    entry: gtk::Entry,
    error: gtk::Label,
    seen: std::cell::RefCell<Option<String>>,
}

fn close(ctx: &Rc<Ctx>) {
    ctx.act(|b| {
        b.phone_reply_to = None;
        b.set_panel(|p| p.phone_reply = false)
    });
}

impl PhoneReply {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<PhoneReply> {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).resizable(false).build();
        window.add_css_class("momo-panel");
        window.init_layer_shell();
        window.set_namespace(Some("momo-phone-reply"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_anchor(Edge::Top, true);
        window.set_margin(Edge::Top, 140);
        window.set_monitor(ctx.monitor.borrow().as_ref());

        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("momo-card");
        card.add_css_class("momo-quick");
        card.set_size_request(460, -1);
        for m in [&card] {
            m.set_margin_start(8);
            m.set_margin_end(8);
            m.set_margin_top(8);
            m.set_margin_bottom(8);
        }

        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = label("↩ Reply", "momo-heading");
        title.set_hexpand(true);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        head.append(&title);
        head.append(&label("Enter to send · Esc to close", "momo-tiny"));
        card.append(&head);

        let message = wrap_label("", "momo-muted");
        message.set_lines(4);
        message.set_ellipsize(gtk::pango::EllipsizeMode::End);
        card.append(&message);

        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Your reply"));
        entry.set_max_length(2000);
        entry.add_css_class("momo-quick-entry");
        card.append(&entry);
        let error = wrap_label("", "momo-warning");
        error.set_visible(false);
        card.append(&error);
        window.set_child(Some(&card));

        {
            let (c, error) = (Rc::downgrade(ctx), error.clone());
            entry.connect_activate(move |e| {
                let Some(ctx) = c.upgrade() else { return };
                let text = e.text().to_string();
                let result = ctx.brain.borrow_mut().send_phone_reply(&text);
                match result {
                    Ok(()) => {
                        e.set_text("");
                        ctx.act(|_| {});
                    }
                    Err(message) => {
                        error.set_text(&message);
                        error.set_visible(true);
                    }
                }
            });
        }
        {
            let c = Rc::downgrade(ctx);
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    if let Some(ctx) = c.upgrade() {
                        close(&ctx);
                    }
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
        }
        window.present();
        entry.grab_focus();
        Rc::new(PhoneReply { window, title, message, entry, error, seen: Default::default() })
    }
}

impl Window for PhoneReply {
    fn refresh(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (to, info) = {
            let b = ctx.brain.borrow();
            (b.phone_reply_to.clone(), b.phone_reply_target())
        };
        if *self.seen.borrow() == to {
            return;
        }
        *self.seen.borrow_mut() = to;
        if let Some(info) = info {
            self.title.set_text(&format!("↩ {}", info.title));
            self.message.set_text(&info.text);
            self.message.set_visible(!info.text.is_empty());
        }
        self.error.set_visible(false);
        self.entry.set_text("");
        self.entry.grab_focus();
    }

    fn close(&self) {
        self.window.destroy();
    }
}

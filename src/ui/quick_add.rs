//! Quick add: a one-line box for adding a task from anywhere
//! (`momo --quick-add`, bound to a key, or "Quick Add Task" in the menu).

use super::panel::{label, wrap_label};
use super::{Ctx, Window};
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::rc::Rc;

pub struct QuickAdd {
    window: gtk::Window,
}

fn close(ctx: &Rc<Ctx>) {
    ctx.act(|b| b.set_panel(|p| p.quick_add = false));
}

impl QuickAdd {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<QuickAdd> {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).resizable(false).build();
        window.add_css_class("momo-panel");
        window.init_layer_shell();
        window.set_namespace(Some("momo-quick-add"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        // Anchored to the top edge only: the compositor centres it horizontally.
        window.set_anchor(Edge::Top, true);
        window.set_margin(Edge::Top, 140);
        window.set_monitor(ctx.monitor.borrow().as_ref());

        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("momo-card");
        card.add_css_class("momo-quick");
        card.set_size_request(460, -1);
        card.set_margin_start(8);
        card.set_margin_end(8);
        card.set_margin_top(8);
        card.set_margin_bottom(8);

        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = label("✿ Quick add", "momo-heading");
        title.set_hexpand(true);
        head.append(&title);
        head.append(&label("Enter to save · Esc to close", "momo-tiny"));
        card.append(&head);

        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Submit report tomorrow 5pm !"));
        entry.set_max_length(220);
        entry.add_css_class("momo-quick-entry");
        card.append(&entry);
        let hint = wrap_label(
            "Optional words: today · tomorrow/kal · mon…sun · 17:30 / 5pm · ! for high priority",
            "momo-tiny",
        );
        card.append(&hint);
        let error = wrap_label("", "momo-warning");
        error.set_visible(false);
        card.append(&error);
        window.set_child(Some(&card));

        {
            let (c, error) = (Rc::downgrade(ctx), error.clone());
            entry.connect_activate(move |e| {
                let Some(ctx) = c.upgrade() else { return };
                let text = e.text().to_string();
                let result = ctx.brain.borrow_mut().quick_add(&text);
                match result {
                    Ok(_) => {
                        e.set_text("");
                        close(&ctx);
                    }
                    Err(message) => {
                        error.set_text(&message);
                        error.set_visible(true);
                        ctx.act(|_| {});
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
        Rc::new(QuickAdd { window })
    }
}

impl Window for QuickAdd {
    fn refresh(self: &Rc<Self>, _ctx: &Rc<Ctx>) {}

    fn close(&self) {
        self.window.destroy();
    }
}

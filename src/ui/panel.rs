//! Floating card panels (Settings, Cozy Tasks, Our Moments, Timer).
//!
//! Each panel is a small layer-shell surface placed with margins, so it floats
//! above regular windows without the compositor tiling it. Dragging the
//! header moves it; Escape or × closes it.

use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::Cell;
use std::rc::Rc;

pub struct Panel {
    pub window: gtk::Window,
    pub body: gtk::Box,
    pos: Rc<Cell<(i32, i32)>>,
}

pub struct PanelOptions<'a> {
    pub namespace: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub width: i32,
    pub icon: Option<gtk::Widget>,
}

impl Panel {
    pub fn new(
        app: &gtk::Application,
        monitor: Option<&gtk::gdk::Monitor>,
        opts: PanelOptions,
        on_close: impl Fn() + 'static,
        on_moved: impl Fn(i32, i32) + 'static,
    ) -> Panel {
        let window = gtk::Window::builder().application(app).decorated(false).resizable(false).build();
        window.add_css_class("momo-panel");
        window.init_layer_shell();
        window.set_namespace(Some(opts.namespace));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(KeyboardMode::OnDemand);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Top, true);
        if let Some(m) = monitor {
            window.set_monitor(Some(m));
        }

        let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        card.add_css_class("momo-card");
        card.set_size_request(opts.width, -1);
        card.set_margin_start(6);
        card.set_margin_end(6);
        card.set_margin_top(6);
        card.set_margin_bottom(6);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        header.add_css_class("momo-drag-handle");
        if let Some(icon) = opts.icon {
            header.append(&icon);
        }
        let titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
        titles.set_hexpand(true);
        let title = gtk::Label::new(Some(opts.title));
        title.add_css_class("momo-title");
        title.set_xalign(0.0);
        let subtitle = gtk::Label::new(Some(opts.subtitle));
        subtitle.add_css_class("momo-subtitle");
        subtitle.set_xalign(0.0);
        titles.append(&title);
        subtitle.set_visible(!opts.subtitle.is_empty());
        titles.append(&subtitle);
        header.append(&titles);
        let close = gtk::Button::with_label("×");
        close.add_css_class("momo-close");
        close.set_valign(gtk::Align::Start);
        close.set_tooltip_text(Some("Close"));
        header.append(&close);
        card.append(&header);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        card.append(&body);
        window.set_child(Some(&card));

        let on_close = Rc::new(on_close);
        {
            let on_close = on_close.clone();
            close.connect_clicked(move |_| on_close());
        }
        {
            let on_close = on_close.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    on_close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(keys);
        }

        let pos = Rc::new(Cell::new((0, 0)));
        // Drag the header to move. Pointer coordinates are surface-local and
        // the surface moves with the pointer, so track the global position.
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let start_global = Rc::new(Cell::new((0.0, 0.0)));
        let start_pos = Rc::new(Cell::new((0, 0)));
        {
            let (pos, sg, sp) = (pos.clone(), start_global.clone(), start_pos.clone());
            drag.connect_drag_begin(move |_, x, y| {
                let p = pos.get();
                sp.set(p);
                sg.set((p.0 as f64 + x, p.1 as f64 + y));
            });
        }
        {
            let (pos, sg, sp, win) = (pos.clone(), start_global.clone(), start_pos.clone(), window.clone());
            drag.connect_drag_update(move |g, dx, dy| {
                let Some((sx, sy)) = g.start_point() else { return };
                let p = pos.get();
                let global = (p.0 as f64 + sx + dx, p.1 as f64 + sy + dy);
                let start = sg.get();
                let origin = sp.get();
                let next = (
                    (origin.0 as f64 + global.0 - start.0).round().max(0.0) as i32,
                    (origin.1 as f64 + global.1 - start.1).round().max(0.0) as i32,
                );
                pos.set(next);
                win.set_margin(Edge::Left, next.0);
                win.set_margin(Edge::Top, next.1);
            });
        }
        {
            let pos = pos.clone();
            let on_moved = Rc::new(on_moved);
            drag.connect_drag_end(move |_, _, _| {
                let p = pos.get();
                on_moved(p.0, p.1);
            });
        }
        header.add_controller(drag);

        Panel { window, body, pos }
    }

    pub fn place(&self, x: i32, y: i32) {
        let p = (x.max(0), y.max(0));
        self.pos.set(p);
        self.window.set_margin(Edge::Left, p.0);
        self.window.set_margin(Edge::Top, p.1);
    }


    pub fn natural_size(&self) -> (i32, i32) {
        let (_, w, _, _) = self.window.measure(gtk::Orientation::Horizontal, -1);
        let (_, h, _, _) = self.window.measure(gtk::Orientation::Vertical, w);
        (w, h)
    }
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    if !class.is_empty() {
        for c in class.split_whitespace() {
            l.add_css_class(c);
        }
    }
    l.set_xalign(0.0);
    l
}

pub fn wrap_label(text: &str, class: &str) -> gtk::Label {
    let l = label(text, class);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}

pub fn button(text: &str, primary: bool) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("momo-btn");
    if primary {
        b.add_css_class("momo-primary");
    }
    b
}

/// A row of exclusive toggle buttons. Returns the buttons in order.
pub fn tab_row(labels: &[&str]) -> (gtk::Box, Vec<gtk::ToggleButton>) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    for text in labels {
        let b = gtk::ToggleButton::with_label(text);
        b.add_css_class("momo-tab");
        if let Some(first) = buttons.first() {
            b.set_group(Some(first));
        }
        row.append(&b);
        buttons.push(b);
    }
    (row, buttons)
}

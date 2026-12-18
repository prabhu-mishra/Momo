//! Speech bubble: its own small layer surface placed beside Momo's face.
//! It ignores input except for the × on dismissible messages.

use super::Ctx;
use crate::brain::BubbleContent;
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

const WIDTH: i32 = 264;
const TAIL: i32 = 9;
const GAP: f64 = 12.0;

pub struct BubbleView {
    pub window: gtk::Window,
    title: gtk::Label,
    text: gtk::Label,
    close: gtk::Button,
    panel: gtk::DrawingArea,
    tail_left: Rc<Cell<bool>>,
    content: RefCell<BubbleContent>,
    shown: Cell<bool>,
    fade: RefCell<Option<(Instant, f64, f64, gtk::TickCallbackId)>>,
    opacity: Rc<Cell<f64>>,
    margins: Cell<(i32, i32)>,
}

impl BubbleView {
    pub fn new(ctx: &Rc<Ctx>) -> BubbleView {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).resizable(false).build();
        window.add_css_class("momo-transparent");
        window.init_layer_shell();
        window.set_namespace(Some("momo-bubble"));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Top, true);
        window.set_monitor(ctx.monitor.borrow().as_ref());

        let overlay = gtk::Overlay::new();
        // The panel itself sizes the surface; the tail is drawn on top of
        // its border by a non-interactive overlay.
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.add_css_class("momo-bubble");
        frame.set_margin_start(TAIL);
        frame.set_margin_end(TAIL);
        frame.set_size_request(WIDTH, -1);
        frame.set_valign(gtk::Align::Start);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.set_margin_top(11);
        column.set_margin_bottom(11);
        column.set_margin_start(11);
        column.set_margin_end(11);
        let title = gtk::Label::new(None);
        title.add_css_class("momo-bubble-title");
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_max_width_chars(1);
        title.set_hexpand(true);
        let text = gtk::Label::new(None);
        text.add_css_class("momo-bubble-text");
        text.set_xalign(0.0);
        text.set_wrap(true);
        text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        text.set_max_width_chars(1);
        column.append(&title);
        column.append(&text);
        frame.append(&column);
        overlay.set_child(Some(&frame));

        let panel = gtk::DrawingArea::new();
        panel.set_can_target(false);
        let tail_left = Rc::new(Cell::new(true));
        {
            let tail_left = tail_left.clone();
            panel.set_draw_func(move |_, cr, w, _| draw_tail(cr, w as f64, tail_left.get()));
        }
        overlay.add_overlay(&panel);

        let close = gtk::Button::with_label("×");
        close.add_css_class("momo-bubble-close");
        close.set_halign(gtk::Align::End);
        close.set_valign(gtk::Align::Start);
        close.set_margin_top(6);
        close.set_margin_end(TAIL + 7);
        close.set_visible(false);
        let weak = Rc::downgrade(ctx);
        close.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                ctx.act(|b| b.dismiss_bubble());
            }
        });
        overlay.add_overlay(&close);
        window.set_child(Some(&overlay));
        window.set_opacity(0.0);
        window.connect_realize(|w| {
            if let Some(surface) = w.surface() {
                surface.set_input_region(Some(&cairo::Region::create()));
            }
        });

        BubbleView {
            window,
            title,
            text,
            close,
            panel,
            tail_left,
            content: RefCell::new(BubbleContent::default()),
            shown: Cell::new(false),
            fade: RefCell::new(None),
            opacity: Rc::new(Cell::new(0.0)),
            margins: Cell::new((-1, -1)),
        }
    }

    pub fn sync(&self, ctx: &Rc<Ctx>) {
        let (active, content, reduced) = {
            let b = ctx.brain.borrow();
            (b.bubble_active(), b.bubble.clone(), b.reduced_motion())
        };
        if *self.content.borrow() != content {
            self.apply_content(&content);
            *self.content.borrow_mut() = content;
        }
        if active && !self.shown.get() {
            self.shown.set(true);
            self.reposition(ctx);
            self.window.present();
            self.fade_to(1.0, reduced);
        } else if !active && self.shown.get() {
            self.shown.set(false);
            self.fade_to(0.0, reduced);
        } else if active {
            self.reposition(ctx);
        }
    }

    fn apply_content(&self, c: &BubbleContent) {
        self.title.set_text(&c.title);
        self.title.set_visible(!c.dialogue_mode);
        self.text.set_text(&c.subtitle);
        self.text.set_visible(!c.subtitle.is_empty());
        for (label, cls) in [(&self.title, "now-playing"), (&self.text, "now-playing")] {
            if c.now_playing {
                label.add_css_class(cls);
            } else {
                label.remove_css_class(cls);
            }
        }
        if c.dialogue_mode {
            self.text.add_css_class("dialogue");
        } else {
            self.text.remove_css_class("dialogue");
        }
        let ellipsize = if c.now_playing { gtk::pango::EllipsizeMode::End } else { gtk::pango::EllipsizeMode::None };
        self.title.set_ellipsize(ellipsize);
        self.text.set_ellipsize(ellipsize);
        self.title.set_wrap(!c.now_playing);
        self.text.set_wrap(!c.now_playing);
        self.close.set_visible(c.dismissible);
        if let Some(parent) = self.title.parent() {
            parent.set_margin_end(if c.dismissible { 29 } else { 11 });
        }
        // Shrink-wrap the surface to the new text.
        self.window.set_default_size(1, 1);
        self.update_input_region(c.dismissible);
    }

    fn update_input_region(&self, dismissible: bool) {
        let Some(surface) = self.window.surface() else { return };
        let region = cairo::Region::create();
        if dismissible {
            let x = WIDTH + TAIL - 26;
            let _ = region.union_rectangle(&cairo::RectangleInt::new(x - 2, 4, 23, 23));
        }
        surface.set_input_region(Some(&region));
    }

    fn natural_height(&self) -> i32 {
        let (_, h, _, _) = self.window.measure(gtk::Orientation::Vertical, WIDTH + 2 * TAIL);
        h.max(40)
    }

    /// Follows Momo's face; flips to the left when the right side is too tight.
    pub fn reposition(&self, ctx: &Ctx) {
        let bob = ctx.pet.get().map(|p| p.bob_offset()).unwrap_or(0.0);
        let now_playing = self.content.borrow().now_playing;
        let height = self.natural_height() as f64;
        let (x, y, tail_left) = {
            let b = ctx.brain.borrow();
            let s = b.scale;
            // Character coordinates → work area.
            let map_x = |cx: f64| b.pet_x + 150.0 * s + (cx - 135.0) * s;
            let map_y = |cy: f64| b.pet_y + (340.0 * s - 8.0) - (320.0 - cy - bob) * s;
            let (face_l, face_r) = if now_playing {
                (map_x(27.0), map_x(243.0))
            } else {
                (map_x(270.0 * 0.36), map_x(270.0 * 0.64))
            };
            let face_top = map_y(320.0 * 0.35);
            let face_h = 320.0 * 0.18 * s;
            let (aw, ah) = (b.area_w, b.area_h);
            let w = WIDTH as f64;
            let tail = TAIL as f64;
            let right_x = face_r + GAP + tail;
            let left_x = face_l - GAP - tail - w;
            let has_area = aw > 0.0 && ah > 0.0;
            let (x, tail_left) = if !has_area || aw - right_x >= w {
                (right_x, true)
            } else if left_x >= 0.0 {
                (left_x, false)
            } else if aw - right_x >= left_x {
                (right_x.min(aw - w).max(tail), true)
            } else {
                (left_x.max(0.0).min(aw - w - tail), false)
            };
            let target_tail_y = face_top + (face_h * 0.25).min(18.0);
            let mut y = target_tail_y - 27.0;
            if has_area {
                y = y.clamp(0.0, (ah - height).max(0.0));
            }
            (x, y, tail_left)
        };
        if self.tail_left.get() != tail_left {
            self.tail_left.set(tail_left);
            self.panel.queue_draw();
        }
        let margins = ((x - TAIL as f64).round() as i32, y.round() as i32);
        if self.margins.get() != margins {
            self.margins.set(margins);
            self.window.set_margin(Edge::Left, margins.0.max(0));
            self.window.set_margin(Edge::Top, margins.1.max(0));
        }
    }

    fn fade_to(&self, target: f64, reduced: bool) {
        if let Some((_, _, _, id)) = self.fade.borrow_mut().take() {
            id.remove();
        }
        if reduced {
            self.set_opacity(target);
            return;
        }
        let from = self.opacity.get();
        let window = self.window.clone();
        let opacity = self.opacity.clone();
        let start = Instant::now();
        let id = self.window.add_tick_callback(move |w, _| {
            let p = (start.elapsed().as_secs_f64() * 1000.0 / 180.0).min(1.0);
            let eased = 1.0 - (1.0 - p).powi(3);
            let value = from + (target - from) * eased;
            opacity.set(value);
            w.set_opacity(value);
            if p >= 1.0 {
                if target <= 0.0 {
                    let w = window.clone();
                    glib::idle_add_local_once(move || {
                        if w.opacity() <= 0.0 {
                            w.set_visible(false);
                        }
                    });
                }
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        *self.fade.borrow_mut() = Some((start, from, target, id));
    }

    fn set_opacity(&self, value: f64) {
        self.opacity.set(value);
        self.window.set_opacity(value);
        if value <= 0.0 {
            self.window.set_visible(false);
        }
    }
}

fn draw_tail(cr: &cairo::Context, w: f64, tail_left: bool) {
    let tail = TAIL as f64;
    let fill = (1.0, 0xf7 as f64 / 255.0, 0xf0 as f64 / 255.0);
    let stroke = (0xd9 as f64 / 255.0, 0xaa as f64 / 255.0, 0x99 as f64 / 255.0);
    let half = 9.19;
    let (edge, dir) = if tail_left { (tail + 0.5, -1.0) } else { (w - tail - 0.5, 1.0) };
    let cy = 27.5;
    // Outer half of a 13 px square rotated 45°, merged into the panel edge.
    cr.move_to(edge, cy - half);
    cr.line_to(edge + dir * half, cy);
    cr.line_to(edge, cy + half);
    cr.close_path();
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    let _ = cr.fill();
    cr.rectangle(edge - dir * 1.5 - 0.75, cy - half + 1.0, 1.5, 2.0 * half - 2.0);
    let _ = cr.fill();
    cr.move_to(edge, cy - half);
    cr.line_to(edge + dir * half, cy);
    cr.line_to(edge, cy + half);
    cr.set_source_rgb(stroke.0, stroke.1, stroke.2);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

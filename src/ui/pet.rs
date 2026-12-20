//! Momo herself: a small layer-shell surface that is exactly as big as the
//! character, moved with layer margins. Only the hood/body rectangle accepts
//! input, so clicks everywhere else fall through to the desktop.
//!
//! Animation is time-based and driven only while something moves: a 10 Hz
//! timer for the gentle idle bob, ~30 Hz for floating glyphs, and the frame
//! clock while walking or bouncing. A still Momo costs no CPU at all.

use super::assets::{Art, ART_H, ART_W};
use super::Ctx;
use crate::brain::{Brain, Expr};
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Instant;

// Character drawing space (the original 270×320 item).
const CHAR_W: f64 = 270.0;
const CHAR_H: f64 = 320.0;
const HIT: (f64, f64, f64, f64) = (53.0, 36.0, 166.0, 276.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Visual {
    pub expr: Expr,
    pub walk: bool,
    pub preview_walk: bool,
    pub dir: i32,
    pub reduced: bool,
    pub dragging: bool,
    pub music: bool,
    pub shutting: bool,
    pub scale: f64,
    pub speed: f64,
    pub reaction_id: u64,
    pub pose: Option<crate::brain::pose::Pose>,
    /// Changes each time a new bubble shows (0 = none); Momo moves her mouth.
    pub talk: u64,
    pub talk_len: u32,
}

impl Visual {
    fn from(b: &Brain) -> Visual {
        Visual {
            expr: b.expression,
            walk: b.walk_animation_active(),
            preview_walk: b.walking,
            dir: b.walk_direction,
            reduced: b.reduced_motion(),
            dragging: b.dragging,
            music: b.music_presentation_allowed(),
            shutting: b.shutting_down,
            scale: b.scale,
            speed: b.walking_speed(),
            reaction_id: b.reaction_id,
            pose: b.pose(),
            talk: talk_key(b),
            talk_len: b.bubble.subtitle.chars().count().max(b.bubble.title.chars().count()) as u32,
        }
    }
    fn idle_bob(&self) -> bool {
        !self.walk && !self.dragging && !self.reduced && matches!(self.expr, Expr::Idle | Expr::Blink)
    }
    fn sleep_glyphs(&self) -> bool {
        self.expr == Expr::Sleepy && !self.walk && !self.dragging && !self.shutting
    }
    fn glyphs_animate(&self) -> bool {
        !self.reduced && !self.walk && !self.dragging && !self.shutting && (self.sleep_glyphs() || self.music)
    }
    fn walk_art(&self) -> bool {
        self.walk && !self.reduced
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Drive {
    Still,
    Slow,
    Medium,
    Fast,
}

/// A little effect floating around Momo: hearts on a headpat, sparkles when
/// she's happy, an anger mark when she pouts, a "?" when she's curious.
#[derive(Clone, Copy, PartialEq, Debug)]
enum FxKind {
    Heart,
    Sparkle,
    Anger,
    Question,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    kind: FxKind,
    start: Instant,
    /// Delay before it appears, ms.
    delay: f64,
    /// Lifetime after the delay, ms.
    life: f64,
    /// Start position in character space (270×320), and drift per second.
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    size: f64,
    /// Sway phase, so hearts don't move in lockstep.
    phase: f64,
}

impl Particle {
    fn alive(&self) -> bool {
        self.start.elapsed().as_secs_f64() * 1000.0 < self.delay + self.life
    }
}

/// Tiny deterministic noise (no RNG crate needed for a few hearts).
fn jitter(seed: &mut u64) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 10_000) as f64 / 10_000.0
}

struct Anim {
    epoch: Instant,
    /// The squash-and-stretch on a headpat.
    squish_start: Option<Instant>,
    blink_start: Option<Instant>,
    talk_start: Option<Instant>,
    talk_ms: f64,
    particles: Vec<Particle>,
    seed: u64,
    bounce_start: Option<Instant>,
    scale_from: f64,
    scale_to: f64,
    scale_start: Option<Instant>,
    walk_start: Instant,
    glyph_start: Instant,
    music_first_cycle: bool,
    drive: Drive,
    timer: Option<glib::SourceId>,
    tick: Option<gtk::TickCallbackId>,
    last_frame: Option<Instant>,
}

struct Drag {
    active: bool,
    moved: bool,
    start_global: (f64, f64),
    start_pet: (f64, f64),
    last_offset: (f64, f64),
    samples: Vec<(Instant, f64, bool)>,
    last_dir: Option<(f64, f64, Instant)>,
    shake_fired: bool,
    last_shake: Option<Instant>,
}

pub struct PetView {
    pub window: gtk::Window,
    canvas: gtk::DrawingArea,
    fx: gtk::DrawingArea,
    layouts: RefCell<Vec<(String, u32, gtk::pango::Layout)>>,
    visual: Cell<Option<Visual>>,
    anim: RefCell<Anim>,
    drag: RefCell<Drag>,
    margins: Cell<(i32, i32)>,
    size: Cell<(i32, i32)>,
    menu: RefCell<Option<gtk::Popover>>,
    menu_anchor: Cell<(f64, f64)>,
}

fn in_out_sine(p: f64) -> f64 {
    -((PI * p).cos() - 1.0) / 2.0
}
fn out_sine(p: f64) -> f64 {
    (p * PI / 2.0).sin()
}
fn out_quad(p: f64) -> f64 {
    1.0 - (1.0 - p) * (1.0 - p)
}
fn out_cubic(p: f64) -> f64 {
    1.0 - (1.0 - p).powi(3)
}
fn out_bounce(mut p: f64) -> f64 {
    let (n1, d1) = (7.5625, 2.75);
    if p < 1.0 / d1 {
        n1 * p * p
    } else if p < 2.0 / d1 {
        p -= 1.5 / d1;
        n1 * p * p + 0.75
    } else if p < 2.5 / d1 {
        p -= 2.25 / d1;
        n1 * p * p + 0.9375
    } else {
        p -= 2.625 / d1;
        n1 * p * p + 0.984375
    }
}

impl PetView {
    pub fn new(ctx: &Rc<Ctx>) -> PetView {
        let window = gtk::Window::builder().application(&ctx.app).decorated(false).resizable(false).build();
        window.set_title(Some("Momo"));
        window.add_css_class("momo-transparent");
        window.init_layer_shell();
        window.set_namespace(Some("momo"));
        window.set_layer(Layer::Top);
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Top, true);
        window.set_monitor(ctx.monitor.borrow().as_ref());

        // Art layer (cached between frames) + glyph layer on top. Floating
        // notes and Zzz only repaint the small glyph layer.
        let canvas = gtk::DrawingArea::new();
        let fx = gtk::DrawingArea::new();
        fx.set_can_target(false);
        let layers = gtk::Overlay::new();
        layers.set_child(Some(&canvas));
        layers.add_overlay(&fx);
        window.set_child(Some(&layers));

        let view = PetView {
            window,
            canvas,
            fx,
            layouts: RefCell::new(Vec::new()),
            visual: Cell::new(None),
            anim: RefCell::new(Anim {
                epoch: Instant::now(),
                squish_start: None,
                blink_start: None,
                talk_start: None,
                talk_ms: 0.0,
                particles: Vec::new(),
                seed: 0x9E37_79B9_7F4A_7C15 ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1,
                bounce_start: None,
                scale_from: 1.0,
                scale_to: 1.0,
                scale_start: None,
                walk_start: Instant::now(),
                glyph_start: Instant::now(),
                music_first_cycle: true,
                drive: Drive::Still,
                timer: None,
                tick: None,
                last_frame: None,
            }),
            drag: RefCell::new(Drag {
                active: false,
                moved: false,
                start_global: (0.0, 0.0),
                start_pet: (0.0, 0.0),
                last_offset: (0.0, 0.0),
                samples: Vec::new(),
                last_dir: None,
                shake_fired: false,
                last_shake: None,
            }),
            margins: Cell::new((-1, -1)),
            size: Cell::new((0, 0)),
            menu: RefCell::new(None),
            menu_anchor: Cell::new((0.0, 0.0)),
        };
        view.connect(ctx);
        view.window.present();
        view
    }

    fn connect(&self, ctx: &Rc<Ctx>) {
        let weak = Rc::downgrade(ctx);
        self.canvas.set_draw_func(move |_, cr, w, h| {
            if let Some(ctx) = weak.upgrade() {
                if let Some(pet) = ctx.pet.get() {
                    pet.draw(&ctx, cr, w as f64, h as f64);
                }
            }
        });
        let weak = Rc::downgrade(ctx);
        self.fx.set_draw_func(move |_, cr, _, _| {
            if let Some(ctx) = weak.upgrade() {
                if let Some(pet) = ctx.pet.get() {
                    pet.draw_fx(cr);
                }
            }
        });

        let weak = Rc::downgrade(ctx);
        self.window.connect_realize(move |_| {
            if let Some(ctx) = weak.upgrade() {
                if let Some(pet) = ctx.pet.get() {
                    pet.update_input_region();
                }
            }
        });

        // Hover: curious reactions and roaming pause.
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(ctx);
        motion.connect_enter(move |_, _, _| {
            if let Some(ctx) = weak.upgrade() {
                ctx.act(|b| b.pointer_entered());
            }
        });
        let weak = Rc::downgrade(ctx);
        motion.connect_leave(move |_| {
            if let Some(ctx) = weak.upgrade() {
                ctx.act(|b| b.pointer_left());
            }
        });
        self.canvas.add_controller(motion);

        // Right click: context menu.
        let right = gtk::GestureClick::new();
        right.set_button(gdk::BUTTON_SECONDARY);
        let weak = Rc::downgrade(ctx);
        right.connect_released(move |_, _, x, y| {
            let Some(ctx) = weak.upgrade() else { return };
            if let Some(pet) = ctx.pet.get() {
                pet.menu_anchor.set((x, y));
            }
            ctx.act(|b| b.context_requested());
        });
        self.canvas.add_controller(right);

        // Left button: click (headpat) or drag.
        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        let weak = Rc::downgrade(ctx);
        drag.connect_drag_begin(move |_, x, y| {
            let Some(ctx) = weak.upgrade() else { return };
            let Some(pet) = ctx.pet.get() else { return };
            let (mx, my) = pet.margins.get();
            let b = ctx.brain.borrow();
            let mut d = pet.drag.borrow_mut();
            d.active = true;
            d.moved = false;
            d.start_global = (mx as f64 + x, my as f64 + y);
            d.start_pet = (b.pet_x, b.pet_y);
            d.last_offset = (0.0, 0.0);
            d.samples.clear();
            d.last_dir = None;
            d.shake_fired = false;
        });
        let weak = Rc::downgrade(ctx);
        drag.connect_drag_update(move |g, dx, dy| {
            let Some(ctx) = weak.upgrade() else { return };
            let Some(pet) = ctx.pet.get() else { return };
            let Some((sx, sy)) = g.start_point() else { return };
            pet.drag_update(&ctx, sx + dx, sy + dy);
        });
        let weak = Rc::downgrade(ctx);
        drag.connect_drag_end(move |g, dx, dy| {
            let Some(ctx) = weak.upgrade() else { return };
            let Some(pet) = ctx.pet.get() else { return };
            if let Some((sx, sy)) = g.start_point() {
                pet.drag_update(&ctx, sx + dx, sy + dy);
            }
            let (moved, upward) = {
                let mut d = pet.drag.borrow_mut();
                d.active = false;
                d.samples.clear();
                (d.moved, !d.shake_fired && d.last_offset.1 < -110.0)
            };
            if moved {
                ctx.act(move |b| b.drag_finished(upward));
            } else {
                ctx.act(|b| b.clicked());
            }
        });
        self.canvas.add_controller(drag);
    }

    fn drag_update(&self, ctx: &Rc<Ctx>, local_x: f64, local_y: f64) {
        let (mx, my) = self.margins.get();
        let global = (mx as f64 + local_x, my as f64 + local_y);
        let (start_global, start_pet, was_moved) = {
            let d = self.drag.borrow();
            if !d.active {
                return;
            }
            (d.start_global, d.start_pet, d.moved)
        };
        let offset = (global.0 - start_global.0, global.1 - start_global.1);
        if !was_moved && offset.0.hypot(offset.1) <= 7.0 {
            return;
        }
        let shake = {
            let mut d = self.drag.borrow_mut();
            d.moved = true;
            let step = (offset.0 - d.last_offset.0, offset.1 - d.last_offset.1);
            d.last_offset = offset;
            track_shake(&mut d, step)
        };
        let target = (start_pet.0 + offset.0, start_pet.1 + offset.1);
        ctx.act(move |b| {
            if !was_moved {
                b.drag_started();
            }
            b.drag_to(target.0, target.1);
            if shake {
                b.shake_detected();
            }
        });
    }

    /// Surface-local rectangle of the character's hood/body.
    fn hit_rect(scale: f64) -> (i32, i32, i32, i32) {
        let x = 150.0 * scale + (HIT.0 - CHAR_W / 2.0) * scale;
        let y = (340.0 * scale - 8.0) - (CHAR_H - HIT.1) * scale;
        (x.floor() as i32, y.floor() as i32, (HIT.2 * scale).ceil() as i32, (HIT.3 * scale).ceil() as i32)
    }

    fn update_input_region(&self) {
        let Some(surface) = self.window.surface() else { return };
        let scale = self.visual.get().map(|v| v.scale).unwrap_or(1.0);
        let (x, y, w, h) = Self::hit_rect(scale);
        let region = cairo::Region::create_rectangle(&cairo::RectangleInt::new(x, y, w, h));
        surface.set_input_region(Some(&region));
    }

    pub fn sync(&self, ctx: &Rc<Ctx>) {
        let (visual, pos, menu_open, size) = {
            let b = ctx.brain.borrow();
            (
                Visual::from(&b),
                (b.pet_x.round() as i32, b.pet_y.round() as i32),
                b.panels.menu,
                (b.pet_w().round() as i32, b.pet_h().round() as i32),
            )
        };
        let previous = self.visual.replace(Some(visual));

        if self.size.get() != size {
            self.size.set(size);
            self.canvas.set_content_width(size.0);
            self.canvas.set_content_height(size.1);
            self.window.set_default_size(size.0, size.1);
            self.update_input_region();
        }
        if self.margins.get() != pos {
            self.margins.set(pos);
            self.window.set_margin(Edge::Left, pos.0);
            self.window.set_margin(Edge::Top, pos.1);
        }
        ctx.art.set_density(visual.scale * self.canvas.scale_factor() as f64);

        {
            let mut a = self.anim.borrow_mut();
            let prev = previous;
            let joyful_now = visual.expr.joyful() && !visual.walk && !visual.dragging && !visual.reduced;
            let joyful_before = prev.is_some_and(|p| p.expr.joyful() && !p.walk && !p.dragging && !p.reduced);
            if joyful_now && (!joyful_before || prev.is_some_and(|p| p.reaction_id != visual.reaction_id)) {
                a.bounce_start = Some(Instant::now());
            }
            if !joyful_now {
                a.bounce_start = None;
            }
            let target = if visual.expr.joyful() { 1.025 } else { 1.0 };
            if (a.scale_to - target).abs() > 1e-6 {
                let current = Self::reaction_scale_now(&a);
                a.scale_from = current;
                a.scale_to = target;
                a.scale_start = if visual.reduced { None } else { Some(Instant::now()) };
            }
            if visual.expr == Expr::Blink && !prev.is_some_and(|p| p.expr == Expr::Blink) {
                a.blink_start = Some(Instant::now());
            }
            if visual.talk == 0 || visual.reduced {
                a.talk_start = None;
            } else if prev.is_none_or(|p| p.talk != visual.talk) {
                a.talk_start = Some(Instant::now());
                a.talk_ms = (visual.talk_len as f64 * 55.0).clamp(700.0, 2600.0);
            }
            if visual.walk && !prev.is_some_and(|p| p.walk) {
                a.walk_start = Instant::now();
            }
            if !visual.walk && prev.is_some_and(|p| p.walk) {
                ctx.art.drop_walk_frames();
            }
            if !visual.reduced && !visual.walk && !visual.dragging && !visual.shutting {
                let reacted = prev.is_none_or(|p| p.reaction_id != visual.reaction_id);
                let entered = prev.is_none_or(|p| p.expr != visual.expr);
                match visual.expr {
                    Expr::Headpat if reacted || entered => {
                        a.squish_start = Some(Instant::now());
                        Self::spawn(&mut a, FxKind::Heart);
                    }
                    Expr::Happy if reacted || entered => Self::spawn(&mut a, FxKind::Sparkle),
                    Expr::Pout if entered => Self::spawn(&mut a, FxKind::Anger),
                    Expr::Curious if entered => Self::spawn(&mut a, FxKind::Question),
                    _ => {}
                }
            }
            if visual.reduced {
                a.particles.clear();
                a.squish_start = None;
            }
            let glyphs_before = prev.is_some_and(|p| p.sleep_glyphs() || p.music);
            if (visual.sleep_glyphs() || visual.music) && !glyphs_before {
                a.glyph_start = Instant::now();
                a.music_first_cycle = true;
            }
        }

        if previous != Some(visual) {
            self.canvas.queue_draw();
            self.fx.queue_draw();
        }
        self.update_drive(ctx);
        self.sync_menu(ctx, menu_open);
    }

    fn spawn(a: &mut Anim, kind: FxKind) {
        let now = Instant::now();
        a.particles.retain(|p| p.alive() && p.kind != kind);
        let mut seed = a.seed;
        match kind {
            FxKind::Heart => {
                for i in 0..5 {
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    a.particles.push(Particle {
                        kind,
                        start: now,
                        delay: i as f64 * 110.0,
                        life: 1150.0 + 250.0 * jitter(&mut seed),
                        x: 135.0 + side * (18.0 + 42.0 * jitter(&mut seed)),
                        y: 78.0 + 20.0 * jitter(&mut seed),
                        vx: side * (8.0 + 14.0 * jitter(&mut seed)),
                        vy: -(46.0 + 18.0 * jitter(&mut seed)),
                        size: 13.0 + 7.0 * jitter(&mut seed),
                        phase: jitter(&mut seed) * PI * 2.0,
                    });
                }
            }
            FxKind::Sparkle => {
                for i in 0..7 {
                    let angle = -PI / 2.0 + (i as f64 - 3.0) * 0.42 + 0.2 * (jitter(&mut seed) - 0.5);
                    let r = 96.0 + 26.0 * jitter(&mut seed);
                    a.particles.push(Particle {
                        kind,
                        start: now,
                        delay: 70.0 * i as f64,
                        life: 800.0 + 300.0 * jitter(&mut seed),
                        x: 135.0 + r * angle.cos(),
                        y: 160.0 + r * angle.sin() * 0.95,
                        vx: 0.0,
                        vy: -8.0,
                        size: 7.0 + 7.0 * jitter(&mut seed),
                        phase: jitter(&mut seed) * PI,
                    });
                }
            }
            FxKind::Anger => a.particles.push(Particle {
                kind, start: now, delay: 0.0, life: 1700.0, x: 198.0, y: 68.0, vx: 0.0, vy: 0.0, size: 16.0, phase: 0.0,
            }),
            FxKind::Question => a.particles.push(Particle {
                kind, start: now, delay: 0.0, life: 1500.0, x: 200.0, y: 58.0, vx: 0.0, vy: -6.0, size: 24.0, phase: 0.0,
            }),
        }
        a.seed = seed;
    }

    fn effects_alive(a: &Anim) -> bool {
        a.particles.iter().any(Particle::alive)
    }

    fn squish_now(a: &Anim) -> f64 {
        let Some(start) = a.squish_start else { return 0.0 };
        let p = start.elapsed().as_secs_f64() * 1000.0 / 520.0;
        if p >= 1.0 {
            return 0.0;
        }
        // Squash, stretch, settle.
        0.075 * (1.0 - p).powi(2) * (p * PI * 3.0).cos()
    }

    fn reaction_scale_now(a: &Anim) -> f64 {
        match a.scale_start {
            Some(start) => {
                let p = (start.elapsed().as_secs_f64() * 1000.0 / 180.0).min(1.0);
                a.scale_from + (a.scale_to - a.scale_from) * out_cubic(p)
            }
            None => a.scale_to,
        }
    }

    /// Blink in three steps (half, closed, half) and a moving mouth while a
    /// new bubble shows, when those pictures exist.
    fn face_frame(ctx: &Ctx, a: &Anim, v: &Visual, art: Art) -> Art {
        if v.walk_art() || v.dragging {
            return art;
        }
        if art == Art::Blink && ctx.art.get(Art::BlinkHalf).is_some() {
            let t = a.blink_start.map_or(999.0, |s| s.elapsed().as_secs_f64() * 1000.0);
            return if (55.0..125.0).contains(&t) { Art::Blink } else { Art::BlinkHalf };
        }
        if art == Art::Idle {
            if let Some(start) = a.talk_start {
                let t = start.elapsed().as_secs_f64() * 1000.0;
                if t < a.talk_ms {
                    // closed, a little open, open, a little open… at ~11 fps
                    let step = (t / 90.0) as u64 % 4;
                    let frame = match step {
                        1 | 3 => Some(Art::Talk(0)),
                        2 => Some(Art::Talk(1)),
                        _ => None,
                    };
                    if let Some(f) = frame {
                        if ctx.art.get(f).is_some() {
                            return f;
                        }
                    }
                }
            }
        }
        art
    }

    fn mouth_or_eyes_moving(&self, ctx: &Ctx, a: &Anim, v: &Visual) -> bool {
        if v.reduced || v.walk_art() {
            return false;
        }
        let blinking = v.expr == Expr::Blink
            && a.blink_start.is_some_and(|s| s.elapsed().as_millis() < 200)
            && ctx.art.get(Art::BlinkHalf).is_some();
        let talking = matches!(v.expr, Expr::Idle | Expr::Blink)
            && a.talk_start.is_some_and(|s| s.elapsed().as_secs_f64() * 1000.0 < a.talk_ms + 100.0)
            && ctx.art.get(Art::Talk(0)).is_some();
        blinking || talking
    }

    fn wanted_drive(&self, ctx: &Ctx) -> Drive {
        let Some(v) = self.visual.get() else { return Drive::Still };
        let a = self.anim.borrow();
        let bouncing = a.bounce_start.is_some_and(|s| s.elapsed().as_millis() < 1360);
        let scaling = a.scale_start.is_some_and(|s| s.elapsed().as_millis() < 180);
        let travelling = ctx.brain.borrow().roaming_moving();
        let squishing = a.squish_start.is_some_and(|s| s.elapsed().as_millis() < 540);
        if bouncing || scaling || travelling || squishing || Self::effects_alive(&a) || v.walk_art() {
            Drive::Fast
        } else if v.glyphs_animate() || self.mouth_or_eyes_moving(ctx, &a, &v) {
            Drive::Medium
        } else if v.idle_bob() {
            Drive::Slow
        } else {
            Drive::Still
        }
    }

    fn update_drive(&self, ctx: &Rc<Ctx>) {
        let wanted = self.wanted_drive(ctx);
        let mut a = self.anim.borrow_mut();
        if a.drive == wanted {
            return;
        }
        if let Some(id) = a.timer.take() {
            id.remove();
        }
        if let Some(id) = a.tick.take() {
            id.remove();
        }
        a.drive = wanted;
        let interval = match wanted {
            Drive::Still => return,
            Drive::Slow => 125,
            Drive::Medium => 50,
            Drive::Fast => {
                let weak = Rc::downgrade(ctx);
                a.tick = Some(self.canvas.add_tick_callback(move |_, _| {
                    match weak.upgrade() {
                        Some(ctx) => {
                            ctx.pet.get().map(|p| p.frame(&ctx));
                            glib::ControlFlow::Continue
                        }
                        None => glib::ControlFlow::Break,
                    }
                }));
                return;
            }
        };
        let weak = Rc::downgrade(ctx);
        a.timer = Some(glib::timeout_add_local(std::time::Duration::from_millis(interval), move || {
            match weak.upgrade() {
                Some(ctx) => {
                    ctx.pet.get().map(|p| p.frame(&ctx));
                    glib::ControlFlow::Continue
                }
                None => glib::ControlFlow::Break,
            }
        }));
    }

    /// One animation step.
    fn frame(&self, ctx: &Rc<Ctx>) {
        {
            // Cap the frame clock at ~60 fps on high refresh displays.
            let mut a = self.anim.borrow_mut();
            if a.drive == Drive::Fast {
                if a.last_frame.is_some_and(|t| t.elapsed().as_millis() < 15) {
                    return;
                }
                a.last_frame = Some(Instant::now());
            }
        }
        let travelling = ctx.brain.borrow().roaming_moving();
        if travelling {
            let ended = match ctx.brain.try_borrow_mut() {
                Ok(mut b) => !b.advance_travel(),
                Err(_) => false,
            };
            if ended {
                ctx.sync();
            } else if let Ok(b) = ctx.brain.try_borrow() {
                let pos = (b.pet_x.round() as i32, b.pet_y.round() as i32);
                drop(b);
                if self.margins.get() != pos {
                    self.margins.set(pos);
                    self.window.set_margin(Edge::Left, pos.0);
                    self.window.set_margin(Edge::Top, pos.1);
                }
                if let Some(bubble) = ctx.bubble.get() {
                    bubble.reposition(ctx);
                }
            }
        }
        let (art_moving, fx_moving) = {
            let a = self.anim.borrow();
            let v = self.visual.get();
            let bouncing = a.bounce_start.is_some_and(|s| s.elapsed().as_millis() < 1400);
            let scaling = a.scale_start.is_some_and(|s| s.elapsed().as_millis() < 220);
            let squishing = a.squish_start.is_some_and(|s| s.elapsed().as_millis() < 560);
            let face = v.is_some_and(|v| self.mouth_or_eyes_moving(ctx, &a, &v));
            let art = bouncing || scaling || squishing || face || v.is_some_and(|v| v.walk_art() || v.idle_bob());
            // One more fx frame after the last particle ends clears it away.
            let fx = v.is_some_and(|v| v.glyphs_animate()) || scaling || !a.particles.is_empty();
            (art, fx)
        };
        if art_moving {
            self.canvas.queue_draw();
        }
        if fx_moving {
            self.fx.queue_draw();
            let mut a = self.anim.borrow_mut();
            if !a.particles.is_empty() && !Self::effects_alive(&a) {
                a.particles.clear();
            }
        }
        if self.wanted_drive(ctx) != self.anim.borrow().drive {
            let ctx = ctx.clone();
            glib::idle_add_local_once(move || {
                if let Some(p) = ctx.pet.get() {
                    p.update_drive(&ctx)
                }
            });
        }
    }

    /// Vertical offset of the body bob (used by the bubble to follow the face).
    pub fn bob_offset(&self) -> f64 {
        let Some(v) = self.visual.get() else { return 0.0 };
        let a = self.anim.borrow();
        Self::bob(&a, &v)
    }

    fn bob(a: &Anim, v: &Visual) -> f64 {
        if let Some(start) = a.bounce_start {
            let e = start.elapsed().as_secs_f64() * 1000.0;
            if e < 1360.0 {
                let c = e % 340.0;
                return if c < 130.0 {
                    -9.0 * out_quad(c / 130.0)
                } else {
                    -9.0 + 9.0 * out_bounce((c - 130.0) / 210.0)
                };
            }
        }
        if v.idle_bob() {
            let t = a.epoch.elapsed().as_secs_f64() * 1000.0;
            let p = (t % 4400.0) / 2200.0;
            return if p < 1.0 { -2.0 * in_out_sine(p) } else { -2.0 + 2.0 * in_out_sine(p - 1.0) };
        }
        0.0
    }

    fn breathing(a: &Anim, v: &Visual) -> f64 {
        if !v.idle_bob() {
            return 1.0;
        }
        let t = a.epoch.elapsed().as_secs_f64() * 1000.0;
        let p = (t % 3600.0) / 1800.0;
        if p < 1.0 { 1.0 + 0.006 * in_out_sine(p) } else { 1.006 - 0.006 * in_out_sine(p - 1.0) }
    }

    fn draw(&self, ctx: &Ctx, cr: &cairo::Context, w: f64, h: f64) {
        let Some(v) = self.visual.get() else { return };
        let _ = (w, h);
        let a = self.anim.borrow();
        let s = v.scale;

        cr.save().ok();
        // Item placement: centred, 8 px above the surface bottom, scaled about the feet.
        cr.translate(150.0 * s, 340.0 * s - 8.0);
        cr.scale(s, s);
        cr.translate(-CHAR_W / 2.0, -CHAR_H);

        // Reaction scale about the character centre.
        let rs = Self::reaction_scale_now(&a);
        cr.translate(CHAR_W / 2.0, CHAR_H / 2.0);
        cr.scale(rs, rs);
        cr.translate(-CHAR_W / 2.0, -CHAR_H / 2.0);

        // Body bob + breathing (vertical only, about the feet).
        cr.save().ok();
        cr.translate(0.0, Self::bob(&a, &v));
        let breath = Self::breathing(&a, &v);
        let squish = Self::squish_now(&a);
        cr.translate(CHAR_W / 2.0, CHAR_H);
        cr.scale(1.0 + squish, breath * (1.0 - squish));
        cr.translate(-CHAR_W / 2.0, -CHAR_H);

        let expr_art = if v.walk_art() {
            let frame_ms = if v.preview_walk || v.speed <= 0.0 { 120.0 } else { (8500.0 / v.speed).round() };
            let index = ((a.walk_start.elapsed().as_secs_f64() * 1000.0 / frame_ms) as u64 % 8) as u8;
            Art::Walk(index)
        } else {
            match v.expr {
                Expr::Idle => Art::Idle,
                Expr::Blink => Art::Blink,
                Expr::Happy => Art::Happy,
                Expr::Pout => Art::Pout,
                Expr::Sleepy => Art::Sleepy,
                Expr::Curious => Art::Curious,
                Expr::Headpat => Art::Affectionate,
            }
        };
        let expr_art = Self::face_frame(ctx, &a, &v, expr_art);
        // A pose replaces the expression art when its picture exists.
        let art = match v.pose {
            Some(p) if !v.walk_art() && ctx.art.get(Art::Pose(p)).is_some() => Art::Pose(p),
            _ => expr_art,
        };
        // Art box: 216×288, horizontally centred, 4 px above the bottom.
        let box_x = (CHAR_W - ART_W) / 2.0;
        let box_y = CHAR_H - 4.0 - ART_H;
        if let Some(img) = ctx.art.get(art) {
            cr.save().ok();
            cr.translate(box_x, box_y);
            if v.walk_art() && v.dir < 0 {
                cr.translate(ART_W, 0.0);
                cr.scale(-1.0, 1.0);
            }
            let paint = |cr: &cairo::Context| {
                cr.save().ok();
                cr.translate(img.x, img.y);
                let sx = img.w / img.surface.width() as f64;
                let sy = img.h / img.surface.height() as f64;
                cr.scale(sx, sy);
                if cr.set_source_surface(&img.surface, 0.0, 0.0).is_ok() {
                    let m = cr.matrix();
                    let identity = (m.xx() - 1.0).abs() < 0.01 && (m.yy() - 1.0).abs() < 0.01;
                    cr.source().set_filter(if identity { cairo::Filter::Fast } else { cairo::Filter::Good });
                    let _ = cr.paint();
                }
                cr.restore().ok();
            };
            let k = if ctx.art.chibi() { 1.0 } else { head_boost(s) };
            // Leave room above the bigger head: shrink a little about the feet.
            let fit = 1.0 - (k - 1.0) * 0.18;
            cr.translate(ART_W / 2.0, ART_H);
            cr.scale(fit, fit);
            cr.translate(-ART_W / 2.0, -ART_H);
            paint(cr);
            // Big head when small: the head is drawn again, larger, about the
            // neck, fading out below the chin so the join doesn't show.
            if k > 1.001 {
                let neck = img.y + img.h * NECK;
                let cx = img.x + img.w / 2.0;
                cr.push_group();
                cr.translate(cx, neck);
                cr.scale(k, k);
                cr.translate(-cx, -neck);
                paint(cr);
                cr.translate(cx, neck);
                cr.scale(1.0 / k, 1.0 / k);
                cr.translate(-cx, -neck);
                let _ = cr.pop_group_to_source();
                let fade = cairo::LinearGradient::new(0.0, neck - img.h * 0.02, 0.0, neck + img.h * 0.07);
                fade.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 1.0);
                fade.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.0);
                let _ = cr.mask(&fade);
            }
            cr.restore().ok();
        }
        cr.restore().ok();

        cr.restore().ok();
    }

    /// Glyph layer: Zzz while sleepy, music notes while something plays.
    fn draw_fx(&self, cr: &cairo::Context) {
        let Some(v) = self.visual.get() else { return };
        self.draw_particles(cr, &v);
        if !v.sleep_glyphs() && !v.music {
            return;
        }
        let a = self.anim.borrow();
        let s = v.scale;
        cr.save().ok();
        cr.translate(150.0 * s, 340.0 * s - 8.0);
        cr.scale(s, s);
        cr.translate(-CHAR_W / 2.0, -CHAR_H);
        let rs = Self::reaction_scale_now(&a);
        cr.translate(CHAR_W / 2.0, CHAR_H / 2.0);
        cr.scale(rs, rs);
        cr.translate(-CHAR_W / 2.0, -CHAR_H / 2.0);
        // Floating glyphs share the character coordinates but not the bob.
        if v.sleep_glyphs() {
            const Z: [(&str, f64, f64, f64, f64); 3] =
                [("Z", 0.68, 22.0, 18.0, 0.0), ("z", 0.77, 16.0, 15.0, 700.0), ("z", 0.86, 24.0, 12.0, 1400.0)];
            let t = a.glyph_start.elapsed().as_secs_f64() * 1000.0;
            for (glyph, xf, y, size, delay) in Z {
                let (dy, opacity) = if v.reduced || !v.glyphs_animate() {
                    (0.0, 0.72)
                } else {
                    let tau = t % 3600.0;
                    if tau < delay || tau >= delay + 1800.0 {
                        (0.0, 0.0)
                    } else {
                        let p = (tau - delay) / 1800.0;
                        (-18.0 * out_sine(p), 0.78 * (1.0 - in_out_sine(p)))
                    }
                };
                self.draw_glyph(cr, glyph, CHAR_W * xf, y + dy, size, (0x98, 0x71, 0x6d), opacity, true);
            }
        }
        if v.music {
            const NOTES: [(&str, f64, f64, f64); 3] =
                [("♪", 205.0, 79.0, 0.0), ("♫", 31.0, 105.0, 500.0), ("♪", 220.0, 139.0, 950.0)];
            let t = a.glyph_start.elapsed().as_secs_f64() * 1000.0;
            for (glyph, x, y, delay) in NOTES {
                let (dy, opacity) = if !v.glyphs_animate() {
                    (0.0, 0.72)
                } else {
                    let cycle = delay + 1850.0;
                    let first = t < cycle;
                    let tau = t % cycle;
                    if tau < delay {
                        (0.0, if first { 0.72 } else { 0.8 })
                    } else if tau < delay + 850.0 {
                        let p = in_out_sine((tau - delay) / 850.0);
                        let from = if first { 0.72 } else { 0.8 };
                        (-12.0 * p, from + (0.25 - from) * p)
                    } else {
                        let p = in_out_sine((tau - delay - 850.0) / 1000.0);
                        (-12.0 - 13.0 * p, 0.25 * (1.0 - p))
                    }
                };
                self.draw_glyph(cr, glyph, x + 10.0, y + 11.0 + dy, 17.0, (0xb8, 0x75, 0x75), opacity, false);
            }
        }
        cr.restore().ok();
    }

    fn draw_particles(&self, cr: &cairo::Context, v: &Visual) {
        let particles = self.anim.borrow().particles.clone();
        if particles.is_empty() {
            return;
        }
        let s = v.scale;
        cr.save().ok();
        cr.translate(150.0 * s, 340.0 * s - 8.0);
        cr.scale(s, s);
        cr.translate(-CHAR_W / 2.0, -CHAR_H);
        for p in &particles {
            let t = p.start.elapsed().as_secs_f64() * 1000.0 - p.delay;
            if t < 0.0 || t > p.life {
                continue;
            }
            let k = t / p.life;
            let secs = t / 1000.0;
            let x = p.x + p.vx * secs;
            let y = p.y + p.vy * secs;
            cr.save().ok();
            match p.kind {
                FxKind::Heart => {
                    let sway = 5.0 * (secs * 5.0 + p.phase).sin();
                    let pop = if k < 0.18 { out_bounce(k / 0.18) } else { 1.0 };
                    let alpha = if k < 0.6 { 0.95 } else { 0.95 * (1.0 - (k - 0.6) / 0.4) };
                    cr.translate(x + sway, y);
                    cr.rotate(0.25 * (secs * 4.0 + p.phase).sin());
                    heart_path(cr, p.size * pop);
                    cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.9);
                    cr.set_line_width(2.4);
                    let _ = cr.stroke_preserve();
                    cr.set_source_rgba(0.95, 0.47, 0.58, alpha);
                    let _ = cr.fill();
                }
                FxKind::Sparkle => {
                    // Grow, twinkle, shrink.
                    let size = p.size * (k * PI).sin().max(0.0) * (0.85 + 0.15 * (secs * 18.0 + p.phase).sin());
                    cr.translate(x, y);
                    cr.rotate(p.phase * 0.3 + secs * 1.2);
                    sparkle_path(cr, size);
                    cr.set_source_rgba(1.0, 0.84, 0.42, 0.95);
                    let _ = cr.fill_preserve();
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                }
                FxKind::Anger => {
                    // Throbs a few times, then fades.
                    let pulse = 1.0 + 0.16 * (secs * 12.0).sin().max(0.0);
                    let pop = if k < 0.12 { out_bounce(k / 0.12) } else { 1.0 };
                    let alpha = if k < 0.75 { 1.0 } else { 1.0 - (k - 0.75) / 0.25 };
                    cr.translate(x, y);
                    cr.scale(pop * pulse, pop * pulse);
                    anger_path(cr, p.size);
                    cr.set_line_cap(cairo::LineCap::Round);
                    cr.set_source_rgba(1.0, 1.0, 1.0, alpha * 0.9);
                    cr.set_line_width(5.5);
                    let _ = cr.stroke_preserve();
                    cr.set_source_rgba(0.88, 0.27, 0.35, alpha);
                    cr.set_line_width(3.0);
                    let _ = cr.stroke();
                }
                FxKind::Question => {
                    let pop = if k < 0.2 { out_bounce(k / 0.2) } else { 1.0 };
                    let alpha = if k < 0.7 { 1.0 } else { 1.0 - (k - 0.7) / 0.3 };
                    let tilt = 0.18 * (secs * 6.0).sin() * (1.0 - k);
                    cr.translate(x, y);
                    cr.rotate(tilt);
                    // Even sizes only, so the layout cache stays small.
                    let px = ((p.size * pop / 2.0).round() * 2.0).max(2.0);
                    self.draw_glyph(cr, "?", 0.0, 0.0, px, (0x8a, 0x6f, 0xd0), alpha, false);
                }
            }
            cr.restore().ok();
        }
        cr.restore().ok();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(&self, cr: &cairo::Context, text: &str, cx: f64, top: f64, px: f64, rgb: (u8, u8, u8), opacity: f64, top_anchor: bool) {
        if opacity <= 0.01 {
            return;
        }
        let mut cache = self.layouts.borrow_mut();
        let key = px.round() as u32;
        let layout = match cache.iter().find(|(t, k, _)| t == text && *k == key) {
            Some((_, _, l)) => l.clone(),
            None => {
                let layout = self.fx.create_pango_layout(Some(text));
                let mut font = gtk::pango::FontDescription::from_string("Sans Bold");
                font.set_absolute_size(px * gtk::pango::SCALE as f64);
                layout.set_font_description(Some(&font));
                cache.push((text.to_string(), key, layout.clone()));
                layout
            }
        };
        let (_, logical) = layout.pixel_extents();
        let x = cx - logical.width() as f64 / 2.0;
        let y = if top_anchor { top } else { top - logical.height() as f64 / 2.0 };
        cr.save().ok();
        cr.move_to(x, y);
        cr.set_source_rgba(rgb.0 as f64 / 255.0, rgb.1 as f64 / 255.0, rgb.2 as f64 / 255.0, opacity);
        pangocairo::functions::show_layout(cr, &layout);
        cr.restore().ok();
    }

    // ---- context menu ----------------------------------------------------------------

    fn sync_menu(&self, ctx: &Rc<Ctx>, open: bool) {
        let existing = self.menu.borrow().clone();
        match (open, existing) {
            (true, None) => {
                let popover = build_menu(ctx);
                popover.set_parent(&self.canvas);
                // Open beside Momo, never on top of her: on whichever side of
                // the screen has more room. The anchor is her body, so the
                // compositor flips to the other side or slides the menu up or
                // down when it would not fit on screen.
                let (scale, centre_x, area_w) = {
                    let b = ctx.brain.borrow();
                    (b.scale, b.pet_x + b.pet_w() / 2.0, b.area_w)
                };
                let (hx, hy, hw, hh) = Self::hit_rect(scale);
                let (_, click_y) = self.menu_anchor.get();
                let room_right = area_w - centre_x;
                popover.set_position(if room_right >= centre_x { gtk::PositionType::Right } else { gtk::PositionType::Left });
                // Keep the anchor near the click height so the menu lines up
                // with where you clicked, but always on her outline.
                let y = (click_y as i32).clamp(hy, hy + hh - 1);
                popover.set_pointing_to(Some(&gdk::Rectangle::new(hx, y, hw, 1)));
                popover.set_offset(0, 0);
                let weak = Rc::downgrade(ctx);
                popover.connect_closed(move |_| {
                    let Some(ctx) = weak.upgrade() else { return };
                    ctx.act(|b| b.panels.menu = false);
                });
                self.window.set_keyboard_mode(KeyboardMode::OnDemand);
                *self.menu.borrow_mut() = Some(popover.clone());
                popover.popup();
            }
            (false, Some(popover)) => {
                self.menu.borrow_mut().take();
                self.window.set_keyboard_mode(KeyboardMode::None);
                popover.popdown();
                let p = popover.clone();
                glib::idle_add_local_once(move || p.unparent());
            }
            _ => {}
        }
    }
}

fn track_shake(d: &mut Drag, step: (f64, f64)) -> bool {
    if d.shake_fired {
        return false;
    }
    let now = Instant::now();
    let len = step.0.hypot(step.1);
    if len < 1.0 {
        return false;
    }
    let unit = (step.0 / len, step.1 / len);
    if d.last_dir.is_some_and(|(_, _, t)| now.duration_since(t).as_millis() > 1200) {
        d.last_dir = None;
    }
    let mut reversed = false;
    if len >= 16.0 {
        if let Some((ux, uy, _)) = d.last_dir {
            reversed = unit.0 * ux + unit.1 * uy < -0.35;
        }
        d.last_dir = Some((unit.0, unit.1, now));
    }
    d.samples.push((now, len, reversed));
    d.samples.retain(|(t, _, _)| now.duration_since(*t).as_millis() <= 1200);
    let distance: f64 = d.samples.iter().map(|s| s.1).sum();
    let reversals = d.samples.iter().filter(|s| s.2).count();
    let elapsed = d.samples.first().map(|s| now.duration_since(s.0).as_secs_f64() * 1000.0).unwrap_or(0.0);
    let speed = if elapsed > 0.0 { distance * 1000.0 / elapsed } else { 0.0 };
    let cooled = d.last_shake.is_none_or(|t| now.duration_since(t).as_secs() >= 10);
    if cooled && reversals >= 3 && distance >= 220.0 && elapsed <= 1200.0 && speed >= 220.0 {
        d.shake_fired = true;
        d.last_shake = Some(now);
        return true;
    }
    false
}

fn build_menu(ctx: &Rc<Ctx>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.add_css_class("momo-menu");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Right);
    popover.set_autohide(true);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.set_size_request(212, -1);

    let (points, headpats, unlocked, reduced, walking, roaming, timer_open, summary) = {
        let b = ctx.brain.borrow();
        (
            b.affinity_points,
            b.headpat_count,
            b.milestones.len(),
            b.reduced_motion(),
            b.walking,
            b.roaming_enabled(),
            b.panels.timer,
            b.daily_summary_enabled(),
        )
    };

    // Affection card.
    let card = gtk::Box::new(gtk::Orientation::Vertical, 3);
    card.add_css_class("momo-affection");
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    let heart = gtk::Label::new(Some("♡"));
    heart.set_markup("<span foreground='#cf827c' weight='bold' size='large'>♡</span>");
    let title = gtk::Label::new(None);
    title.set_markup("<b><span size='small'>Affection</span></b>");
    title.set_hexpand(true);
    title.set_xalign(0.0);
    let pts = gtk::Label::new(None);
    pts.set_markup(&format!("<b><span size='small' foreground='#805e55'>{points} pts</span></b>"));
    top.append(&heart);
    top.append(&title);
    top.append(&pts);
    card.append(&top);
    let line = gtk::Label::new(None);
    line.set_markup(&format!(
        "<span size='x-small' foreground='#806b63'>{headpats} completed headpats · {unlocked}/4 unlocked</span>"
    ));
    line.set_xalign(0.0);
    card.append(&line);
    let (prev, next) = match points {
        0..=9 => (0, 10),
        10..=24 => (10, 25),
        25..=49 => (25, 50),
        50..=99 => (50, 100),
        _ => (100, 100),
    };
    let next_text = if points >= 100 {
        "All milestones unlocked! ♡".to_string()
    } else {
        format!("Next milestone: {next} points")
    };
    let nl = gtk::Label::new(None);
    nl.set_markup(&format!("<b><span size='x-small' foreground='#684b43'>{next_text}</span></b>"));
    nl.set_xalign(0.0);
    card.append(&nl);
    let bar = gtk::ProgressBar::new();
    bar.set_fraction(if next == prev { 1.0 } else { ((points - prev) as f64 / (next - prev) as f64).clamp(0.0, 1.0) });
    card.append(&bar);
    column.append(&card);

    let item = |text: &str, enabled: bool, f: Box<dyn Fn(&Rc<Ctx>)>| {
        let b = gtk::Button::with_label(text);
        b.set_sensitive(enabled);
        if let Some(l) = b.child().and_downcast::<gtk::Label>() {
            l.set_xalign(0.0);
        }
        let weak = Rc::downgrade(ctx);
        let pop = popover.clone();
        b.connect_clicked(move |_| {
            pop.popdown();
            if let Some(ctx) = weak.upgrade() {
                f(&ctx);
            }
        });
        b
    };
    let sep = || gtk::Separator::new(gtk::Orientation::Horizontal);

    for (label, e) in [
        ("Idle", Expr::Idle),
        ("Happy", Expr::Happy),
        ("Pout", Expr::Pout),
        ("Sleepy", Expr::Sleepy),
        ("Curious", Expr::Curious),
        ("Headpat", Expr::Headpat),
    ] {
        column.append(&item(label, true, Box::new(move |ctx| ctx.act(move |b| b.menu_expression(e)))));
    }
    column.append(&sep());
    column.append(&item(
        "Settings",
        true,
        Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.settings = true))),
    ));
    column.append(&item(
        if timer_open { "Hide Timer" } else { "Timer" },
        true,
        Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.timer = !p.timer))),
    ));
    column.append(&item("Cozy Tasks", true, Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.tasks = true)))));
    column.append(&item("Alarms", true, Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.alarms = true)))));
    column.append(&item("PC Health", true, Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.system = true)))));
    column.append(&item("Quick Add Task", true, Box::new(|ctx| ctx.act(|b| b.set_panel(|p| p.quick_add = true)))));
    if summary {
        column.append(&item("Today's Rhythm", true, Box::new(|ctx| ctx.act(|b| b.daily_summary()))));
    }
    let walk_label = if reduced {
        "Walk Preview (Reduced Motion on)"
    } else if walking {
        "Stop Walk Preview"
    } else {
        "Start Walk Preview"
    };
    column.append(&item(walk_label, !reduced, Box::new(|ctx| ctx.act(|b| b.toggle_walk_preview()))));
    column.append(&sep());
    column.append(&item(
        if reduced { "Reduced Motion: On" } else { "Reduced Motion: Off" },
        true,
        Box::new(|ctx| ctx.act(|b| b.toggle_reduced_motion())),
    ));
    column.append(&item(
        if roaming { "Roaming: On" } else { "Roaming: Off" },
        true,
        Box::new(move |ctx| ctx.act(move |b| b.set_roaming(!roaming))),
    ));
    column.append(&item("Quit Momo", true, Box::new(|ctx| ctx.act(|b| b.begin_goodbye()))));

    popover.set_child(Some(&column));
    popover
}

/// A heart centred on (0, 0), about `s` wide.
fn heart_path(cr: &cairo::Context, s: f64) {
    let u = s / 1.1;
    cr.new_path();
    cr.move_to(0.0, 0.42 * u);
    cr.curve_to(-0.62 * u, 0.0, -0.5 * u, -0.62 * u, 0.0, -0.3 * u);
    cr.curve_to(0.5 * u, -0.62 * u, 0.62 * u, 0.0, 0.0, 0.42 * u);
    cr.close_path();
}

/// A four-pointed twinkle centred on (0, 0) with radius `r`.
fn sparkle_path(cr: &cairo::Context, r: f64) {
    cr.new_path();
    let i = r * 0.28;
    cr.move_to(0.0, -r);
    cr.curve_to(i * 0.3, -i, i, -i * 0.3, r, 0.0);
    cr.curve_to(i, i * 0.3, i * 0.3, i, 0.0, r);
    cr.curve_to(-i * 0.3, i, -i, i * 0.3, -r, 0.0);
    cr.curve_to(-i, -i * 0.3, -i * 0.3, -i, 0.0, -r);
    cr.close_path();
}

/// The anime anger mark (💢): four arcs, each bowing in towards the centre.
fn anger_path(cr: &cairo::Context, r: f64) {
    cr.new_path();
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let (cx, cy) = (sx * r * 0.95, sy * r * 0.95);
        let towards = f64::atan2(-sy, -sx);
        let (a0, a1) = (towards - 0.62, towards + 0.62);
        cr.new_sub_path();
        cr.arc(cx, cy, r * 0.72, a0, a1);
    }
}

/// Where the neck sits in every picture, as a fraction of its height.
const NECK: f64 = 0.43;

/// How much bigger the head is drawn at a given size, so a small Momo still
/// shows her face: normal from 100% up, 1.35× at the smallest (60%).
fn head_boost(scale: f64) -> f64 {
    let t = ((1.0 - scale) / 0.4).clamp(0.0, 1.0);
    1.0 + 0.35 * t
}

/// A number that changes with each new spoken bubble (0 = nothing to say).
fn talk_key(b: &Brain) -> u64 {
    if !b.bubble_active() || b.bubble.now_playing {
        return 0;
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.bubble.title.hash(&mut h);
    b.bubble.subtitle.hash(&mut h);
    h.finish() | 1
}

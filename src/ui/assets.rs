//! Locates bundled assets and keeps the character art pre-scaled in memory.
//!
//! The source expression PNGs are 1024×1536; decoding all of them at full
//! size would cost ~45 MB. Each image is decoded only when first needed and
//! immediately downscaled to the size it is drawn at, so the cache holds a
//! few hundred KB per pose.

use cairo::{Context, Filter, Format, ImageSurface, SurfacePattern};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

pub fn assets_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("MOMO_ASSETS") {
        candidates.push(PathBuf::from(dir));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin) = exe.parent() {
            candidates.push(bin.join("assets"));
            candidates.push(bin.join("../share/momo/assets"));
            candidates.push(bin.join("../../assets"));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
    candidates.push(PathBuf::from("/usr/share/momo/assets"));
    candidates
        .into_iter()
        .find(|p| p.join("expressions/idle.png").is_file())
        .unwrap_or_else(|| PathBuf::from("assets"))
}

/// Artwork drawn into a 216×288 box (character coordinates).
pub const ART_W: f64 = 216.0;
pub const ART_H: f64 = 288.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Art {
    Idle,
    Blink,
    Happy,
    Pout,
    Sleepy,
    Curious,
    Affectionate,
    Walk(u8),
    Pose(crate::brain::pose::Pose),
    /// Eyes half closed, between open and closed in a blink.
    BlinkHalf,
    /// Idle face talking: 0 = mouth a little open, 1 = open.
    Talk(u8),
}

impl Art {
    fn rel_path(self) -> String {
        match self {
            Art::Idle => "expressions/idle.png".into(),
            Art::Blink => "expressions/idle-blink.png".into(),
            Art::Happy => "expressions/happy.png".into(),
            Art::Pout => "expressions/pout.png".into(),
            Art::Sleepy => "expressions/sleepy.png".into(),
            Art::Curious => "expressions/curious.png".into(),
            Art::Affectionate => "expressions/affectionate.png".into(),
            Art::Walk(i) => format!("walk/frames/frame_{:02}.png", i % 8),
            Art::Pose(p) => format!("poses/{}.png", p.file()),
            Art::BlinkHalf => "expressions/blink-half.png".into(),
            Art::Talk(i) => format!("expressions/talk-{}.png", i % 2 + 1),
        }
    }

    /// Pictures that may be missing; Momo falls back to other art.
    fn optional(self) -> bool {
        matches!(self, Art::Pose(_) | Art::BlinkHalf | Art::Talk(_))
    }
}

/// A pre-scaled image plus the rectangle it occupies inside the art box.
pub struct Scaled {
    pub surface: ImageSurface,
    /// Offset and size in art-box units (216×288 space).
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct ArtCache {
    dir: PathBuf,
    /// Device pixels per art-box unit the cache was built for.
    density: RefCell<f64>,
    images: RefCell<HashMap<Art, Option<std::rc::Rc<Scaled>>>>,
    chibi: std::cell::OnceCell<bool>,
}

impl ArtCache {
    pub fn new(dir: &Path) -> Self {
        ArtCache { dir: dir.to_path_buf(), density: RefCell::new(0.0), images: RefCell::new(HashMap::new()), chibi: std::cell::OnceCell::new() }
    }


    /// Drops cached images when the on-screen density changes (scale/HiDPI).
    pub fn set_density(&self, density: f64) {
        let density = (density * 100.0).round() / 100.0;
        if (*self.density.borrow() - density).abs() > 0.001 {
            *self.density.borrow_mut() = density;
            self.images.borrow_mut().clear();
        }
    }

    /// Releases walk frames when not walking; they are cheap to rebuild.
    pub fn drop_walk_frames(&self) {
        self.images.borrow_mut().retain(|k, _| !matches!(k, Art::Walk(_)));
    }

    pub fn get(&self, art: Art) -> Option<std::rc::Rc<Scaled>> {
        if let Some(entry) = self.images.borrow().get(&art) {
            return entry.clone();
        }
        // Optional pictures: a missing one is not an error.
        if art.optional() && self.path(art).is_none() {
            self.images.borrow_mut().insert(art, None);
            return None;
        }
        let loaded = self.load(art).map(std::rc::Rc::new);
        if loaded.is_none() {
            eprintln!("momo: could not load {}", self.dir.join(art.rel_path()).display());
        }
        self.images.borrow_mut().insert(art, loaded.clone());
        loaded
    }

    /// The chibi art set (assets/chibi/) wins over the regular art, file by
    /// file; a closed-eyes blink-closed.png wins over idle-blink.png.
    fn path(&self, art: Art) -> Option<PathBuf> {
        let mut rels = vec![art.rel_path()];
        if art == Art::Blink {
            rels.insert(0, "expressions/blink-closed.png".into());
        }
        for rel in &rels {
            let chibi = self.dir.join("chibi").join(rel);
            if chibi.is_file() {
                return Some(chibi);
            }
        }
        rels.iter().map(|r| self.dir.join(r)).find(|p| p.is_file())
    }

    /// True when the chibi art set is installed (then no big-head trick).
    pub fn chibi(&self) -> bool {
        *self.chibi.get_or_init(|| self.dir.join("chibi/expressions/idle.png").is_file())
    }

    fn load(&self, art: Art) -> Option<Scaled> {
        let density = (*self.density.borrow()).max(0.25);
        let mut file = File::open(self.path(art)?).ok()?;
        let source = ImageSurface::create_from_png(&mut file).ok()?;
        let (sw, sh) = (source.width() as f64, source.height() as f64);
        if sw <= 0.0 || sh <= 0.0 {
            return None;
        }
        // PreserveAspectFit, bottom + horizontally centred inside the art box.
        let fit = (ART_W / sw).min(ART_H / sh);
        let (w, h) = (sw * fit, sh * fit);
        let (pw, ph) = ((w * density).ceil().max(1.0), (h * density).ceil().max(1.0));
        let target = ImageSurface::create(Format::ARgb32, pw as i32, ph as i32).ok()?;
        {
            let cr = Context::new(&target).ok()?;
            cr.scale(pw / sw, ph / sh);
            let pattern = SurfacePattern::create(&source);
            pattern.set_filter(Filter::Best);
            cr.set_source(&pattern).ok()?;
            cr.paint().ok()?;
        }
        target.flush();
        Some(Scaled { surface: target, x: (ART_W - w) / 2.0, y: ART_H - h, w, h })
    }
}

//! Read-only MPRIS "now playing" watcher on the session bus.
//!
//! Entirely signal driven: player appear/disappear and PropertiesChanged
//! trigger a debounced refresh, so a quiet desktop costs nothing. Selection
//! is sticky while the chosen player keeps playing, as in the QML version.

use gtk::gio;
use gtk::glib;
use gtk::glib::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const PREFIX: &str = "org.mpris.MediaPlayer2.";

#[derive(Clone, Debug, Default)]
struct PlayerInfo {
    bus: String,
    playing: bool,
    title: String,
    artist: String,
}

struct Shared {
    conn: gio::DBusConnection,
    callback: Box<dyn Fn(bool, String, String)>,
    active: RefCell<Option<String>>,
    pending: RefCell<Option<glib::SourceId>>,
    generation: Cell<u64>,
    last: RefCell<(bool, String, String)>,
    alive: Cell<bool>,
}

pub struct Mpris {
    shared: Rc<Shared>,
    _subs: Vec<gio::SignalSubscription>,
}

impl Drop for Mpris {
    fn drop(&mut self) {
        self.shared.alive.set(false);
        if let Some(id) = self.shared.pending.borrow_mut().take() {
            id.remove();
        }
    }
}

fn useful_title(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    !t.is_empty() && t != "unknown track" && t != "no title"
}

fn parse_player(bus: &str, reply: &glib::Variant) -> PlayerInfo {
    let mut info = PlayerInfo { bus: bus.to_string(), ..Default::default() };
    let Some(props) = reply.try_child_value(0) else { return info };
    let dict = glib::VariantDict::new(Some(&props));
    if let Some(status) = dict.lookup_value("PlaybackStatus", None).and_then(|v| v.str().map(str::to_owned)) {
        info.playing = status == "Playing";
    }
    if let Some(meta) = dict.lookup_value("Metadata", None) {
        let meta = glib::VariantDict::new(Some(&meta));
        if let Some(title) = meta.lookup_value("xesam:title", None).and_then(|v| v.str().map(str::to_owned)) {
            info.title = title.trim().to_string();
        }
        if let Some(artists) = meta.lookup_value("xesam:artist", None) {
            let names: Vec<String> = if artists.is_container() {
                artists.iter().filter_map(|a| a.str().map(|s| s.trim().to_string())).collect()
            } else {
                artists.str().map(|s| vec![s.trim().to_string()]).unwrap_or_default()
            };
            info.artist = names.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        }
    }
    info
}

impl Mpris {
    pub fn start(callback: impl Fn(bool, String, String) + 'static) -> Option<Mpris> {
        let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let shared = Rc::new(Shared {
            conn: conn.clone(),
            callback: Box::new(callback),
            active: RefCell::new(None),
            pending: RefCell::new(None),
            generation: Cell::new(0),
            last: RefCell::new((false, String::new(), String::new())),
            alive: Cell::new(true),
        });
        let mut subs = Vec::new();
        let weak = Rc::downgrade(&shared);
        subs.push(conn.subscribe_to_signal(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            Some("/org/freedesktop/DBus"),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                let relevant = signal
                    .parameters
                    .try_child_value(0)
                    .and_then(|v| v.str().map(|s| s.starts_with(PREFIX)))
                    .unwrap_or(false);
                if relevant {
                    if let Some(shared) = weak.upgrade() {
                        schedule(&shared);
                    }
                }
            },
        ));
        let weak = Rc::downgrade(&shared);
        subs.push(conn.subscribe_to_signal(
            None,
            Some("org.freedesktop.DBus.Properties"),
            Some("PropertiesChanged"),
            Some("/org/mpris/MediaPlayer2"),
            None,
            gio::DBusSignalFlags::NONE,
            move |_| {
                if let Some(shared) = weak.upgrade() {
                    schedule(&shared);
                }
            },
        ));
        schedule(&shared);
        Some(Mpris { shared, _subs: subs })
    }
}

/// Coalesce bursts of MPRIS notifications into one refresh.
fn schedule(shared: &Rc<Shared>) {
    if shared.pending.borrow().is_some() || !shared.alive.get() {
        return;
    }
    let weak = Rc::downgrade(shared);
    let id = glib::timeout_add_local_once(Duration::from_millis(150), move || {
        if let Some(shared) = weak.upgrade() {
            shared.pending.borrow_mut().take();
            refresh(&shared);
        }
    });
    *shared.pending.borrow_mut() = Some(id);
}

fn refresh(shared: &Rc<Shared>) {
    let generation = shared.generation.get() + 1;
    shared.generation.set(generation);
    let weak = Rc::downgrade(shared);
    shared.conn.call(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "ListNames",
        None,
        Some(glib::VariantTy::new("(as)").unwrap()),
        gio::DBusCallFlags::NONE,
        2000,
        gio::Cancellable::NONE,
        move |result| {
            let Some(shared) = weak.upgrade() else { return };
            let Ok(reply) = result else { return };
            let names: Vec<String> = reply
                .try_child_value(0)
                .map(|arr| arr.iter().filter_map(|v| v.str().map(str::to_owned)).collect())
                .unwrap_or_default();
            let players: Vec<String> = names.into_iter().filter(|n| n.starts_with(PREFIX)).collect();
            if players.is_empty() {
                publish(&shared, generation, Vec::new());
                return;
            }
            let collected = Rc::new(RefCell::new(Vec::<PlayerInfo>::new()));
            let remaining = Rc::new(Cell::new(players.len()));
            for bus in players {
                let (weak, collected, remaining) = (Rc::downgrade(&shared), collected.clone(), remaining.clone());
                let bus_name = bus.clone();
                shared.conn.call(
                    Some(&bus),
                    "/org/mpris/MediaPlayer2",
                    "org.freedesktop.DBus.Properties",
                    "GetAll",
                    Some(&("org.mpris.MediaPlayer2.Player",).to_variant()),
                    None,
                    gio::DBusCallFlags::NONE,
                    2000,
                    gio::Cancellable::NONE,
                    move |result| {
                        if let Ok(reply) = result {
                            collected.borrow_mut().push(parse_player(&bus_name, &reply));
                        }
                        remaining.set(remaining.get() - 1);
                        if remaining.get() == 0 {
                            if let Some(shared) = weak.upgrade() {
                                let players = std::mem::take(&mut *collected.borrow_mut());
                                publish(&shared, generation, players);
                            }
                        }
                    },
                );
            }
        },
    );
}

fn publish(shared: &Rc<Shared>, generation: u64, mut players: Vec<PlayerInfo>) {
    if generation != shared.generation.get() || !shared.alive.get() {
        return;
    }
    players.retain(|p| p.playing);
    players.sort_by(|a, b| {
        (a.title.to_lowercase(), a.artist.to_lowercase(), &a.bus)
            .cmp(&(b.title.to_lowercase(), b.artist.to_lowercase(), &b.bus))
    });
    let current = shared.active.borrow().clone();
    let selected = current
        .and_then(|bus| players.iter().find(|p| p.bus == bus).cloned())
        .or_else(|| players.iter().find(|p| useful_title(&p.title)).cloned());
    *shared.active.borrow_mut() = selected.as_ref().map(|p| p.bus.clone());
    let snapshot = match selected {
        Some(p) => (true, if useful_title(&p.title) { p.title } else { String::new() }, p.artist),
        None => (false, String::new(), String::new()),
    };
    if *shared.last.borrow() != snapshot {
        *shared.last.borrow_mut() = snapshot.clone();
        (shared.callback)(snapshot.0, snapshot.1, snapshot.2);
    }
}

//! Battery level via UPower's DisplayDevice on the system bus.
//!
//! Signal driven: UPower emits PropertiesChanged when the level or state
//! changes, so there is no polling. Machines without a battery are ignored.

use gtk::gio;
use gtk::glib;
use gtk::glib::prelude::*;
use std::rc::Rc;

const PATH: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const IFACE: &str = "org.freedesktop.UPower.Device";

pub struct Battery {
    _sub: gio::SignalSubscription,
    _shared: Rc<Shared>,
}

struct Shared {
    conn: gio::DBusConnection,
    callback: Box<dyn Fn(f64, bool)>,
}

impl Battery {
    /// Calls `cb(percent, discharging)` now and whenever UPower reports a change.
    pub fn start(cb: impl Fn(f64, bool) + 'static) -> Option<Battery> {
        let conn = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).ok()?;
        let shared = Rc::new(Shared { conn: conn.clone(), callback: Box::new(cb) });
        let weak = Rc::downgrade(&shared);
        let sub = conn.subscribe_to_signal(
            Some("org.freedesktop.UPower"),
            Some("org.freedesktop.DBus.Properties"),
            Some("PropertiesChanged"),
            Some(PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |_| {
                if let Some(shared) = weak.upgrade() {
                    refresh(&shared);
                }
            },
        );
        refresh(&shared);
        Some(Battery { _sub: sub, _shared: shared })
    }
}

fn refresh(shared: &Rc<Shared>) {
    let weak = Rc::downgrade(shared);
    shared.conn.call(
        Some("org.freedesktop.UPower"),
        PATH,
        "org.freedesktop.DBus.Properties",
        "GetAll",
        Some(&(IFACE,).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        2000,
        gio::Cancellable::NONE,
        move |result| {
            let (Some(shared), Ok(reply)) = (weak.upgrade(), result) else { return };
            let Some(props) = reply.try_child_value(0) else { return };
            let dict = glib::VariantDict::new(Some(&props));
            let present = dict.lookup::<bool>("IsPresent").ok().flatten().unwrap_or(false);
            // Type 2 is a battery; UPS (3) also counts as a power source.
            let kind = dict.lookup::<u32>("Type").ok().flatten().unwrap_or(0);
            if !present || !(kind == 2 || kind == 3) {
                return;
            }
            let percent = dict.lookup::<f64>("Percentage").ok().flatten().unwrap_or(100.0);
            // State 2 = discharging, 6 = pending discharge.
            let state = dict.lookup::<u32>("State").ok().flatten().unwrap_or(0);
            (shared.callback)(percent, matches!(state, 2 | 6));
        },
    );
}

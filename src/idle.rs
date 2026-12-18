//! "Are you at the keyboard?" via the Wayland ext-idle-notify-v1 protocol.
//!
//! The compositor tells us when the seat has been idle for the timeout and
//! when input resumes, so this costs nothing while you work. Idle inhibitors
//! (a playing video, for example) are respected by the compositor.

use gtk::glib;
use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::rc::Rc;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1, ext_idle_notifier_v1};

#[derive(Default)]
struct State {
    events: Vec<bool>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, ()> for State {
    fn event(_: &mut Self, _: &ext_idle_notifier_v1::ExtIdleNotifierV1, _: ext_idle_notifier_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.events.push(true),
            ext_idle_notification_v1::Event::Resumed => state.events.push(false),
            _ => {}
        }
    }
}

pub struct Idle {
    source: Option<glib::SourceId>,
    notification: ext_idle_notification_v1::ExtIdleNotificationV1,
    conn: Connection,
    pub timeout_ms: u32,
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.notification.destroy();
        let _ = self.conn.flush();
        if let Some(id) = self.source.take() {
            id.remove();
        }
    }
}

impl Idle {
    /// Calls `cb(true)` after `timeout_ms` without input, `cb(false)` on return.
    pub fn start(timeout_ms: u32, cb: impl Fn(bool) + 'static) -> Option<Idle> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue): (_, EventQueue<State>) = registry_queue_init(&conn).ok()?;
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
        let notifier: ext_idle_notifier_v1::ExtIdleNotifierV1 = globals.bind(&qh, 1..=1, ()).ok()?;
        let notification = notifier.get_idle_notification(timeout_ms, &seat, &qh, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).ok()?;

        let fd = conn.backend().poll_fd().as_raw_fd();
        let queue = Rc::new(RefCell::new(queue));
        let state = Rc::new(RefCell::new(state));
        let conn2 = conn.clone();
        let source = glib_unix::unix_fd_add_local(fd, glib::IOCondition::IN, move |_, cond| {
            if cond.intersects(glib::IOCondition::HUP | glib::IOCondition::ERR) {
                return glib::ControlFlow::Break;
            }
            let mut queue = queue.borrow_mut();
            if let Some(guard) = queue.prepare_read() {
                if guard.read().is_err() {
                    return glib::ControlFlow::Break;
                }
            }
            let mut st = state.borrow_mut();
            if queue.dispatch_pending(&mut st).is_err() {
                return glib::ControlFlow::Break;
            }
            let _ = conn2.flush();
            for idle in st.events.drain(..) {
                cb(idle);
            }
            glib::ControlFlow::Continue
        });
        Some(Idle { source: Some(source), notification, conn, timeout_ms })
    }
}

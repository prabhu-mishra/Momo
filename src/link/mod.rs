//! Momo Link: an encrypted WebSocket server for the Momo Link phone and
//! tablet app.
//!
//! * TLS 1.3 with a self-signed certificate; the app pins its SHA-256
//!   fingerprint (it comes in the pairing QR), so there is no CA involved.
//! * A device joins once with a one-time pairing code (valid 5 minutes) and
//!   gets a random 256-bit token. Momo keeps only the token's hash.
//! * One acceptor thread plus one thread per device. Each device thread
//!   sleeps in `polling` until the socket or Momo has something, with a 30 s
//!   ping, so an idle link costs no CPU.
//!
//! The brain never touches sockets: device events arrive on an
//! `async_channel` and outgoing JSON goes through `Server::send`.

use polling::{Event as PollEvent, Events, Poller};
use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

pub const PORT: u16 = 47800;
const PING_EVERY: Duration = Duration::from_secs(30);
const DEAD_AFTER: Duration = Duration::from_secs(80);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CONNECTIONS: usize = 16;
const MAX_MESSAGE: usize = 64 * 1024;
const MAX_FAILURES: u32 = 5;
const FAILURE_WINDOW: Duration = Duration::from_secs(10 * 60);

/// What the server tells the main loop.
#[derive(Debug)]
pub enum Event {
    Paired { id: String, name: String, kind: String, token_hash: String },
    Connected(String),
    Disconnected(String),
    Message(String, Value),
}

// ---- identity -----------------------------------------------------------------------------

pub struct Identity {
    cert: Vec<u8>,
    key: Vec<u8>,
    pub fingerprint: String,
}

/// Loads `cert.der` / `key.der` from `dir`, creating them (mode 0600) on first use.
pub fn load_or_create_identity(dir: &Path) -> io::Result<Identity> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    let cert_path = dir.join("cert.der");
    let key_path = dir.join("key.der");
    let (cert, key) = match (std::fs::read(&cert_path), std::fs::read(&key_path)) {
        (Ok(c), Ok(k)) if !c.is_empty() && !k.is_empty() => (c, k),
        _ => {
            let generated = rcgen::generate_simple_self_signed(vec!["momo.local".to_string()])
                .map_err(|e| io::Error::other(e.to_string()))?;
            let cert = generated.cert.der().to_vec();
            let key = generated.signing_key.serialize_der();
            std::fs::create_dir_all(dir)?;
            write_private(&cert_path, &cert)?;
            write_private(&key_path, &key)?;
            (cert, key)
        }
    };
    let fingerprint = hex(digest::digest(&digest::SHA256, &cert).as_ref());
    Ok(Identity { cert, key, fingerprint })
}

fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(data)
}

/// Where the identity lives: `link/` next to settings.ini.
pub fn identity_dir(settings_path: &Path) -> PathBuf {
    settings_path.parent().map_or_else(|| PathBuf::from("link"), |p| p.join("link"))
}

// ---- small helpers ------------------------------------------------------------------------

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    SystemRandom::new().fill(&mut buf).expect("system random");
    hex(&buf)
}

/// A pairing code that is easy to read aloud: 8 characters, no 0/O/1/I.
pub fn pairing_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut buf = [0u8; 8];
    SystemRandom::new().fill(&mut buf).expect("system random");
    buf.iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect()
}

pub fn hash_token(token: &str) -> String {
    hex(digest::digest(&digest::SHA256, token.as_bytes()).as_ref())
}

pub fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "PC".into())
}

/// This PC's IPv4 addresses a phone can reach: Wi-Fi/Ethernet first, then
/// Tailscale (works away from home). Virtual bridges are skipped.
pub fn local_addresses() -> Vec<String> {
    let Ok(out) = std::process::Command::new("ip").args(["-j", "-4", "addr", "show", "scope", "global", "up"]).output() else {
        return Vec::new();
    };
    let list: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let mut lan = Vec::new();
    let mut tail = Vec::new();
    for iface in list {
        let name = iface["ifname"].as_str().unwrap_or("");
        if ["docker", "br-", "virbr", "veth", "vmnet", "vboxnet", "lxc"].iter().any(|p| name.starts_with(p)) {
            continue;
        }
        for addr in iface["addr_info"].as_array().into_iter().flatten() {
            if let Some(ip) = addr["local"].as_str() {
                if name.starts_with("tailscale") || ip.starts_with("100.") {
                    tail.push(ip.to_string());
                } else {
                    lan.push(ip.to_string());
                }
            }
        }
    }
    lan.extend(tail);
    lan
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b',' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The link the app reads from the QR code.
pub fn pairing_uri(addresses: &[String], port: u16, fingerprint: &str, code: &str, name: &str) -> String {
    format!(
        "momo://pair?v=1&h={}&p={port}&fp={fingerprint}&c={code}&n={}",
        url_encode(&addresses.join(",")),
        url_encode(name)
    )
}

/// QR modules as rows of booleans (true = dark), with a 2-module quiet zone.
pub fn qr_matrix(text: &str) -> Vec<Vec<bool>> {
    let Ok(code) = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::M) else { return Vec::new() };
    let width = code.width();
    let colors = code.to_colors();
    let quiet = 2;
    let size = width + 2 * quiet;
    (0..size)
        .map(|y| {
            (0..size)
                .map(|x| {
                    x >= quiet
                        && y >= quiet
                        && x < width + quiet
                        && y < width + quiet
                        && colors[(y - quiet) * width + (x - quiet)] == qrcode::Color::Dark
                })
                .collect()
        })
        .collect()
}

/// The QR drawn with half blocks for a terminal (dark modules as spaces on
/// a light background, so it scans on dark terminal themes too).
pub fn qr_terminal(text: &str) -> String {
    let m = qr_matrix(text);
    let mut out = String::new();
    for pair in m.chunks(2) {
        for x in 0..pair[0].len() {
            let top = pair[0][x];
            let bottom = pair.get(1).is_some_and(|r| r[x]);
            out.push(match (top, bottom) {
                (false, false) => '█',
                (true, false) => '▄',
                (false, true) => '▀',
                (true, true) => ' ',
            });
        }
        out.push('\n');
    }
    out
}

// ---- server -------------------------------------------------------------------------------

struct Conn {
    generation: u64,
    out: mpsc::Sender<String>,
    poller: Arc<Poller>,
}

#[derive(Default)]
struct Shared {
    /// token hash -> device id
    auth: Mutex<HashMap<String, String>>,
    /// one-time pairing code and when it stops working
    pairing: Mutex<Option<(String, Instant)>>,
    conns: Mutex<HashMap<String, Conn>>,
    failures: Mutex<HashMap<IpAddr, (u32, Instant)>>,
    active: AtomicUsize,
    generation: AtomicUsize,
    stop: AtomicBool,
}

impl Shared {
    fn limited(&self, ip: IpAddr) -> bool {
        let mut f = self.failures.lock().unwrap();
        f.retain(|_, (_, at)| at.elapsed() < FAILURE_WINDOW);
        f.get(&ip).is_some_and(|(n, _)| *n >= MAX_FAILURES)
    }
    fn failed(&self, ip: IpAddr) {
        let mut f = self.failures.lock().unwrap();
        let e = f.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
    }
    fn succeeded(&self, ip: IpAddr) {
        self.failures.lock().unwrap().remove(&ip);
    }
    /// Uses up the pairing code if it matches and hasn't expired.
    fn take_pairing(&self, code: &str) -> bool {
        let mut p = self.pairing.lock().unwrap();
        let ok = p.as_ref().is_some_and(|(c, until)| {
            Instant::now() < *until && constant_eq(c.as_bytes(), code.trim().to_ascii_uppercase().as_bytes())
        });
        if ok {
            *p = None;
        }
        ok
    }
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub struct Server {
    shared: Arc<Shared>,
    pub port: u16,
    pub fingerprint: String,
}

impl Server {
    pub fn start(port: u16, identity: &Identity, events: async_channel::Sender<Event>) -> io::Result<Server> {
        // ring is deprecated in rustls only for lacking post-quantum key
        // exchange; with a pinned certificate on a private link it's fine, and
        // aws-lc-rs would add ~2 MB to the binary.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| io::Error::other(e.to_string()))?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(identity.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(identity.key.clone())),
            )
            .map_err(|e| io::Error::other(e.to_string()))?;
        let config = Arc::new(config);
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared::default());
        {
            let shared = shared.clone();
            std::thread::Builder::new().name("momo-link".into()).spawn(move || {
                for stream in listener.incoming() {
                    if shared.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let Ok(peer) = stream.peer_addr() else { continue };
                    if shared.active.load(Ordering::SeqCst) >= MAX_CONNECTIONS || shared.limited(peer.ip()) {
                        let _ = stream.shutdown(Shutdown::Both);
                        continue;
                    }
                    shared.active.fetch_add(1, Ordering::SeqCst);
                    let (shared, config, events) = (shared.clone(), config.clone(), events.clone());
                    let _ = std::thread::Builder::new().name("momo-link-dev".into()).spawn(move || {
                        serve(stream, peer.ip(), &shared, config, &events);
                        shared.active.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            })?;
        }
        Ok(Server { shared, port, fingerprint: identity.fingerprint.clone() })
    }

    /// The paired devices (token hash -> id). Connections of devices that are
    /// no longer listed are closed.
    pub fn set_devices(&self, devices: HashMap<String, String>) {
        let ids: Vec<String> = devices.values().cloned().collect();
        *self.shared.auth.lock().unwrap() = devices;
        let mut conns = self.shared.conns.lock().unwrap();
        conns.retain(|id, c| {
            let keep = ids.contains(id);
            if !keep {
                let _ = c.poller.notify(); // the thread sees its channel closed
            }
            keep
        });
    }

    pub fn set_pairing(&self, code: Option<(String, Duration)>) {
        *self.shared.pairing.lock().unwrap() = code.map(|(c, left)| (c, Instant::now() + left));
    }

    pub fn send(&self, id: &str, text: String) {
        if let Some(c) = self.shared.conns.lock().unwrap().get(id) {
            if c.out.send(text).is_ok() {
                let _ = c.poller.notify();
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // Wake the blocking accept() so the thread sees the stop flag.
        let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port).into(), Duration::from_millis(200));
        let mut conns = self.shared.conns.lock().unwrap();
        for (_, c) in conns.drain() {
            let _ = c.poller.notify();
        }
    }
}

type Tls = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;

fn send_json(ws: &mut WebSocket<Tls>, value: Value) -> tungstenite::Result<()> {
    ws.send(Message::text(value.to_string()))
}

/// Reads the first message: `hello` with a token, or `pair` with a code.
/// Returns the device id.
fn authenticate(ws: &mut WebSocket<Tls>, ip: IpAddr, shared: &Shared, events: &async_channel::Sender<Event>) -> Option<String> {
    let first = match ws.read() {
        Ok(Message::Text(t)) => serde_json::from_str::<Value>(t.as_str()).ok()?,
        _ => return None,
    };
    let pc = hostname();
    match first["type"].as_str() {
        Some("hello") => {
            let token = first["token"].as_str().unwrap_or("");
            let id = shared.auth.lock().unwrap().get(&hash_token(token)).cloned();
            match id {
                Some(id) => {
                    shared.succeeded(ip);
                    send_json(ws, json!({ "type": "welcome", "deviceId": id, "pc": pc })).ok()?;
                    Some(id)
                }
                None => {
                    shared.failed(ip);
                    let _ = send_json(ws, json!({ "type": "error", "reason": "unknown-device" }));
                    None
                }
            }
        }
        Some("pair") => {
            if !shared.take_pairing(first["code"].as_str().unwrap_or("")) {
                shared.failed(ip);
                let _ = send_json(ws, json!({ "type": "error", "reason": "bad-code" }));
                return None;
            }
            shared.succeeded(ip);
            let id = random_hex(6);
            let token = random_hex(32);
            let token_hash = hash_token(&token);
            let clean = |v: &Value, max: usize, fallback: &str| -> String {
                let s: String = v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect();
                if s.trim().is_empty() { fallback.to_string() } else { s.trim().to_string() }
            };
            let name = clean(&first["name"], 40, "Phone");
            let kind = if first["kind"].as_str() == Some("tablet") { "tablet" } else { "phone" }.to_string();
            shared.auth.lock().unwrap().insert(token_hash.clone(), id.clone());
            events.send_blocking(Event::Paired { id: id.clone(), name, kind, token_hash }).ok()?;
            send_json(ws, json!({ "type": "paired", "deviceId": id, "token": token, "pc": pc })).ok()?;
            Some(id)
        }
        _ => None,
    }
}

fn serve(stream: TcpStream, ip: IpAddr, shared: &Shared, config: Arc<rustls::ServerConfig>, events: &async_channel::Sender<Event>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT));
    let Ok(conn) = rustls::ServerConnection::new(config) else { return };
    let tls = rustls::StreamOwned::new(conn, stream);
    let ws_config = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
    let mut ws = match tungstenite::accept_with_config(tls, Some(ws_config)) {
        Ok(ws) => ws,
        Err(_) => {
            shared.failed(ip);
            return;
        }
    };
    let Some(id) = authenticate(&mut ws, ip, shared, events) else {
        let _ = ws.close(None);
        let _ = ws.flush();
        return;
    };

    let Ok(poller) = Poller::new().map(Arc::new) else { return };
    let (out_tx, out_rx) = mpsc::channel::<String>();
    let generation = shared.generation.fetch_add(1, Ordering::SeqCst) as u64;
    if let Some(old) = shared.conns.lock().unwrap().insert(id.clone(), Conn { generation, out: out_tx, poller: poller.clone() }) {
        let _ = old.poller.notify(); // a newer connection from the same device wins
    }
    let _ = events.send_blocking(Event::Connected(id.clone()));

    let _ = ws.get_ref().sock.set_nonblocking(true);
    // SAFETY: the socket outlives its registration; it is deleted below before drop.
    if unsafe { poller.add(&ws.get_ref().sock, PollEvent::readable(0)) }.is_err() {
        return;
    }
    let mut poll_events = Events::new();
    let mut last_rx = Instant::now();
    let mut last_ping = Instant::now();
    let mut want_write = false;
    'session: loop {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        let interest = if want_write { PollEvent::all(0) } else { PollEvent::readable(0) };
        if poller.modify(&ws.get_ref().sock, interest).is_err() {
            break;
        }
        poll_events.clear();
        let wait = PING_EVERY.saturating_sub(last_ping.elapsed()).max(Duration::from_millis(50));
        if poller.wait(&mut poll_events, Some(wait)).is_err() {
            break;
        }

        // Outgoing: JSON queued by Momo. A closed channel means "go away".
        loop {
            match out_rx.try_recv() {
                Ok(text) => {
                    if let Err(e) = ws.write(Message::text(text)) {
                        if !would_block(&e) {
                            break 'session;
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break 'session,
            }
        }
        if last_ping.elapsed() >= PING_EVERY {
            if last_rx.elapsed() >= DEAD_AFTER {
                break;
            }
            let _ = ws.write(Message::Ping(Vec::new().into()));
            last_ping = Instant::now();
        }

        // Incoming: read every complete frame available right now.
        loop {
            match ws.read() {
                Ok(Message::Text(t)) => {
                    last_rx = Instant::now();
                    if let Ok(v) = serde_json::from_str::<Value>(t.as_str()) {
                        if v["type"].as_str() != Some("ping") && events.send_blocking(Event::Message(id.clone(), v)).is_err() {
                            break 'session;
                        }
                    }
                }
                Ok(Message::Close(_)) => break 'session,
                Ok(_) => last_rx = Instant::now(), // ping / pong / binary
                Err(e) if would_block(&e) => break,
                Err(_) => break 'session,
            }
        }

        want_write = match ws.flush() {
            Ok(()) => false,
            Err(e) if would_block(&e) => true,
            Err(_) => break,
        };
    }

    let _ = poller.delete(&ws.get_ref().sock);
    let _ = ws.get_ref().sock.set_nonblocking(false);
    let _ = ws.close(None);
    let _ = ws.flush();
    let mut conns = shared.conns.lock().unwrap();
    let mine = conns.get(&id).is_some_and(|c| c.generation == generation);
    if mine {
        conns.remove(&id);
    }
    drop(conns);
    if mine {
        let _ = events.send_blocking(Event::Disconnected(id));
    }
}

fn would_block(e: &tungstenite::Error) -> bool {
    matches!(e, tungstenite::Error::Io(io) if io.kind() == ErrorKind::WouldBlock)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_tokens_and_uris() {
        let code = pairing_code();
        assert_eq!(code.len(), 8);
        assert!(code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert!(!code.contains('0') && !code.contains('O') && !code.contains('I') && !code.contains('1'));
        assert_eq!(random_hex(32).len(), 64);
        assert_ne!(random_hex(8), random_hex(8));
        assert_eq!(hash_token("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let uri = pairing_uri(&["192.168.1.5".into(), "100.64.0.2".into()], 47800, "ff", "ABCD2345", "my pc");
        assert_eq!(uri, "momo://pair?v=1&h=192.168.1.5,100.64.0.2&p=47800&fp=ff&c=ABCD2345&n=my%20pc");
        let m = qr_matrix(&uri);
        assert!(m.len() > 25 && m.iter().all(|r| r.len() == m.len()));
        assert!(qr_terminal(&uri).lines().count() >= m.len() / 2);
    }

    #[test]
    fn pairing_code_is_one_time_and_expires() {
        let s = Shared::default();
        *s.pairing.lock().unwrap() = Some(("ABCD2345".into(), Instant::now() + Duration::from_secs(60)));
        assert!(!s.take_pairing("WRONG123"));
        assert!(s.take_pairing("abcd2345"), "case-insensitive");
        assert!(!s.take_pairing("ABCD2345"), "used up");
        *s.pairing.lock().unwrap() = Some(("ABCD2345".into(), Instant::now() - Duration::from_secs(1)));
        assert!(!s.take_pairing("ABCD2345"), "expired");
    }

    #[test]
    fn failed_attempts_are_rate_limited() {
        let s = Shared::default();
        let ip: IpAddr = [10, 0, 0, 9].into();
        for _ in 0..MAX_FAILURES - 1 {
            s.failed(ip);
        }
        assert!(!s.limited(ip));
        s.failed(ip);
        assert!(s.limited(ip));
        s.succeeded(ip);
        assert!(!s.limited(ip));
    }
}

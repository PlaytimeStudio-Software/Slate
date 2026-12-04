//! Live sessions on the local network: one writer hosts, the others join with the host's address and code.
//!
//! The host runs a small HTTP server with four routes, the same ones Forge3D's Live Session uses, so the
//! Huddle relay can carry them later: `POST /live/join`, `GET /live/events` (a stream of server-sent
//! events), `POST /live/send` and `POST /live/leave`. The host's copy of the script is the master: every
//! change goes through it, in one order, and comes back to everyone.

use crate::editor::{Editor, Pos};
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use eframe::egui;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use serde::{Deserialize, Serialize};
use slate_core::sync::{self, Change};
use slate_core::Script;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PORT: u16 = 7448;
const APP: &str = "slate";
const ID_SPACE: u32 = 1_000_000;
const KEEP_MESSAGES: usize = 4000;
const MAX_BODY: usize = 64 * 1024 * 1024;
const AWAY: Duration = Duration::from_secs(120);
const KEEP_ALIVE: Duration = Duration::from_secs(15);
const PRESENCE_EVERY: Duration = Duration::from_millis(100);
const FREE_TRIES: u32 = 5;
const NAME_LENGTH: usize = 40;
const CHAT_LENGTH: usize = 2000;
/// How long a co-writer's name stays beside their caret after it moves.
pub const NAME_SHOWN: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub color: usize,
    pub host: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub block: u32,
    pub offset: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Message {
    /// `from` and `seq` let a guest recognize its own changes when the host sends them back.
    Change { change: Change, from: String, seq: u64 },
    /// The host's answer to a change that no longer applied, such as an edit to a paragraph someone just deleted.
    Skipped { from: String, seq: u64 },
    Presence { from: String, caret: Spot, anchor: Option<Spot> },
    Chat { from: String, text: String },
    People { people: Vec<Person>, view_only: bool },
    Snapshot { script: Box<Script> },
    Ended,
    /// The host is leaving and `to` takes over at `address`; everyone else joins there with `code`.
    Handoff { to: String, name: String, address: String, code: String },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Line {
    pub name: String,
    pub color: usize,
    pub text: String,
}

pub enum Event {
    /// The session is over; the text says why, for a guest.
    Ended(String),
    Notice(String),
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::getrandom(&mut bytes).expect("the system can supply random numbers");
    bytes
}

type Key = [u8; 32];

const TO_GUEST: &[u8] = b"slate-live host>guest";
const TO_HOST: &[u8] = b"slate-live guest>host";
const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Starts the exchange that turns the session code into an encryption key. Someone listening on the network, or
/// answering with the wrong code, learns nothing they could use to guess the code afterwards.
fn exchange(code: &str, host: bool) -> (Spake2<Ed25519Group>, Vec<u8>) {
    let (password, guest_side, host_side) = (Password::new(code.trim().as_bytes()), Identity::new(b"slate-guest"), Identity::new(b"slate-host"));
    if host { Spake2::<Ed25519Group>::start_b(&password, &guest_side, &host_side) } else { Spake2::<Ed25519Group>::start_a(&password, &guest_side, &host_side) }
}

fn seal(key: &Key, direction: &[u8], plain: &[u8]) -> String {
    let nonce = random_bytes::<24>();
    let sealed = XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad: direction }).expect("encrypting in memory does not fail");
    BASE64.encode([&nonce[..], &sealed].concat())
}

fn open(key: &Key, direction: &[u8], sealed: &str) -> Option<Vec<u8>> {
    let bytes = BASE64.decode(sealed).ok()?;
    let (nonce, sealed) = bytes.split_at_checked(24)?;
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: direction }).ok()
}

fn code() -> String {
    format!("{:08}", u64::from_le_bytes(random_bytes::<8>()) % 100_000_000)
}

/// The addresses other computers on the network can reach this one at.
pub fn addresses() -> Vec<String> {
    // The address this computer would use to reach the internet, then every address its own name resolves to,
    // which also covers an office network with no internet.
    let outward = UdpSocket::bind(("0.0.0.0", 0)).and_then(|socket| {
        socket.connect(("192.0.2.1", 9))?;
        socket.local_addr()
    });
    let named = std::env::var("COMPUTERNAME").ok().and_then(|name| (name.as_str(), PORT).to_socket_addrs().ok()).into_iter().flatten();
    let mut found: Vec<String> = Vec::new();
    for ip in outward.into_iter().chain(named).map(|address| address.ip()).filter(|ip| ip.is_ipv4() && !ip.is_loopback() && !ip.is_unspecified()) {
        let shown = format!("{ip}:{PORT}");
        if !found.contains(&shown) {
            found.push(shown);
        }
    }
    if found.is_empty() {
        found.push(format!("127.0.0.1:{PORT}"));
    }
    found
}

struct Peer {
    person: Person,
    key: Key,
    ip: IpAddr,
    /// Whether this guest has proved it holds the key, which only someone with the right code can.
    confirmed: bool,
    streams: usize,
    seen: Instant,
    /// The numbers of the last sealed requests taken from this guest, so a recorded one can't be played back.
    sent: u64,
    opened: u64,
}

struct Tries {
    failed: u32,
    locked_until: Option<Instant>,
    lock: Duration,
}

struct Hub {
    code: String,
    view_only: bool,
    host: Person,
    peers: Vec<Peer>,
    joined: u32,
    id_base: u32,
    log: VecDeque<(u64, String)>,
    next: u64,
    streams: Vec<(String, Sender<(Option<u64>, String)>)>,
    inbox: Vec<(String, Message)>,
    snapshots: Vec<Sender<(String, u64, Vec<Line>)>>,
    tries: HashMap<IpAddr, Tries>,
    closed: bool,
    context: egui::Context,
}

impl Hub {
    fn people(&self) -> Vec<Person> {
        std::iter::once(self.host.clone()).chain(self.peers.iter().filter(|peer| peer.confirmed).map(|peer| peer.person.clone())).collect()
    }

    fn broadcast(&mut self, message: &Message, durable: bool) {
        let json = serde_json::to_string(message).expect("live messages serialize");
        let number = durable.then(|| {
            self.next += 1;
            self.log.push_back((self.next, json.clone()));
            if self.log.len() > KEEP_MESSAGES {
                self.log.pop_front();
            }
            self.next
        });
        self.streams.retain(|(_, stream)| stream.send((number, json.clone())).is_ok());
    }

    fn announce(&mut self) {
        let message = Message::People { people: self.people(), view_only: self.view_only };
        self.broadcast(&message, false);
    }

    fn peer(&mut self, id: &str) -> Option<&mut Peer> {
        self.peers.iter_mut().find(|peer| peer.person.id == id)
    }

    /// Opens a sealed request from the guest `id`. Only a guest that joined with the right code can seal one.
    fn open_from(&mut self, id: &str, sealed: &str) -> Option<serde_json::Value> {
        let peer = self.peer(id)?;
        let body = serde_json::from_slice(&open(&peer.key, TO_HOST, sealed)?).ok()?;
        peer.seen = Instant::now();
        if !peer.confirmed {
            peer.confirmed = true;
            let ip = peer.ip;
            self.tries.remove(&ip);
            self.announce();
        }
        Some(body)
    }
}

fn lock(hub: &Mutex<Hub>) -> MutexGuard<'_, Hub> {
    hub.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut BufReader<TcpStream>) -> Option<Request> {
    // The request line and headers together may not be longer than this, so a stranger can't fill memory with one endless line.
    let mut head = stream.by_ref().take(16 * 1024);
    let mut first = String::new();
    head.read_line(&mut first).ok()?;
    let mut parts = first.split_whitespace();
    let (method, target) = (parts.next()?.to_string(), parts.next()?.to_string());
    let mut length = 0;
    loop {
        let mut header = String::new();
        if head.read_line(&mut header).ok()? == 0 {
            return None;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok()?;
            }
        }
    }
    if length > MAX_BODY {
        return None;
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query = query.split('&').filter_map(|pair| pair.split_once('=')).map(|(key, value)| (key.to_string(), value.to_string())).collect();
    Some(Request { method, path: path.to_string(), query, body })
}

fn respond(stream: &mut TcpStream, status: &str, body: &serde_json::Value) {
    let body = body.to_string();
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
}

/// A writer hosting a session.
pub struct Host {
    hub: Arc<Mutex<Hub>>,
    pub code: String,
    pub addresses: Vec<String>,
}

impl Host {
    fn start(context: &egui::Context, host: Person, id_base: u32, view_only: bool, code: String) -> Result<Self, String> {
        let listener = TcpListener::bind(("0.0.0.0", PORT)).map_err(|error| match error.kind() {
            std::io::ErrorKind::AddrInUse => format!("Another program, or another Slate, is already hosting on port {PORT}."),
            _ => format!("Slate could not start hosting: {error}"),
        })?;
        let hub = Arc::new(Mutex::new(Hub {
            code: code.clone(),
            view_only,
            host,
            peers: Vec::new(),
            joined: 0,
            id_base,
            log: VecDeque::new(),
            next: 0,
            streams: Vec::new(),
            inbox: Vec::new(),
            snapshots: Vec::new(),
            tries: HashMap::new(),
            closed: false,
            context: context.clone(),
        }));
        let shared = hub.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                // `stop` connects once to wake this loop, so the port is free as soon as hosting ends.
                if lock(&shared).closed {
                    break;
                }
                match stream.and_then(|stream| Ok((stream.peer_addr()?, stream))) {
                    Ok((address, stream)) => {
                        let hub = shared.clone();
                        std::thread::spawn(move || serve(hub, stream, address));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        Ok(Self { hub, code, addresses: addresses() })
    }

    pub fn set_view_only(&self, view_only: bool) {
        let mut hub = lock(&self.hub);
        if hub.view_only != view_only {
            hub.view_only = view_only;
            hub.announce();
        }
    }

    /// Ends hosting. Unless guests only watch, the writer who has been in the session longest takes it over; returns whether one does.
    /// When `wait` is true (on app exit), waits briefly for active event streams to flush the final message before the process terminates.
    fn stop(&self, wait: bool) -> bool {
        lock(&self.hub).closed = true;
        // Wakes the accept loop so the port is free before anyone tries to take over.
        let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], PORT)), Duration::from_secs(2));
        let mut hub = lock(&self.hub);
        let successor = if hub.view_only { None } else { hub.peers.iter().find(|peer| peer.confirmed && peer.streams > 0).map(|peer| (peer.person.clone(), SocketAddr::new(peer.ip, PORT).to_string())) };
        let handed = successor.is_some();
        match successor {
            Some((person, address)) => hub.broadcast(&Message::Handoff { to: person.id, name: person.name, address, code: code() }, true),
            None => hub.broadcast(&Message::Ended, true),
        }
        hub.streams.clear();
        drop(hub);
        if wait {
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline && lock(&self.hub).peers.iter().any(|peer| peer.streams > 0) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        handed
    }
}

fn serve(hub: Arc<Mutex<Hub>>, stream: TcpStream, address: SocketAddr) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_nodelay(true);
    let Ok(clone) = stream.try_clone() else { return };
    let mut reader = BufReader::new(clone);
    let mut stream = stream;
    let Some(request) = read_request(&mut reader) else { return };
    let json: serde_json::Value = serde_json::from_slice(&request.body).unwrap_or_default();
    let text = |key: &str| json.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/live/join") => join_route(&hub, &mut stream, address.ip(), &text),
        ("GET", "/live/events") => events_route(&hub, stream, &request),
        ("POST", "/live/send") => {
            let mut guard = lock(&hub);
            let hub = &mut *guard;
            let view_only = hub.view_only;
            let Some(body) = hub.open_from(&text("peer"), &text("sealed")) else {
                return respond(&mut stream, "401 Unauthorized", &serde_json::json!({ "error": "You are no longer in this session." }));
            };
            let number = body.get("n").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let peer = hub.peer(&text("peer")).expect("opened above");
            // A request that arrives twice, because its answer was lost on the way back, is taken once.
            if number > peer.sent {
                peer.sent = number;
                let from = peer.person.id.clone();
                let messages: Vec<Message> = body.get("messages").cloned().and_then(|value| serde_json::from_value(value).ok()).unwrap_or_default();
                for message in messages {
                    let allowed = match &message {
                        Message::Change { .. } => !view_only,
                        Message::Presence { .. } | Message::Chat { .. } => true,
                        _ => false,
                    };
                    if allowed {
                        hub.inbox.push((from.clone(), message));
                    }
                }
                hub.context.request_repaint();
            }
            drop(guard);
            respond(&mut stream, "200 OK", &serde_json::json!({}));
        }
        ("POST", "/live/leave") => {
            let mut hub = lock(&hub);
            let id = text("peer");
            if hub.open_from(&id, &text("sealed")).is_some() {
                hub.peers.retain(|peer| peer.person.id != id);
                hub.announce();
                hub.context.request_repaint();
            }
            drop(hub);
            respond(&mut stream, "200 OK", &serde_json::json!({}));
        }
        _ => respond(&mut stream, "404 Not Found", &serde_json::json!({ "error": "Not found" })),
    }
}

fn join_route(hub: &Mutex<Hub>, stream: &mut TcpStream, ip: IpAddr, text: &dyn Fn(&str) -> String) {
    if text("app") != APP {
        return respond(stream, "400 Bad Request", &serde_json::json!({ "error": "This is a Slate live session." }));
    }
    let Some(offered) = BASE64.decode(text("pake")).ok() else {
        return respond(stream, "400 Bad Request", &serde_json::json!({ "error": "This copy of Slate is too old to join this session. Update it and try again." }));
    };
    let snapshot = {
        let mut hub = lock(hub);
        let now = Instant::now();
        let tries = hub.tries.entry(ip).or_insert(Tries { failed: 0, locked_until: None, lock: Duration::from_secs(30) });
        if let Some(until) = tries.locked_until.filter(|until| *until > now) {
            let wait = (until - now).as_secs() + 1;
            return respond(stream, "429 Too Many Requests", &serde_json::json!({ "error": format!("Too many wrong codes. Try again in {wait} seconds.") }));
        }
        // The host can't see whether a code was right until the guest uses the key, so every try counts until one does.
        if tries.failed >= FREE_TRIES {
            tries.failed = FREE_TRIES - 1;
            tries.locked_until = Some(now + tries.lock);
            tries.lock = (tries.lock * 2).min(Duration::from_secs(1800));
            return respond(stream, "429 Too Many Requests", &serde_json::json!({ "error": "Too many wrong codes. Wait a little and try again." }));
        }
        tries.failed += 1;
        let (sender, receiver) = mpsc::channel();
        hub.snapshots.push(sender);
        hub.context.request_repaint();
        receiver
    };
    let Ok((script, at, chat)) = snapshot.recv_timeout(Duration::from_secs(20)) else {
        return respond(stream, "503 Service Unavailable", &serde_json::json!({ "error": "The host could not share the script. Try again." }));
    };
    let mut hub = lock(hub);
    let Some(id_base) = (hub.joined + 1).checked_mul(ID_SPACE).and_then(|offset| hub.id_base.checked_add(offset)).filter(|base| base.checked_add(ID_SPACE).is_some()) else {
        return respond(stream, "503 Service Unavailable", &serde_json::json!({ "error": "This session has no room left for another writer. The host can end the session and start hosting again." }));
    };
    hub.joined += 1;
    let number = hub.joined;
    let name = Some(text("name").trim().chars().take(NAME_LENGTH).collect::<String>()).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Guest {number}"));
    let person = Person { id: format!("guest-{number}"), name, color: number as usize, host: false };
    let (exchange, answer) = exchange(&hub.code, true);
    let Some(key) = exchange.finish(&offered).ok().and_then(|key| Key::try_from(key).ok()) else {
        return respond(stream, "400 Bad Request", &serde_json::json!({ "error": "The join request could not be read." }));
    };
    let peer = Peer { person: person.clone(), key, ip, confirmed: false, streams: 0, seen: Instant::now(), sent: 0, opened: 0 };
    let welcome = serde_json::json!({
        "me": person,
        "id_base": id_base,
        "script": serde_json::from_str::<serde_json::Value>(&script).unwrap_or_default(),
        "at": at,
        "chat": chat,
        "people": hub.people().into_iter().chain(std::iter::once(person.clone())).collect::<Vec<_>>(),
        "view_only": hub.view_only,
    });
    // Everything about the session travels sealed; a guest with the wrong code gets a key that opens nothing.
    let reply = serde_json::json!({ "app": APP, "version": env!("CARGO_PKG_VERSION"), "peer": person.id, "pake": BASE64.encode(answer), "sealed": seal(&key, TO_GUEST, welcome.to_string().as_bytes()) });
    hub.peers.push(peer);
    drop(hub);
    respond(stream, "200 OK", &reply);
}

fn events_route(hub: &Mutex<Hub>, mut stream: TcpStream, request: &Request) {
    let token = request.query.get("peer").cloned().unwrap_or_default();
    let (sender, receiver) = mpsc::channel::<(Option<u64>, String)>();
    let (behind, since, key) = {
        let mut hub = lock(hub);
        let asked = hub.open_from(&token, request.query.get("sealed").map_or("", String::as_str));
        let number = asked.as_ref().and_then(|asked| asked.get("n")).and_then(serde_json::Value::as_u64).unwrap_or(0);
        let Some(peer) = hub.peer(&token).filter(|peer| asked.is_some() && number > peer.opened) else {
            return respond(&mut stream, "401 Unauthorized", &serde_json::json!({ "error": "You are no longer in this session." }));
        };
        peer.opened = number;
        let key = peer.key;
        let since = asked.as_ref().and_then(|asked| asked.get("since")).and_then(serde_json::Value::as_u64);
        let oldest = hub.log.front().map_or(hub.next + 1, |(number, _)| *number);
        (!since.is_some_and(|since| since + 1 >= oldest), since, key)
    };
    // A guest that missed more than the host keeps gets the whole script again.
    let mut from = since.unwrap_or(0);
    if behind {
        let (asked, answer) = mpsc::channel();
        {
            let hub = &mut *lock(hub);
            hub.snapshots.push(asked);
            hub.context.request_repaint();
        }
        let Ok((script, at, _)) = answer.recv_timeout(Duration::from_secs(20)) else {
            return respond(&mut stream, "503 Service Unavailable", &serde_json::json!({ "error": "The host could not share the script." }));
        };
        let _ = sender.send((None, format!("{{\"t\":\"snapshot\",\"script\":{script}}}")));
        from = at;
    }
    {
        let mut hub = lock(hub);
        for (number, json) in hub.log.iter().filter(|(number, _)| *number > from) {
            let _ = sender.send((Some(*number), json.clone()));
        }
        let Some(peer) = hub.peer(&token) else { return };
        peer.streams += 1;
        peer.seen = Instant::now();
        let id = peer.person.id.clone();
        hub.streams.push((id, sender));
        hub.announce();
        hub.context.request_repaint();
    }
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut ok = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").is_ok();
    while ok {
        let chunk = match receiver.recv_timeout(KEEP_ALIVE) {
            Ok((Some(number), json)) => format!("id: {number}\ndata: {}\n\n", seal(&key, TO_GUEST, json.as_bytes())),
            Ok((None, json)) => format!("data: {}\n\n", seal(&key, TO_GUEST, json.as_bytes())),
            Err(RecvTimeoutError::Timeout) => ": keep\n\n".to_string(),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        ok = stream.write_all(chunk.as_bytes()).and_then(|()| stream.flush()).is_ok();
    }
    let mut hub = lock(hub);
    if let Some(peer) = hub.peer(&token) {
        peer.streams = peer.streams.saturating_sub(1);
        peer.seen = Instant::now();
    }
}

/// A minimal HTTP/1.0 request to the host, without any proxy, for the local network.
fn call(address: &str, method: &str, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let target = address.to_socket_addrs().map_err(|_| format!("Slate could not find {address}."))?.next().ok_or_else(|| format!("Slate could not find {address}."))?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(8)).map_err(|_| format!("Nobody is hosting at {address}. Check the address, and that both computers are on the same network."))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let body = body.to_string();
    write!(stream, "{method} {path} HTTP/1.0\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).map_err(|error| error.to_string())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).map_err(|_| "The host stopped answering.".to_string())?;
    let (head, body) = reply.split_once("\r\n\r\n").ok_or("The host sent a reply Slate could not read.")?;
    let status: u16 = head.split_whitespace().nth(1).and_then(|status| status.parse().ok()).unwrap_or(0);
    let json: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    if status == 200 {
        Ok(json)
    } else {
        Err(json.get("error").and_then(serde_json::Value::as_str).map_or_else(|| format!("The host answered {status}."), String::from))
    }
}

enum Link {
    Message(Message),
    Reconnecting,
    Connected,
    Lost(String),
}

/// A writer who joined someone else's session.
pub struct Guest {
    pub address: String,
    peer: String,
    key: Key,
    outbox: Sender<Vec<Message>>,
    inbox: Receiver<Link>,
    stop: Arc<AtomicBool>,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

fn listen(address: String, peer: String, key: Key, mut last: u64, links: Sender<Link>, stop: Arc<AtomicBool>, current: Arc<Mutex<Option<TcpStream>>>, context: egui::Context) {
    let mut down_since: Option<Instant> = None;
    let mut attempt = 0u32;
    let mut number = 0u64;
    while !stop.load(Ordering::Relaxed) {
        let opened = address.to_socket_addrs().ok().and_then(|mut found| found.next()).and_then(|target| TcpStream::connect_timeout(&target, Duration::from_secs(8)).ok());
        if let Some(mut stream) = opened {
            let _ = stream.set_read_timeout(Some(KEEP_ALIVE * 3));
            if let Ok(clone) = stream.try_clone() {
                *current.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(clone);
            }
            number += 1;
            let asked = seal(&key, TO_HOST, serde_json::json!({ "n": number, "since": last }).to_string().as_bytes());
            let request = format!("GET /live/events?peer={peer}&sealed={asked} HTTP/1.0\r\nHost: {address}\r\nAccept: text/event-stream\r\n\r\n");
            if stream.write_all(request.as_bytes()).is_ok() {
                let mut reader = BufReader::new(stream);
                let mut status = String::new();
                let _ = reader.read_line(&mut status);
                if status.split_whitespace().nth(1) == Some("401") {
                    let _ = links.send(Link::Lost("The host has ended your place in the session.".into()));
                    context.request_repaint();
                    return;
                }
                if status.split_whitespace().nth(1) == Some("200") {
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|read| read > 0) && line.trim_end() != "" {
                        line.clear();
                    }
                    down_since = None;
                    attempt = 0;
                    let _ = links.send(Link::Connected);
                    context.request_repaint();
                    let (mut id, mut data) = (None, String::new());
                    loop {
                        line.clear();
                        if !reader.read_line(&mut line).is_ok_and(|read| read > 0) {
                            break;
                        }
                        let text = line.trim_end_matches(['\r', '\n']);
                        if let Some(value) = text.strip_prefix("id: ") {
                            id = value.parse().ok();
                        } else if let Some(value) = text.strip_prefix("data: ") {
                            data.push_str(value);
                        } else if text.is_empty() && !data.is_empty() {
                            if let Some(number) = id.take() {
                                last = number;
                            }
                            let link = open(&key, TO_GUEST, &data).and_then(|plain| serde_json::from_slice(&plain).ok()).map(Link::Message);
                            data.clear();
                            if let Some(link) = link {
                                if links.send(link).is_err() {
                                    return;
                                }
                                context.request_repaint();
                            }
                        }
                    }
                }
            }
        }
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let since = *down_since.get_or_insert_with(Instant::now);
        if since.elapsed() > AWAY {
            let _ = links.send(Link::Lost("The connection to the host was lost.".into()));
            context.request_repaint();
            return;
        }
        let _ = links.send(Link::Reconnecting);
        context.request_repaint();
        std::thread::sleep(Duration::from_millis(500 * 2u64.pow(attempt.min(4))));
        attempt += 1;
    }
}

fn post(address: String, peer: String, key: Key, outbox: Receiver<Vec<Message>>, links: Sender<Link>, stop: Arc<AtomicBool>, context: egui::Context) {
    let mut number = 0u64;
    while !stop.load(Ordering::Relaxed) {
        let Ok(messages) = outbox.recv() else { break };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let started = Instant::now();
        let mut attempt = 0;
        number += 1;
        // Sealed once, so a retry is the same request and the host takes it only once.
        let body = serde_json::json!({ "peer": peer, "sealed": seal(&key, TO_HOST, serde_json::json!({ "n": number, "messages": messages }).to_string().as_bytes()) });
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match call(&address, "POST", "/live/send", &body) {
                Ok(_) => break,
                Err(error) if error.contains("no longer in this session") => {
                    let _ = links.send(Link::Lost(error));
                    context.request_repaint();
                    return;
                }
                Err(_) if started.elapsed() > AWAY => {
                    let _ = links.send(Link::Lost("The host stopped answering.".into()));
                    context.request_repaint();
                    return;
                }
                Err(_) => {
                    let delay = Duration::from_millis(500 * 2u64.pow(attempt.min(4)));
                    let until = Instant::now() + delay;
                    while Instant::now() < until {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100).min(until.saturating_duration_since(Instant::now())));
                    }
                    attempt += 1;
                }
            }
        }
    }
}

pub fn with_port(address: &str) -> String {
    let address = address.trim().trim_start_matches("http://").trim_end_matches('/');
    if address.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok()) { address.to_string() } else { format!("{address}:{PORT}") }
}

pub enum Role {
    Host(Host),
    Guest(Guest),
}

/// The live session as the rest of Slate sees it.
pub struct Session {
    pub role: Role,
    pub me: Person,
    pub people: Vec<Person>,
    pub view_only: bool,
    pub presence: HashMap<String, (Spot, Option<Spot>, Instant)>,
    pub chat: Vec<Line>,
    pub status: Option<String>,
    reconnecting: bool,
    /// The script as this writer last shared it, with any changes the host hasn't confirmed yet.
    known: Script,
    /// For a guest: the host's script as of the last message from it, and the changes sent since.
    confirmed: Script,
    pending: VecDeque<(u64, Change)>,
    seq: u64,
    ids: slate_core::model::IdRange,
    sent: Option<u64>,
    shared_caret: Option<(Spot, Option<Spot>)>,
    presence_at: Instant,
    context: egui::Context,
    /// While the session moves to a new host: the name of that host and the answer to joining it.
    moving: Option<(String, Receiver<Result<(Session, Script), String>>)>,
    /// While this writer retries binding the host port on a background thread during a hand-off.
    taking_over: Option<Receiver<Result<(Host, Person, u32), String>>>,
}

fn spot(script: &Script, at: Pos) -> Option<Spot> {
    script.blocks.get(at.block).map(|block| Spot { block: block.id, offset: at.offset })
}

pub fn locate(script: &Script, spot: Spot) -> Option<Pos> {
    let block = script.blocks.iter().position(|block| block.id == spot.block)?;
    Some(Pos { block, offset: spot.offset.min(script.blocks[block].len()) })
}

fn highest_id(script: &Script) -> u32 {
    script.blocks.iter().map(|block| block.id).chain(script.beats.iter().map(|beat| beat.id)).max().unwrap_or(0)
}

fn first_free_range(script: &Script) -> u32 {
    (highest_id(script) / ID_SPACE + 1) * ID_SPACE
}

impl Session {
    pub fn host(context: &egui::Context, editor: &mut Editor, name: &str, view_only: bool) -> Result<Self, String> {
        editor.script.ensure_ids();
        if highest_id(&editor.script) > u32::MAX / 2 {
            let mut script = editor.script.clone();
            script.renumber_ids();
            editor.replace_script(script);
        }
        let me = Person { id: "host".into(), name: Some(name.trim().to_string()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Host".into()), color: 0, host: true };
        let base = first_free_range(&editor.script);
        let host = Host::start(context, me.clone(), base, view_only, code())?;
        Ok(Self {
            role: Role::Host(host),
            people: vec![me.clone()],
            me,
            view_only,
            presence: HashMap::new(),
            chat: Vec::new(),
            status: None,
            reconnecting: false,
            known: editor.script.clone(),
            confirmed: Script::default(),
            pending: VecDeque::new(),
            seq: 0,
            ids: slate_core::model::IdRange(Some((base, base.saturating_add(ID_SPACE)))),
            sent: None,
            shared_caret: None,
            presence_at: Instant::now(),
            context: context.clone(),
            moving: None,
            taking_over: None,
        })
    }

    /// Joins a host; returns the session and the host's script, which replaces the guest's draft.
    pub fn join(context: &egui::Context, address: &str, code: &str, name: &str) -> Result<(Self, Script), String> {
        let address = with_port(address);
        let (exchange, offer) = exchange(code, false);
        let wrong = "That code is not right.";
        // Only a host from before sessions were encrypted answers a join with that message itself.
        let reply = call(&address, "POST", "/live/join", &serde_json::json!({ "app": APP, "version": env!("CARGO_PKG_VERSION"), "name": name.trim(), "pake": BASE64.encode(offer) }))
            .map_err(|error| if error == wrong { "The host's copy of Slate is older than yours. Update it and try again.".to_string() } else { error })?;
        if reply.get("app").and_then(serde_json::Value::as_str) != Some(APP) {
            return Err("That address is not hosting Slate.".into());
        }
        let text = |key: &str| reply.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
        let key: Key = BASE64.decode(text("pake")).ok().and_then(|answer| exchange.finish(&answer).ok()).and_then(|key| Key::try_from(key).ok()).ok_or(wrong)?;
        let welcome: serde_json::Value = open(&key, TO_GUEST, text("sealed")).and_then(|plain| serde_json::from_slice(&plain).ok()).ok_or(wrong)?;
        let peer = text("peer").to_string();
        let field = |key: &str| welcome.get(key).cloned().unwrap_or_default();
        let me: Person = serde_json::from_value(field("me")).map_err(|_| "The host sent a reply Slate could not read.")?;
        let mut script: Script = serde_json::from_value(field("script")).map_err(|_| "The host sent a script Slate could not read.")?;
        script.normalize();
        let at = field("at").as_u64().unwrap_or(0);
        let next_id = field("id_base").as_u64().and_then(|base| u32::try_from(base).ok()).unwrap_or(ID_SPACE);
        let (outbox, outgoing) = mpsc::channel();
        let (links, inbox) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stream = Arc::new(Mutex::new(None));
        {
            let (address, peer, links, stop, stream, context) = (address.clone(), peer.clone(), links.clone(), stop.clone(), stream.clone(), context.clone());
            std::thread::spawn(move || listen(address, peer, key, at, links, stop, stream, context));
        }
        {
            let (address, peer, stop, context) = (address.clone(), peer.clone(), stop.clone(), context.clone());
            std::thread::spawn(move || post(address, peer, key, outgoing, links, stop, context));
        }
        let guest = Guest { address, peer, key, outbox, inbox, stop, stream };
        let session = Self {
            role: Role::Guest(guest),
            people: serde_json::from_value(field("people")).unwrap_or_default(),
            me,
            view_only: field("view_only").as_bool().unwrap_or(false),
            presence: HashMap::new(),
            chat: serde_json::from_value(field("chat")).unwrap_or_default(),
            status: None,
            reconnecting: false,
            known: script.clone(),
            confirmed: script.clone(),
            pending: VecDeque::new(),
            seq: 0,
            ids: slate_core::model::IdRange(Some((next_id, next_id.saturating_add(ID_SPACE)))),
            sent: None,
            shared_caret: None,
            presence_at: Instant::now(),
            context: context.clone(),
            moving: None,
            taking_over: None,
        };
        Ok((session, script))
    }

    pub fn is_host(&self) -> bool {
        matches!(self.role, Role::Host(_))
    }

    /// Whether this writer may change the script: everyone but a guest in a session where guests only watch.
    pub fn can_edit(&self) -> bool {
        self.is_host() || !self.view_only
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|person| person.id == id)
    }

    pub fn say(&mut self, text: &str) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let message = Message::Chat { from: self.me.id.clone(), text };
        match &self.role {
            Role::Host(host) => {
                lock(&host.hub).broadcast(&message, true);
                self.take(message);
            }
            Role::Guest(guest) => {
                let _ = guest.outbox.send(vec![message]);
            }
        }
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Chat { from, text } => {
                let (name, color) = self.person(&from).map_or(("Someone".to_string(), 0), |person| (person.name.clone(), person.color));
                self.chat.push(Line { name, color, text });
            }
            Message::Presence { from, caret, anchor } if from != self.me.id => {
                let moved = self.presence.get(&from).filter(|(was, _, _)| *was == caret).map_or_else(Instant::now, |(_, _, at)| *at);
                self.presence.insert(from, (caret, anchor, moved));
                self.context.request_repaint_after(NAME_SHOWN);
            }
            Message::People { people, view_only } => {
                self.presence.retain(|id, _| people.iter().any(|person| person.id == *id));
                // Someone new has no carets yet, so this writer's is sent again.
                if people.len() > self.people.len() {
                    self.shared_caret = None;
                }
                self.people = people;
                self.view_only = view_only;
            }
            _ => {}
        }
    }

    /// Runs once a frame: shares this writer's changes and caret, and applies everyone else's.
    pub fn update(&mut self, editor: &mut Editor) -> Option<Event> {
        let mut ended = None;
        let mut handoff = None;
        if !self.can_edit() && self.sent != Some(editor.revision) && editor.script != self.known {
            editor.replace_script(self.known.clone());
        }
        let local = if self.can_edit() && self.sent != Some(editor.revision) {
            editor.script.id_range = self.ids.clone();
            editor.script.ensure_ids();
            let changes = sync::diff(&self.known, &editor.script);
            // Bringing the shared copy up to date change by change is much cheaper than copying a long script on every keystroke.
            for change in &changes {
                sync::apply(&mut self.known, sync::settled(change.clone()));
            }
            debug_assert!(self.known == editor.script);
            changes
        } else {
            Vec::new()
        };
        match &self.role {
            Role::Host(host) => {
                let hub = host.hub.clone();
                for change in local {
                    lock(&hub).broadcast(&Message::Change { change: sync::settled(change), from: self.me.id.clone(), seq: 0 }, true);
                }
                let (inbox, snapshots) = {
                    let mut hub = lock(&hub);
                    let now = Instant::now();
                    let before = hub.peers.len();
                    hub.peers.retain(|peer| peer.streams > 0 || now - peer.seen < if peer.confirmed { AWAY } else { Duration::from_secs(30) });
                    if hub.peers.len() != before {
                        hub.announce();
                    }
                    let people = hub.people();
                    if people.len() > self.people.len() {
                        self.shared_caret = None;
                    }
                    self.presence.retain(|id, _| people.iter().any(|person| person.id == *id));
                    self.people = people;
                    self.view_only = hub.view_only;
                    (std::mem::take(&mut hub.inbox), std::mem::take(&mut hub.snapshots))
                };
                for (from, message) in inbox {
                    match message {
                        Message::Change { change, seq, .. } => {
                            match sync::apply_rebased(&mut self.known, change) {
                                Some((applied, for_editor)) => {
                                    lock(&hub).broadcast(&Message::Change { change: applied, from: from.clone(), seq }, true);
                                    editor.apply_remote(vec![for_editor]);
                                }
                                // The sender still has to hear that this change is settled, or it would wait for it forever.
                                None => lock(&hub).broadcast(&Message::Skipped { from: from.clone(), seq }, true),
                            }
                        }
                        Message::Presence { caret, anchor, .. } => {
                            let message = Message::Presence { from, caret, anchor };
                            lock(&hub).broadcast(&message, false);
                            self.take(message);
                        }
                        Message::Chat { text, .. } => {
                            let message = Message::Chat { from, text: text.chars().take(CHAT_LENGTH).collect() };
                            lock(&hub).broadcast(&message, true);
                            self.take(message);
                        }
                        _ => {}
                    }
                }
                if !snapshots.is_empty() {
                    let json = self.known.to_json();
                    let at = lock(&hub).next;
                    for snapshot in snapshots {
                        let _ = snapshot.send((json.clone(), at, self.chat.clone()));
                    }
                }
            }
            Role::Guest(guest) => {
                if !local.is_empty() {
                    let mut batch = Vec::new();
                    for change in local {
                        self.seq += 1;
                        self.pending.push_back((self.seq, change.clone()));
                        batch.push(Message::Change { change, from: self.me.id.clone(), seq: self.seq });
                    }
                    let _ = guest.outbox.send(batch);
                }
                // Once the session is moving, the old host's last words, such as the connection closing, no longer matter.
                let links: Vec<Link> = if self.moving.is_some() || self.taking_over.is_some() { Vec::new() } else { guest.inbox.try_iter().collect() };
                let mut heard = false;
                let mut received = Vec::new();
                let mut resync = false;
                for link in links {
                    match link {
                        Link::Message(Message::Handoff { to, name, address, code }) => {
                            handoff = Some((to, name, address, code));
                            break;
                        }
                        Link::Message(Message::Change { change, from, seq }) => {
                            sync::apply(&mut self.confirmed, change.clone());
                            if from == self.me.id {
                                self.pending.retain(|(sent, _)| *sent > seq);
                            }
                            let needed = if from != self.me.id {
                                true
                            } else {
                                match &change {
                                    Change::Paragraph { block, .. } => self.known.blocks.iter().find(|known| known.id == block.id) != Some(block),
                                    _ => true,
                                }
                            };
                            if needed {
                                received.push(change);
                            }
                            heard = true;
                        }
                        Link::Message(Message::Skipped { from, seq }) => {
                            if from == self.me.id {
                                self.pending.retain(|(sent, _)| *sent > seq);
                                resync = true;
                                heard = true;
                            }
                        }
                        Link::Message(Message::Snapshot { script }) => {
                            self.known = (*script).clone();
                            self.confirmed = (*script).clone();
                            self.pending.clear();
                            received.clear();
                            resync = false;
                            heard = false;
                            *editor = Editor::new(*script);
                            ended = Some(Event::Notice("You were away for a while, so Slate loaded the host's script again.".into()));
                        }
                        Link::Message(Message::Ended) => ended = Some(Event::Ended("The host ended the session.".into())),
                        Link::Message(message) => {
                            self.take(message);
                            // Changes the host refused while guests may only watch will never be confirmed.
                            if !self.can_edit() && !self.pending.is_empty() {
                                self.pending.clear();
                                resync = true;
                                heard = true;
                            }
                        }
                        Link::Reconnecting => self.reconnecting = true,
                        Link::Connected => self.reconnecting = false,
                        Link::Lost(why) => ended = Some(Event::Ended(why)),
                    }
                }
                self.status = self.reconnecting.then(|| match self.pending.len() {
                    0 => "The connection to the host dropped. Reconnecting...".to_string(),
                    1 => "The connection to the host dropped. Reconnecting... 1 change of yours is waiting to be sent.".to_string(),
                    waiting => format!("The connection to the host dropped. Reconnecting... {waiting} changes of yours are waiting to be sent."),
                });
                // What the host will hold once it has this writer's unconfirmed changes too.
                if heard && handoff.is_none() {
                    if self.pending.is_empty() && !resync {
                        if !received.is_empty() {
                            for change in &received {
                                sync::apply(&mut self.known, change.clone());
                            }
                            editor.apply_remote(received);
                        }
                    } else {
                        let mut predicted = self.confirmed.clone();
                        for (_, change) in &self.pending {
                            sync::apply(&mut predicted, change.clone());
                        }
                        editor.apply_remote(sync::diff(&editor.script, &predicted));
                        self.known = editor.script.clone();
                    }
                }
            }
        }
        if let Some((to, name, address, code)) = handoff {
            ended = self.hand_over(editor, &to, name, address, code);
        }
        if let Some(event) = self.arrive(editor) {
            ended = Some(event);
        }
        // Set again last: a co-writer's script settings or a reloaded script arrive without it.
        editor.script.id_range = self.ids.clone();
        self.sent = Some(editor.revision);
        self.share_caret(editor);
        ended
    }

    /// Follows the old host's hand-off: this writer starts hosting, or starts joining whoever does.
    fn hand_over(&mut self, editor: &Editor, to: &str, name: String, address: String, code: String) -> Option<Event> {
        let Role::Guest(guest) = &self.role else { return None };
        guest.stop.store(true, Ordering::Relaxed);
        if let Some(stream) = guest.stream.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        if to != self.me.id {
            let (answer, receiver) = mpsc::channel();
            let (context, my_name) = (self.context.clone(), self.me.name.clone());
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(30);
                let result = loop {
                    match Session::join(&context, &address, &code, &my_name) {
                        Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(500)),
                        result => break result,
                    }
                };
                let _ = answer.send(result);
                context.request_repaint();
            });
            self.status = Some(format!("The host left. Moving the session to {name}..."));
            self.moving = Some((name, receiver));
            return None;
        }
        let me = Person { id: "host".into(), name: self.me.name.clone(), color: self.me.color, host: true };
        let base = first_free_range(&editor.script).max(self.ids.0.map_or(0, |(_, end)| end.div_ceil(ID_SPACE) * ID_SPACE));
        // Try binding immediately; if the old host is still releasing the port on the same machine, retry off the UI thread.
        match Host::start(&self.context, me.clone(), base, false, code.clone()) {
            Ok(host) => Some(self.become_host(editor, host, me, base)),
            Err(_) => {
                let (answer, receiver) = mpsc::channel();
                let context = self.context.clone();
                std::thread::spawn(move || {
                    let mut result = Err(String::new());
                    for _ in 0..20 {
                        std::thread::sleep(Duration::from_millis(100));
                        match Host::start(&context, me.clone(), base, false, code.clone()) {
                            Ok(host) => {
                                result = Ok((host, me, base));
                                break;
                            }
                            Err(error) => result = Err(error),
                        }
                    }
                    let _ = answer.send(result);
                    context.request_repaint();
                });
                self.status = Some("The host left. Taking over hosting...".into());
                self.taking_over = Some(receiver);
                None
            }
        }
    }

    fn become_host(&mut self, editor: &Editor, host: Host, me: Person, base: u32) -> Event {
        self.role = Role::Host(host);
        self.people = vec![me.clone()];
        self.me = me;
        self.view_only = false;
        self.presence.clear();
        self.known = editor.script.clone();
        self.pending.clear();
        self.reconnecting = false;
        self.status = None;
        self.ids = slate_core::model::IdRange(Some((base, base.saturating_add(ID_SPACE))));
        self.shared_caret = None;
        Event::Notice("The host left, so you are hosting the session now. The others are reconnecting to you.".into())
    }

    /// Finishes moving to a new host: this writer's unconfirmed changes go to the new host on top of its script.
    fn arrive(&mut self, editor: &mut Editor) -> Option<Event> {
        if let Some(receiver) = self.taking_over.as_ref() {
            match receiver.try_recv() {
                Ok(Ok((host, me, base))) => {
                    self.taking_over = None;
                    return Some(self.become_host(editor, host, me, base));
                }
                Ok(Err(error)) => {
                    self.taking_over = None;
                    return Some(Event::Ended(format!("The host left, and this computer could not take the session over: {error}")));
                }
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.taking_over = None;
                    return Some(Event::Ended("The host left, and taking over hosting stopped unexpectedly.".into()));
                }
            }
        }
        let (name, receiver) = self.moving.as_ref()?;
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err("joining stopped unexpectedly".into()),
        };
        let name = name.clone();
        let (mut session, script) = match result {
            Ok(joined) => joined,
            Err(error) => return Some(Event::Ended(format!("The host left, and the session could not move to {name}: {error}"))),
        };
        let mut predicted = script.clone();
        let mut batch = Vec::new();
        for (_, change) in std::mem::take(&mut self.pending) {
            if sync::apply(&mut predicted, change.clone()).is_some() {
                session.seq += 1;
                session.pending.push_back((session.seq, change.clone()));
                batch.push(Message::Change { change, from: session.me.id.clone(), seq: session.seq });
            }
        }
        if let Role::Guest(guest) = &session.role {
            if !batch.is_empty() {
                let _ = guest.outbox.send(batch);
            }
        }
        editor.apply_remote(sync::diff(&editor.script, &predicted));
        session.known = editor.script.clone();
        session.sent = Some(editor.revision);
        *self = session;
        Some(Event::Notice(format!("The host left, so {name} is hosting the session now.")))
    }

    fn share_caret(&mut self, editor: &Editor) {
        let now = (spot(&editor.script, editor.caret), editor.anchor.and_then(|anchor| spot(&editor.script, anchor)));
        let Some(caret) = now.0 else { return };
        if self.shared_caret == Some((caret, now.1)) {
            return;
        }
        if self.presence_at.elapsed() < PRESENCE_EVERY {
            self.context.request_repaint_after(PRESENCE_EVERY);
            return;
        }
        self.shared_caret = Some((caret, now.1));
        self.presence_at = Instant::now();
        let message = Message::Presence { from: self.me.id.clone(), caret, anchor: now.1 };
        match &self.role {
            Role::Host(host) => lock(&host.hub).broadcast(&message, false),
            Role::Guest(guest) => {
                let _ = guest.outbox.send(vec![message]);
            }
        }
    }

    /// Leaves the session without blocking the UI thread; returns whether it goes on with someone else hosting.
    pub fn end(self) -> bool {
        self.finish(false)
    }

    /// Leaves the session and waits briefly for active host streams to flush before process exit.
    pub fn end_sync(self) -> bool {
        self.finish(true)
    }

    fn finish(self, wait: bool) -> bool {
        match self.role {
            Role::Host(host) => host.stop(wait),
            Role::Guest(guest) => {
                guest.stop.store(true, Ordering::Relaxed);
                if let Some(stream) = guest.stream.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                }
                let body = serde_json::json!({ "peer": guest.peer, "sealed": seal(&guest.key, TO_HOST, b"{}") });
                let address = guest.address;
                std::thread::spawn(move || call(&address, "POST", "/live/leave", &body));
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slate_core::model::{Block, ACTION};

    static PORT_IN_USE: Mutex<()> = Mutex::new(());

    /// Hosts on the session port, waiting for an earlier test's host to let go of it.
    fn host_on_port(context: &egui::Context, editor: &mut Editor) -> Session {
        let started = Instant::now();
        loop {
            match Session::host(context, editor, "Ana", false) {
                Ok(session) => return session,
                Err(error) if started.elapsed() > Duration::from_secs(5) => panic!("{error}"),
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    fn run_until(host: &mut Session, host_editor: &mut Editor, guests: &mut [(&mut Session, &mut Editor)], done: impl Fn(&Editor, &[(&mut Session, &mut Editor)]) -> bool) {
        let started = Instant::now();
        while !done(host_editor, guests) {
            assert!(started.elapsed() < Duration::from_secs(10), "the session did not settle");
            host.update(host_editor);
            for (session, editor) in guests.iter_mut() {
                session.update(editor);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn join_while_hosting(context: &egui::Context, host: &mut Session, host_editor: &mut Editor, code: &str, name: &str) -> Result<(Session, Script), String> {
        let (context, code, name) = (context.clone(), code.to_string(), name.to_string());
        let joining = std::thread::spawn(move || Session::join(&context, "127.0.0.1", &code, &name));
        while !joining.is_finished() {
            host.update(host_editor);
            std::thread::sleep(Duration::from_millis(10));
        }
        joining.join().unwrap()
    }

    #[test]
    fn two_guests_and_a_host_write_together_over_the_network() {
        let context = egui::Context::default();
        let blocks = vec![Block { id: 1, ..Block::new(ACTION, "The beam sweeps the water.") }, Block { id: 2, ..Block::new(ACTION, "Waves.") }];
        let mut host_editor = Editor::new(Script { blocks, ..Script::default() });
        let _port = PORT_IN_USE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut host = host_on_port(&context, &mut host_editor);
        let Role::Host(hosting) = &host.role else { unreachable!() };
        let code = hosting.code.clone();

        let wrong = join_while_hosting(&context, &mut host, &mut host_editor, "00000000", "Eve");
        assert_eq!(wrong.err().as_deref(), Some("That code is not right."));
        let (mut ben, script) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Ben").unwrap();
        let mut ben_editor = Editor::new(script);
        let (mut cal, script) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Cal").unwrap();
        let mut cal_editor = Editor::new(script);
        assert_eq!(ben_editor.script, host_editor.script);

        ben_editor.set_caret(Pos { block: 0, offset: 4 }, false);
        ben_editor.insert("slow ");
        cal_editor.set_caret(Pos { block: 1, offset: 6 }, false);
        cal_editor.enter();
        cal_editor.insert("Cal's line.");
        host_editor.set_caret(Pos { block: 0, offset: 26 }, false);
        host_editor.insert(" Rain.");
        let mut guests = [(&mut ben, &mut ben_editor), (&mut cal, &mut cal_editor)];
        run_until(&mut host, &mut host_editor, &mut guests, |host, guests| {
            host.script.blocks.len() == 3 && host.script.blocks[0].text == "The slow beam sweeps the water. Rain." && guests.iter().all(|(_, editor)| editor.script == host.script)
        });
        assert_eq!(host.people.iter().map(|person| person.name.as_str()).collect::<Vec<_>>(), vec!["Ana", "Ben", "Cal"]);

        guests[0].0.say("Cut the gull?");
        let ben_id = guests[0].0.me.id.clone();
        run_until(&mut host, &mut host_editor, &mut guests, |_, guests| guests[1].0.chat.len() == 1 && guests[1].0.presence.contains_key(&ben_id) && guests[1].0.presence.contains_key("host"));
        assert_eq!((guests[1].0.chat[0].name.as_str(), guests[1].0.chat[0].text.as_str()), ("Ben", "Cut the gull?"));
        let (mut dee, _) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Dee").unwrap();
        assert_eq!(dee.chat.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["Cut the gull?"]);
        dee.update(&mut Editor::new(host_editor.script.clone()));
        dee.end();

        // A change the old host never gets to confirm still reaches whoever takes over.
        guests[1].1.set_caret(Pos { block: 2, offset: 11 }, false);
        guests[1].1.insert(" Late.");
        guests[1].0.update(guests[1].1);
        assert!(host.end());
        let started = Instant::now();
        while !(ben.is_host() && ben.people.len() == 2 && cal.moving.is_none() && !cal.is_host() && cal.pending.is_empty() && cal_editor.script == ben_editor.script && ben_editor.script.blocks[2].text == "Cal's line. Late.") {
            assert!(started.elapsed() < Duration::from_secs(20), "the session did not move to Ben");
            ben.update(&mut ben_editor);
            cal.update(&mut cal_editor);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(cal.people.iter().map(|person| person.name.as_str()).collect::<Vec<_>>(), vec!["Ben", "Cal"]);
        assert_eq!(cal.chat.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["Cut the gull?"]);

        ben_editor.set_caret(Pos { block: 1, offset: 0 }, false);
        ben_editor.insert("Big ");
        cal_editor.set_caret(Pos { block: 2, offset: 0 }, false);
        cal_editor.insert("CAL: ");
        let started = Instant::now();
        while !(ben_editor.script.blocks[1].text == "Big Waves." && ben_editor.script.blocks[2].text.starts_with("CAL: ") && cal_editor.script == ben_editor.script) {
            assert!(started.elapsed() < Duration::from_secs(10), "the new host and its guest did not settle");
            ben.update(&mut ben_editor);
            cal.update(&mut cal_editor);
            std::thread::sleep(Duration::from_millis(20));
        }

        // Leaving again hands the session on once more; the last writer out just ends it.
        assert!(ben.end());
        let started = Instant::now();
        while !cal.is_host() {
            assert!(started.elapsed() < Duration::from_secs(10), "Cal did not take over");
            cal.update(&mut cal_editor);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!cal.end());
    }

    #[test]
    fn fast_typing_on_both_sides_comes_out_whole() {
        let context = egui::Context::default();
        let blocks = vec![Block { id: 1, ..Block::new(ACTION, "Waves.") }];
        let mut host_editor = Editor::new(Script { blocks, ..Script::default() });
        let _port = PORT_IN_USE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut host = host_on_port(&context, &mut host_editor);
        let Role::Host(hosting) = &host.role else { unreachable!() };
        let code = hosting.code.clone();
        let (mut ben, script) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Ben").unwrap();
        let mut ben_editor = Editor::new(script);
        ben_editor.set_caret(Pos { block: 0, offset: 6 }, false);
        host_editor.set_caret(Pos { block: 0, offset: 0 }, false);
        for (step, letter) in " Ben was here.".chars().enumerate() {
            ben_editor.insert(&letter.to_string());
            ben.update(&mut ben_editor);
            if let Some(mine) = "Ana: ".chars().nth(step) {
                host_editor.insert(&mine.to_string());
            }
            if step % 3 == 0 {
                host.update(&mut host_editor);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut guests = [(&mut ben, &mut ben_editor)];
        run_until(&mut host, &mut host_editor, &mut guests, |host, guests| host.script.blocks[0].text == "Ana: Waves. Ben was here." && guests[0].1.script == host.script && guests[0].0.pending.is_empty());
        assert_eq!(guests[0].1.caret, Pos { block: 0, offset: 25 });
        host.end();
    }

    fn scribble(seed: &mut u64, editor: &mut Editor) {
        let mut roll = |limit: usize| {
            *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((*seed >> 33) as usize) % limit.max(1)
        };
        let block = roll(editor.script.blocks.len());
        let offset = roll(editor.script.blocks[block].len() + 1);
        editor.set_caret(Pos { block, offset }, false);
        match roll(14) {
            12 => {
                let note = format!("note {}", roll(1000));
                editor.edit_script(|script| if script.notes.len() < 3 { script.notes.push(note) } else { script.notes[0] = note });
            }
            13 => {
                let (name, scenes) = (format!("NAME{}", roll(5)), roll(2) == 0);
                editor.edit_script(|script| {
                    script.character_voices.insert(name, "Zira".into());
                    script.options.scene_numbers = scenes;
                });
            }
            0..=4 => editor.insert(["sea ", "x", "Mara. ", "é"][roll(4)]),
            5 | 6 => editor.erase(false),
            7 => editor.erase(true),
            8 => editor.enter(),
            9 => editor.undo(),
            10 => {
                let to = roll(editor.script.blocks.len());
                editor.select(Pos { block: block.min(to), offset: 0 }, Pos { block: block.max(to), offset: 0 });
                editor.erase(false);
            }
            _ => editor.insert("one\ntwo"),
        }
    }

    #[test]
    fn random_edits_from_three_writers_end_up_identical() {
        let _port = PORT_IN_USE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for round in 0..6u64 {
            let context = egui::Context::default();
            let blocks = (1..=6).map(|id| Block { id, ..Block::new(ACTION, "The beam sweeps the water.") }).collect();
            let mut host_editor = Editor::new(Script { blocks, ..Script::default() });
            let mut host = host_on_port(&context, &mut host_editor);
            let Role::Host(hosting) = &host.role else { unreachable!() };
            let code = hosting.code.clone();
            let (mut ben, script) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Ben").unwrap();
            let mut ben_editor = Editor::new(script);
            let (mut cal, script) = join_while_hosting(&context, &mut host, &mut host_editor, &code, "Cal").unwrap();
            let mut cal_editor = Editor::new(script);
            let mut seed = 0x5eed + round;
            for step in 0..150 {
                scribble(&mut seed, &mut host_editor);
                scribble(&mut seed, &mut ben_editor);
                scribble(&mut seed, &mut cal_editor);
                if step % 2 == 0 {
                    host.update(&mut host_editor);
                }
                if step % 3 != 0 {
                    ben.update(&mut ben_editor);
                }
                cal.update(&mut cal_editor);
                if step % 10 == 0 {
                    std::thread::sleep(Duration::from_millis(3));
                }
            }
            let started = Instant::now();
            let mut calm = 0;
            while calm < 15 {
                host.update(&mut host_editor);
                ben.update(&mut ben_editor);
                cal.update(&mut cal_editor);
                let settled = ben_editor.script == host_editor.script && cal_editor.script == host_editor.script && ben.pending.is_empty() && cal.pending.is_empty();
                calm = if settled { calm + 1 } else { 0 };
                assert!(started.elapsed() < Duration::from_secs(15), "round {round} did not settle");
                std::thread::sleep(Duration::from_millis(10));
            }
            let ids: Vec<u32> = host_editor.script.blocks.iter().map(|block| block.id).collect();
            let unique: std::collections::HashSet<u32> = ids.iter().copied().collect();
            assert_eq!(ids.len(), unique.len(), "round {round} has paragraphs sharing an id");
            assert!(host_editor.script.blocks.iter().all(|block| block.styles.len() == block.text.chars().count()));
            host.end();
        }
    }

    #[test]
    fn sealed_messages_open_only_with_the_same_code_and_direction() {
        let (guest, offer) = exchange("12345678", false);
        let (host, answer) = exchange(" 12345678 ", true);
        let key = Key::try_from(guest.finish(&answer).unwrap()).unwrap();
        assert_eq!(Key::try_from(host.finish(&offer).unwrap()).unwrap(), key);
        let sealed = seal(&key, TO_HOST, b"hello");
        assert_eq!(open(&key, TO_HOST, &sealed).as_deref(), Some(&b"hello"[..]));
        assert!(open(&key, TO_GUEST, &sealed).is_none());
        assert!(!sealed.contains("hello"));
        let (wrong, wrong_offer) = exchange("00000000", false);
        let (host, answer) = exchange("12345678", true);
        let (mine, theirs) = (host.finish(&wrong_offer).unwrap(), wrong.finish(&answer).unwrap());
        assert_ne!(mine, theirs);
    }

    #[test]
    fn too_many_wrong_codes_lock_the_guesser_out() {
        let _port = PORT_IN_USE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let context = egui::Context::default();
        let mut host_editor = Editor::new(Script { blocks: vec![Block { id: 1, ..Block::new(ACTION, "One.") }], ..Script::default() });
        let mut host = host_on_port(&context, &mut host_editor);
        let Role::Host(hosting) = &host.role else { unreachable!() };
        let code = hosting.code.clone();
        let mut answers = Vec::new();
        for _ in 0..=FREE_TRIES {
            answers.push(join_while_hosting(&context, &mut host, &mut host_editor, "00000000", "Eve").err().unwrap());
        }
        assert!(answers[..FREE_TRIES as usize].iter().all(|answer| answer == "That code is not right."));
        assert!(answers[FREE_TRIES as usize].starts_with("Too many wrong codes"));
        assert!(join_while_hosting(&context, &mut host, &mut host_editor, &code, "Ben").err().unwrap().starts_with("Too many wrong codes"));
        assert_eq!(host.people.len(), 1);
        host.end();
    }

    #[test]
    fn addresses_get_the_default_port() {
        assert_eq!(with_port("192.168.1.20"), "192.168.1.20:7448");
        assert_eq!(with_port("http://192.168.1.20:9000/"), "192.168.1.20:9000");
    }
}

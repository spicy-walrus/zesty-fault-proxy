//! A declared local port that forwards to a server of yours, a database or any other (docs/spec/01-rules.md, "Ports"). zesty
//! reads nothing of what goes over it, so it holds nothing back: what the app writes there is written.
//!
//! So where it may lead is guarded. An upstream on this computer is free. Any other, and a port that listens beyond this
//! computer, need a person's allow at the terminal: neither a rules file nor the API nor an agent can give it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use tokio::net::{TcpListener, TcpStream};

use crate::flows::NewFlow;
use crate::proxy::Shared;
use crate::rules::{Hang, Listen, Port};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

/// A port that is open, and where it leads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Forward {
    pub name: String,
    /// The address it listens on, with the port that it got.
    pub listen: String,
    pub upstream: String,
}

/// A forward whose listener is there, and not yet served.
pub struct Bound {
    forward: Forward,
    /// The address as the rules file says it, which is what a person allows: port 0 stands for any.
    declared: SocketAddr,
    listener: TcpListener,
}

const ALLOWED: &str = "ports-allowed";
/// So many connections are open through one port at once. It bounds a ring of ports that lead to each other, also over two
/// sessions; a database takes some hundred.
pub const MOST_OPEN: usize = 256;

/// What a person has allowed, a line each: `upstream HOST:PORT` or `listen ADDRESS:PORT -> HOST:PORT`.
pub fn allowed(dir: &Path) -> Result<Vec<String>> {
    let path = dir.join(ALLOWED);
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        read => Ok(read.with_context(|| format!("read {}", path.display()))?.lines().map(str::to_string).collect()),
    }
}

/// Only by a person's own hand: the command.
pub fn allow(dir: &Path, line: &str, on: bool) -> Result<()> {
    crate::private::folder(dir).with_context(|| format!("create {}", dir.display()))?;
    let _held = crate::private::hold(dir)?;
    let mut lines = allowed(dir)?;
    lines.retain(|l| l != line);
    if on {
        lines.push(line.to_string());
    }
    crate::private::write(&dir.join(ALLOWED), &lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}

/// The host and port of an upstream, as `HOST:PORT` or `[V6]:PORT`.
pub fn upstream_parts(upstream: &str) -> Option<(&str, u16)> {
    let (host, port) = upstream.rsplit_once(':')?;
    let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    let port = port.parse().ok().filter(|p| *p != 0)?;
    (!host.is_empty() && !host.contains(char::is_whitespace) && !host.contains('/') && !host.contains('@')).then_some((host, port))
}

/// Where it listens. A number alone is this computer only.
pub fn listen_addr(listen: &Listen) -> Option<SocketAddr> {
    match listen {
        Listen::Port(port) => Some((Ipv4Addr::LOCALHOST, *port).into()),
        Listen::At(at) => at.parse().ok(),
    }
}

fn is_here(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// Whether a port that listens on `at` may lead to `upstream`. Asked when it is opened, and again for each connection.
fn may(dir: &Path, at: SocketAddr, upstream: &str) -> Result<(), String> {
    let allows = |line: String| allowed(dir).is_ok_and(|a| a.contains(&line));
    // A listen allow is for the server it names: whoever reaches the port reaches that one and no other.
    if !at.ip().is_loopback() && !allows(format!("listen {at} -> {upstream}")) {
        return Err(format!("{at} is open to the network, and whoever reaches it reaches {upstream}. Only a person allows it, at their terminal: zesty-fault-proxy ports allow --listen {at} {upstream}"));
    }
    if upstream_parts(upstream).is_some_and(|(host, _)| is_here(host)) || allows(format!("upstream {upstream}")) {
        return Ok(());
    }
    Err(format!("{upstream} isn't on this computer, and a port holds nothing back: what the app writes there is written. Only a person allows it, at their terminal: zesty-fault-proxy ports allow {upstream}"))
}

/// Why this port isn't opened.
fn refused(dir: &Path, port: &Port) -> Option<String> {
    let (Some(at), Some((host, to))) = (listen_addr(&port.listen), upstream_parts(&port.upstream)) else { return Some("listen or upstream isn't an address".into()) };
    if at.port() == to && is_here(host) {
        return Some(format!("it would forward to itself, on port {to}"));
    }
    may(dir, at, &port.upstream).err()
}

/// Listens for each of them, or says why one can't and keeps none.
pub async fn bind(dir: &Path, ports: &[Port]) -> Result<Vec<Bound>, String> {
    let mut bound = Vec::new();
    for port in ports {
        if let Some(why) = refused(dir, port) {
            return Err(format!("port {}: {why}", port.name));
        }
        let at = listen_addr(&port.listen).ok_or("listen isn't an address")?;
        let listener = TcpListener::bind(at).await.map_err(|e| format!("port {}: can't listen on {at}: {e}", port.name))?;
        let got = listener.local_addr().map_err(|e| e.to_string())?;
        bound.push(Bound { forward: Forward { name: port.name.clone(), listen: got.to_string(), upstream: port.upstream.clone() }, declared: at, listener });
    }
    Ok(bound)
}

impl Bound {
    /// Serves it for the session `instance`, until the handle is aborted.
    pub fn serve(self, shared: Arc<Shared>, instance: u64) -> (Forward, tokio::task::AbortHandle) {
        let Self { forward, declared, listener } = self;
        let told = forward.clone();
        let task = tokio::spawn(async move {
            let places = Arc::new(tokio::sync::Semaphore::new(MOST_OPEN));
            loop {
                let (app, _) = crate::proxy::accept(&listener).await;
                let place = places.clone().try_acquire_owned().ok();
                tokio::spawn(connection(app, told.clone(), declared, place, shared.clone(), instance));
            }
        });
        (forward, task.abort_handle())
    }
}

/// The session is still there.
fn there(shared: &Shared, instance: u64) -> bool {
    shared.sessions.lock().is_ok_and(|mut s| s.by_instance_mut(instance).is_some())
}

/// Its row, written however the connection ends: bytes that went up may have been a write.
struct Row {
    shared: Arc<Shared>,
    instance: u64,
    id: u64,
    started: Instant,
    /// The outcome it was recorded with, and the one it has by now.
    from: &'static str,
    to: &'static str,
    up: u64,
    down: u64,
}

impl Drop for Row {
    fn drop(&mut self) {
        if let Ok(mut sessions) = self.shared.sessions.lock() {
            let passed = crate::flows::Passed { up_bytes: self.up, down_bytes: self.down };
            sessions.carried(self.instance, self.id, self.started, (self.from, self.to), passed);
        }
    }
}

/// What an open connection is subject to, asked again for each piece and in between.
struct Open {
    name: String,
    seen: std::collections::HashMap<u64, bool>,
    fault: Option<crate::engine::PortFault>,
    /// Since when that fault has had this connection, and the bytes from the server by then.
    since: Instant,
    base: u64,
    /// The last time that anything came, either way.
    last: Instant,
    /// Nothing goes on any more: a `hang` took it. Only its end is left.
    swallows: Option<u64>,
    row: Option<Row>,
}

/// What to do with what is here now.
#[derive(Default)]
struct Now {
    close: bool,
    swallow: bool,
    latency: Duration,
    up_rate: Option<u64>,
    down_rate: Option<u64>,
    /// Bytes from the server that may still pass.
    room: Option<u64>,
}

impl Open {
    /// `came`: bytes have just come, from either side.
    fn now(&mut self, shared: &Shared, instance: u64, came: bool) -> Now {
        let quiet = self.last.elapsed();
        if came {
            self.last = Instant::now();
        }
        if !there(shared, instance) {
            return Now { close: true, ..Default::default() };
        }
        let fault = shared.decide_port(instance, &self.name, false, &mut self.seen);
        if fault.as_ref().map(|f| f.arm) != self.fault.as_ref().map(|f| f.arm) {
            (self.since, self.base) = (Instant::now(), self.row.as_ref().map_or(0, |r| r.down));
            if let (Some(f), Some(row), Ok(mut sessions)) = (&fault, &self.row, shared.sessions.lock()) {
                sessions.met_by(instance, row.id, &f.id);
            }
            self.fault = fault;
        }
        // What a hang held is never sent on: when it ends, the connection does.
        if let Some(arm) = self.swallows {
            let broken = self.fault.as_ref().is_some_and(|f| f.tcp.refuse.is_some() || f.tcp.cut.is_some());
            let over = broken || !shared.still_holds(instance, arm);
            return Now { close: over, swallow: !over, ..Default::default() };
        }
        let Some((arm, tcp)) = self.fault.as_ref().map(|f| (f.arm, f.tcp.clone())) else { return Now::default() };
        let mut now = Now::default();
        let down = self.row.as_ref().map_or(0, |r| r.down);
        let mut says = |to| {
            if let Some(row) = &mut self.row {
                row.to = to;
            }
        };
        if tcp.refuse.is_some() {
            says("failed:cut");
            now.close = true;
        }
        match tcp.hang {
            Some(Hang::Idle(i)) if came && quiet >= Duration::from_millis(i.idle_ms) => now.swallow = true,
            Some(Hang::Now(_)) => now.swallow = true,
            _ => {}
        }
        if now.swallow {
            says("failed:hang");
            self.swallows = Some(arm);
        }
        if let Some(ms) = tcp.latency_ms {
            says("throttled");
            now.latency = Duration::from_millis(ms);
        }
        if let Some(t) = &tcp.throttle {
            says("throttled");
            let rate = |kbps: Option<u64>| kbps.map(crate::rules::kbps_to_bytes_per_sec);
            (now.up_rate, now.down_rate) = (rate(t.up_kbps), rate(t.down_kbps));
        }
        if let Some(c) = &tcp.cut {
            let idle = c.idle_ms.is_some_and(|ms| (if came { quiet } else { self.last.elapsed() }) >= Duration::from_millis(ms));
            let late = c.after_ms.is_some_and(|ms| self.since.elapsed() >= Duration::from_millis(ms));
            now.room = c.after_bytes.map(|most| (self.base + most).saturating_sub(down));
            if idle || late {
                says("failed:cut");
                now.close = true;
            }
        }
        now
    }
}

/// The pieces that are on their way to the app and not there yet.
const ON_THE_WAY: usize = 1024;
const PIECE: usize = 4096;

/// Carries a connection both ways, as what holds for it now says, until either side ends it or a fault does.
/// `first`: what the app sent while it was held.
async fn carry(app: &mut TcpStream, server: &mut TcpStream, open: &std::sync::Mutex<Open>, shared: &Shared, instance: u64, first: Vec<u8>) {
    let ask = |came: bool| open.lock().map_or_else(|_| Now { close: true, ..Default::default() }, |mut o| o.now(shared, instance, came));
    let passed = |up: u64, down: u64| {
        if let Ok(mut o) = open.lock()
            && let Some(row) = &mut o.row
        {
            row.up += up;
            row.down += down;
        }
    };
    let (mut from_app, mut to_app) = app.split();
    let (mut from_server, mut to_server) = server.split();
    // Up: read, wait for the rate, send. Nothing is read ahead, so an app that left has little left to go on.
    let upward = async {
        let mut due = tokio::time::Instant::now();
        let mut piece = first;
        loop {
            if piece.is_empty() {
                piece.resize(PIECE, 0);
                let n = from_app.read(&mut piece).await?;
                piece.truncate(n);
            }
            if piece.is_empty() {
                // It has said all it will. Where a fault holds things back that is all there is to hear of its leaving, and
                // nothing goes on after that. (A database's client doesn't shut one half and wait.)
                let now = ask(false);
                if !now.swallow && now.latency.is_zero() && now.down_rate.is_none() {
                    to_server.shutdown().await?;
                    return Ok::<_, std::io::Error>(false);
                }
                return Ok(true);
            }
            let now = ask(true);
            if now.close {
                return Ok(true);
            }
            if !now.swallow {
                if let Some(rate) = now.up_rate {
                    due = due.max(tokio::time::Instant::now()) + Duration::from_micros((piece.len() as u64).saturating_mul(1_000_000) / rate.max(1));
                    tokio::time::sleep_until(due).await;
                    // Asked again: a hang, or a cut, may have come while it waited.
                    let then = ask(false);
                    if then.close {
                        return Ok(true);
                    }
                    if then.swallow {
                        piece.clear();
                        continue;
                    }
                }
                to_server.write_all(&piece).await?;
                passed(piece.len() as u64, 0);
            }
            piece.clear();
        }
    };
    let (queue, mut queued) = tokio::sync::mpsc::channel::<(tokio::time::Instant, Vec<u8>)>(ON_THE_WAY);
    // Its end is the queue's end.
    let reader = async move {
        loop {
            let mut piece = vec![0; PIECE];
            let Ok(n @ 1..) = from_server.read(&mut piece).await else { break };
            piece.truncate(n);
            if queue.send((tokio::time::Instant::now(), piece)).await.is_err() {
                break;
            }
        }
        drop(queue);
    };
    // Down: each piece in its turn, as late as the fault says now, and never before the one ahead of it.
    let downward = async {
        let mut due = tokio::time::Instant::now();
        while let Some((came, piece)) = queued.recv().await {
            let (picked, mut fresh) = (tokio::time::Instant::now(), true);
            loop {
                // Asked again while it waits: a latency that was undone holds nothing back.
                let now = ask(std::mem::take(&mut fresh));
                if now.close {
                    return Ok(true);
                }
                let mut at = due.max(came + now.latency);
                if let Some(rate) = now.down_rate {
                    at = at.max(picked) + Duration::from_micros((piece.len() as u64).saturating_mul(1_000_000) / rate.max(1));
                }
                let left = at.saturating_duration_since(tokio::time::Instant::now());
                if left.is_zero() {
                    break;
                }
                tokio::time::sleep(left.min(Duration::from_millis(50))).await;
            }
            due = tokio::time::Instant::now();
            let now = ask(false);
            if now.close {
                return Ok(true);
            }
            if now.swallow {
                continue;
            }
            let room = now.room.map_or(piece.len(), |r| usize::try_from(r).unwrap_or(usize::MAX).min(piece.len()));
            to_app.write_all(&piece[..room]).await?;
            passed(0, room as u64);
            if room < piece.len() {
                if let Ok(mut o) = open.lock()
                    && let Some(row) = &mut o.row
                {
                    row.to = "failed:cut";
                }
                return Ok(true);
            }
        }
        to_app.shutdown().await?;
        Ok::<_, std::io::Error>(false)
    };
    // What comes due while nothing is sent: a cut by time or silence, a fault that was armed, a session that ended.
    let watch = async {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if ask(false).close {
                return;
            }
        }
    };
    tokio::pin!(upward, downward, watch, reader);
    let (mut up_over, mut read_over) = (false, false);
    loop {
        tokio::select! {
            () = &mut watch => return,
            () = &mut reader, if !read_over => read_over = true,
            done = &mut upward, if !up_over => match done {
                Ok(false) => up_over = true,
                _ => return,
            },
            // Down is done: closed, broken, or all of the server's has arrived and the app has said its last.
            done = &mut downward => {
                if matches!(done, Ok(false)) && !up_over {
                    let _ = (&mut upward).await;
                }
                return;
            }
        }
    }
}

async fn connection(mut app: TcpStream, forward: Forward, declared: SocketAddr, place: Option<tokio::sync::OwnedSemaphorePermit>, shared: Arc<Shared>, instance: u64) {
    let started = Instant::now();
    let listen = forward.listen.rsplit(':').next().and_then(|p| p.parse().ok());
    let flow = NewFlow { host: forward.name.clone(), port: listen, to: Some(forward.upstream.clone()), unread: true, ..Default::default() };
    let record = |outcome: &str, reason: Option<String>| shared.record(instance, NewFlow { outcome: outcome.into(), reason, ..flow.clone() }, started);
    // Counted before anything is decided: a retry storm is made of the refused ones.
    if let Ok(mut sessions) = shared.sessions.lock()
        && let Some(s) = sessions.by_instance_mut(instance)
    {
        s.engine.note_connection(&forward.name, started);
    }
    // Accepted just before its session ended: the server hears nothing of it.
    if !there(&shared, instance) {
        return;
    }
    // Asked for each connection: an allow that was taken back holds from the next one on.
    if let Err(why) = may(&shared.config.config_dir, declared, &forward.upstream) {
        record("failed:refuse", Some(why));
        return;
    }
    // Held to the end of it.
    let Some(_place) = place else {
        record("failed:refuse", Some(format!("closed, as {MOST_OPEN} connections are open through this port at once. Ports that lead to each other do that")));
        return;
    };
    let mut head = Vec::new();
    let mut seen = Default::default();
    let (mut row, mut held_by, mut outcome) = (None, None, "tunnelled");
    let met = shared.decide_port(instance, &forward.name, true, &mut seen);
    if let Some(met) = &met
        && let Some(fault) = met.tcp.at_the_start()
    {
        let flow = NewFlow { rule: Some(met.id.clone()), ..flow.clone() };
        let held = crate::engine::Held { id: met.id.clone(), arm: met.arm, fault };
        // Records the row, and holds the connection as long as its fault says. None: nothing of it goes on.
        // A restart armed while it is held ends it too: it is closed, never connected.
        let judged = std::sync::Mutex::new(std::mem::take(&mut seen));
        let unbroken = || {
            let newer = judged.lock().ok().and_then(|mut seen| shared.decide_port(instance, &forward.name, false, &mut seen));
            !newer.is_some_and(|f| f.tcp.refuse.is_some() || f.tcp.cut.is_some())
        };
        let Some(its) = crate::proxy::meet(&mut app, &mut head, &shared, (instance, unbroken), &held, flow, started).await else { return };
        seen = judged.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
        (row, held_by, outcome) = (its, Some(met.arm), if held.fault.throttle.is_some() { "throttled" } else { "tunnelled" });
    }
    let mut server = match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(&forward.upstream)).await {
        Ok(Ok(server)) => server,
        _ => {
            match (row, shared.sessions.lock()) {
                // A faulted one has its row already.
                (Some(id), Ok(mut sessions)) => sessions.finish(instance, id, started, outcome, "upstream-error"),
                _ => {
                    record("upstream-error", None);
                }
            }
            return;
        }
    };
    // Connecting can take long: the app may have left meanwhile, or the fault been undone.
    if let Some(arm) = held_by
        && (!shared.still_holds(instance, arm) || !crate::unread::there(&mut app, &mut head))
    {
        if let (Some(id), Ok(mut sessions)) = (row, shared.sessions.lock()) {
            sessions.finish(instance, id, started, outcome, "abandoned");
        }
        return;
    }
    let _ = (app.set_nodelay(true), server.set_nodelay(true));
    let id = row.or_else(|| shared.record(instance, NewFlow { outcome: "tunnelled".into(), rule: met.as_ref().map(|m| m.id.clone()), ..flow.clone() }, started));
    let row = id.map(|id| Row { shared: shared.clone(), instance, id, started, from: outcome, to: outcome, up: 0, down: 0 });
    let open = std::sync::Mutex::new(Open { name: forward.name.clone(), seen, fault: met, since: Instant::now(), base: 0, last: Instant::now(), swallows: None, row });
    carry(&mut app, &mut server, &open, &shared, instance, head).await;
}

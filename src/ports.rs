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
use crate::rules::{Listen, Port};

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
    listener: TcpListener,
}

const ALLOWED: &str = "ports-allowed";

/// What a person has allowed, a line each: `upstream HOST:PORT` or `listen ADDRESS:PORT`.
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

fn may_reach(dir: &Path, upstream: &str) -> Result<(), String> {
    let here = upstream_parts(upstream).is_some_and(|(host, _)| is_here(host));
    if here || allowed(dir).is_ok_and(|a| a.iter().any(|l| l.strip_prefix("upstream ") == Some(upstream))) {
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
    if !at.ip().is_loopback() && !allowed(dir).is_ok_and(|a| a.iter().any(|l| l.strip_prefix("listen ") == Some(&at.to_string()))) {
        return Some(format!("{at} is open to the network, and whoever reaches it reaches {}. Only a person allows it, at their terminal: zesty-fault-proxy ports allow --listen {at}", port.upstream));
    }
    may_reach(dir, &port.upstream).err()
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
        let at = listener.local_addr().map_err(|e| e.to_string())?;
        bound.push(Bound { forward: Forward { name: port.name.clone(), listen: at.to_string(), upstream: port.upstream.clone() }, listener });
    }
    Ok(bound)
}

impl Bound {
    /// Serves it for the session `instance`, until the handle is aborted.
    pub fn serve(self, shared: Arc<Shared>, instance: u64) -> (Forward, tokio::task::AbortHandle) {
        let Self { forward, listener } = self;
        let told = forward.clone();
        let task = tokio::spawn(async move {
            loop {
                let (app, _) = crate::proxy::accept(&listener).await;
                tokio::spawn(connection(app, told.clone(), shared.clone(), instance));
            }
        });
        (forward, task.abort_handle())
    }
}

/// The session is still there.
fn there(shared: &Shared, instance: u64) -> bool {
    shared.sessions.lock().is_ok_and(|mut s| s.by_instance_mut(instance).is_some())
}

/// Its row, written however the connection ends.
struct Row {
    shared: Arc<Shared>,
    instance: u64,
    id: Option<u64>,
    started: Instant,
    up: Arc<std::sync::atomic::AtomicU64>,
    down: Arc<std::sync::atomic::AtomicU64>,
}

impl Drop for Row {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering::SeqCst;
        if let (Some(id), Ok(mut sessions)) = (self.id, self.shared.sessions.lock()) {
            let passed = crate::flows::Passed { up_bytes: self.up.load(SeqCst), down_bytes: self.down.load(SeqCst) };
            sessions.carried(self.instance, id, self.started, ("tunnelled", "tunnelled"), passed);
        }
    }
}

async fn connection(mut app: TcpStream, forward: Forward, shared: Arc<Shared>, instance: u64) {
    let started = Instant::now();
    let listen = forward.listen.rsplit(':').next().and_then(|p| p.parse().ok());
    let flow = NewFlow { host: forward.name.clone(), port: listen, to: Some(forward.upstream.clone()), unread: true, ..Default::default() };
    let record = |outcome: &str, reason: Option<String>| shared.record(instance, NewFlow { outcome: outcome.into(), reason, ..flow.clone() }, started);
    // Asked for each connection: an allow that was taken back holds from the next one on.
    if let Err(why) = may_reach(&shared.config.config_dir, &forward.upstream) {
        record("failed:refuse", Some(why));
        return;
    }
    let mut head = Vec::new();
    let (mut met, mut row) = (None, None);
    if let Some(held) = shared.decide_port(instance, &forward.name, started) {
        let flow = NewFlow { rule: Some(held.id.clone()), ..flow.clone() };
        // Records the row, and holds the connection as long as its fault says. None: nothing of it goes on.
        let Some(its) = crate::proxy::meet(&mut app, &mut head, &shared, instance, &held, flow, started).await else { return };
        (row, met) = (its, Some(held));
    }
    let mut server = match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(&forward.upstream)).await {
        Ok(Ok(server)) => server,
        _ => {
            match (row, shared.sessions.lock()) {
                // A faulted one has its row already.
                (Some(id), Ok(mut sessions)) => {
                    sessions.finish(instance, id, started, "tunnelled", "upstream-error");
                    sessions.finish(instance, id, started, "throttled", "upstream-error");
                }
                _ => {
                    record("upstream-error", None);
                }
            }
            return;
        }
    };
    let _ = (app.set_nodelay(true), server.set_nodelay(true));
    // Connecting can take long: the app may have left meanwhile, or the fault been undone.
    if let Some(held) = &met
        && (!shared.still_holds(instance, held.arm) || !crate::unread::there(&mut app, &mut head))
    {
        if let (Some(id), Ok(mut sessions)) = (row, shared.sessions.lock()) {
            sessions.finish(instance, id, started, "tunnelled", "abandoned");
            sessions.finish(instance, id, started, "throttled", "abandoned");
        }
        return;
    }
    // A slowed or cut one writes its own row down; every other gets one that does.
    let mut carried = met.as_ref().filter(|h| h.fault.breaks()).map(|h| crate::proxy::Carrying::new(&shared, instance, row, started, &h.fault));
    let mut up = crate::unread::Meter::new(None, None);
    let mut down = crate::unread::Meter::new(None, None);
    let _row = carried.is_none().then(|| Row { id: row.or_else(|| record("tunnelled", None)), shared: shared.clone(), instance, started, up: up.passed(), down: down.passed() });
    let gone = async {
        while there(&shared, instance) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let (up, down, until) = match &mut carried {
        Some(c) => (&mut c.up, &mut c.down, c.until),
        None => (&mut up, &mut down, None),
    };
    let cut = tokio::select! {
        cut = crate::unread::carry(&mut app, &mut server, up, down, until, &head) => cut,
        () = gone => false,
    };
    if cut && let Some(c) = &carried {
        c.cut();
    }
}

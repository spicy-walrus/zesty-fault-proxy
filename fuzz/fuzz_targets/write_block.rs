//! The write block: a request, from any app, against rules from any file, with nothing in `allow_writes`. No write to a target may
//! then reach the real server, whatever its method, path, query and headers are, and whatever rule matches it.
#![no_main]

use std::time::Instant;

use fault_proxy::engine::{Decision, Engine, Request};
use fault_proxy::rules::{Action, FailKind, parse};
use libfuzzer_sys::fuzz_target;

const HOSTS: [&str; 4] = ["api.example.com", "a.example.org", "API.EXAMPLE.COM.", "other.example.net"];

fuzz_target!(|text: &str| {
    // The request's method, host (one of a few, by a digit), path, query and one header, a line each; then the rules.
    let mut lines = text.splitn(6, '\n');
    let (Some(method), Some(host), Some(path), Some(query), Some(header), Some(rules)) = (lines.next(), lines.next(), lines.next(), lines.next(), lines.next(), lines.next()) else {
        return;
    };
    let Ok(mut document) = parse(rules) else { return };
    document.allow_writes.clear();
    let Ok(mut engine) = Engine::new(&document, 1, Instant::now()) else { return };
    engine.write_block = true;
    let host = HOSTS[host.len() % HOSTS.len()];
    let headers: Vec<(String, String)> = header.split_once(':').map(|(k, v)| (k.to_ascii_lowercase(), v.to_string())).into_iter().collect();
    let request = Request { host, method, path, query: (!query.is_empty()).then_some(query), headers: &headers, body: None, body_len: 0 };
    let writes = !["GET", "HEAD", "OPTIONS", "WEBSOCKET"].iter().any(|safe| safe.eq_ignore_ascii_case(method));
    let target = engine.has_target(host);
    // Twice, as a rule with `after` or `times` answers the second one differently.
    for _ in 0..2 {
        let decision = engine.decide(&request, Instant::now());
        if !(writes && target) {
            continue;
        }
        let reaches = match &decision {
            Decision::Forward => true,
            Decision::Rule { action, .. } => match action {
                Action::Respond(_) | Action::Block(_) => false,
                Action::Fail(fail) => matches!(fail.kind, FailKind::Truncate | FailKind::SlowBody | FailKind::Cut),
                _ => true,
            },
            Decision::Blocked | Decision::NotAllowedThere { .. } | Decision::Question { .. } => false,
        };
        assert!(!reaches, "a write gets through: {decision:?}");
    }
});

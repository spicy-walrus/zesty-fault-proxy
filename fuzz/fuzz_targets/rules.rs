//! A rules document: written by a person or an agent, and shared between people. Beside "no panic": the same answer twice, and a
//! document that is taken is taken again, and means the same, after it was written out.
#![no_main]

use std::time::Instant;

use fault_proxy::engine::Engine;
use fault_proxy::rules::parse;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let first = parse(text);
    assert_eq!(format!("{first:?}"), format!("{:?}", parse(text)));
    let Ok(document) = first else { return };
    let written = serde_json::to_string(&document).expect("what was read can be written");
    let again = parse(&written).unwrap_or_else(|e| panic!("taken once and not again: {e:?}\n{written}"));
    assert_eq!(document, again);
    let _ = Engine::new(&document, 1, Instant::now());
});

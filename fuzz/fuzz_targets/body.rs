//! A server's JSON body, as a rule rewrites it and as it is masked before it is kept. Beside "no panic": the same answer twice, JSON
//! comes out, no value under a name that is to be masked is left, and masking again changes nothing.
#![no_main]

use fault_proxy::capture::redact_json;
use fault_proxy::proxy::rewrite_body;
use fault_proxy::rules::Rewrite;
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

const NAME: &str = "zzsecret";

fn masked(v: &Value) {
    match v {
        Value::Object(map) => map.iter().for_each(|(k, v)| if k.to_ascii_lowercase().contains(NAME) { assert_eq!(v, "[redacted]", "under {k:?}") } else { masked(v) }),
        Value::Array(all) => all.iter().for_each(masked),
        _ => {}
    }
}

fuzz_target!(|text: &str| {
    // The body, then a line with the rule's `rewrite`, as JSON.
    let (body, rule) = text.rsplit_once('\n').unwrap_or((text, "{}"));
    if let Ok(rewrite) = serde_json::from_str::<Rewrite>(rule) {
        let first = rewrite_body(body.as_bytes(), &rewrite).map_err(|e| e.to_string());
        assert_eq!(first, rewrite_body(body.as_bytes(), &rewrite).map_err(|e| e.to_string()));
        if let Ok(out) = first
            && rewrite.changes_body()
        {
            serde_json::from_slice::<Value>(&out).expect("JSON comes out");
        }
    }
    let keys = [NAME.to_string()];
    if let Some((kept, _)) = redact_json(body.as_bytes(), &keys) {
        masked(&kept.value());
        let (again, _) = redact_json(kept.text().as_bytes(), &keys).expect("what was kept is JSON");
        assert_eq!(again.text(), kept.text());
    }
});

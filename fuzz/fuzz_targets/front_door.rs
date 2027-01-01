//! The first bytes of a connection: a TLS hello, a plain request, a CONNECT. Read before anything is known of who sends them.
//! Beside "no panic": what is found in the beginning of the bytes is still found, the same, when the rest is there.
#![no_main]

use fault_proxy::proxy::parse_connect;
use fault_proxy::sniff::{HostWatch, PlainHttp, half, plain_http, tls_handshake, tls_sni};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let Some((&cut, data)) = input.split_first() else { return };
    let begun = &data[..usize::from(cut) * data.len() / 256];
    if let Some(name) = tls_sni(begun) {
        assert_eq!(tls_sni(data).as_ref(), Some(&name));
    }
    let (hello, complete) = tls_handshake(data);
    assert!(hello.len() <= data.len());
    if tls_handshake(begun).1 {
        assert!(complete);
    }
    if let PlainHttp::Host(host) = plain_http(begun) {
        assert_eq!(plain_http(data), PlainHttp::Host(host));
    }
    if let Some((host, port, used)) = parse_connect(begun) {
        assert!(used <= begun.len());
        assert_eq!(parse_connect(data), Some((host, port, used)));
    }
    half(data);
    fault_proxy::ca_page::wants_ca(data);
    fault_proxy::ca_page::wants_ca_at_gateway(data);
    // In two pieces the same host as in one.
    let (a, b) = data.split_at(begun.len());
    let whole = HostWatch::default().find(data, |_| true);
    let mut watch = HostWatch::default();
    assert_eq!(watch.find(a, |_| true).or_else(|| watch.find(b, |_| true)), whole);
});

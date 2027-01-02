//! A phone's DNS questions and a resolver's answers, both from outside. Beside "no panic": our own answer is no longer than the question
//! and one record, and answers the very question that was asked.
#![no_main]

use fault_proxy::sniff::{dns_address, dns_found, dns_own_answer, dns_qname, dns_truncated};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let Some((&cut, data)) = input.split_first() else { return };
    let (query, answer) = data.split_at(usize::from(cut) * data.len() / 256);
    let name = dns_qname(query);
    dns_found(query, answer);
    for ours in [dns_own_answer(query), dns_address(query, [192, 0, 2, 1].into(), 30), dns_truncated(query)].into_iter().flatten() {
        assert!(ours.len() <= query.len() + 16, "{} for {}", ours.len(), query.len());
        assert_eq!(ours[..2], query[..2]);
        assert_eq!(dns_qname(&ours), name);
    }
});

//! A phone's TCP, as it comes out of the tunnel, into our copy of `ipstack`: segments in any order, with any flags, windows and
//! acknowledgements, while the server sends too. Every byte, either way, is the one that belongs at its place, so beside "no panic" the
//! server side must read just the phone's bytes, in order, with none twice and none made up; whatever is sent or sent again to the phone
//! must be the server's bytes for that sequence number; and that must stay within a bound.
#![no_main]

use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use etherparse::{IpNumber, Ipv4Header, TcpHeader};
use ipstack::{IpStack, IpStackConfig, IpStackStream};
use libfuzzer_sys::fuzz_target;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, ReadBuf};
use tokio::sync::mpsc;

/// The tunnel: one packet at each read, as a TUN device gives them.
struct Device {
    from_phone: mpsc::UnboundedReceiver<Vec<u8>>,
    to_phone: mpsc::UnboundedSender<Vec<u8>>,
}

impl AsyncRead for Device {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        match self.from_phone.poll_recv(cx) {
            Poll::Ready(Some(packet)) => {
                buf.put_slice(&packet[..packet.len().min(buf.remaining())]);
                Poll::Ready(Ok(()))
            }
            _ => Poll::Pending,
        }
    }
}

impl AsyncWrite for Device {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        let _ = self.to_phone.send(buf.to_vec());
        Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

const PHONE_FIRST: u32 = 0xffff_ff00; // close to where the numbers begin again
const SYN: u8 = 0x02;
const SERVED: u32 = 20_000;

fn byte_at(offset: u32) -> u8 {
    (offset.wrapping_mul(31) >> 3) as u8
}

fn segment(flags: u8, seq: u32, ack: u32, window: u16, payload: &[u8]) -> Vec<u8> {
    let mut tcp = TcpHeader::new(40000, 443, seq, window);
    (tcp.fin, tcp.syn, tcp.rst, tcp.psh, tcp.ack, tcp.urg) = (flags & 1 != 0, flags & SYN != 0, flags & 4 != 0, flags & 8 != 0, flags & 16 != 0, flags & 32 != 0);
    tcp.acknowledgment_number = ack;
    let ip = Ipv4Header::new((tcp.header_len() + payload.len()) as u16, 64, IpNumber::TCP, [10, 0, 0, 2], [192, 0, 2, 1]).expect("short enough");
    tcp.checksum = tcp.calc_checksum_ipv4(&ip, payload).expect("short enough");
    let mut out = Vec::new();
    ip.write(&mut out).expect("into memory");
    tcp.write(&mut out).expect("into memory");
    out.extend_from_slice(payload);
    out
}

async fn run(input: &[u8]) {
    let (phone, from_phone) = mpsc::unbounded_channel();
    let (to_phone, mut heard) = mpsc::unbounded_channel();
    let mut stack = IpStack::new(IpStackConfig::default(), Device { from_phone, to_phone });
    let (read_to, mut read) = mpsc::unbounded_channel();
    let accept = tokio::spawn(async move {
        while let Ok(IpStackStream::Tcp(stream)) = stack.accept().await {
            let read_to = read_to.clone();
            let (mut stream, mut out) = tokio::io::split(stream);
            tokio::spawn(async move {
                let data: Vec<u8> = (0..SERVED).map(byte_at).collect();
                let _ = tokio::time::timeout(Duration::from_secs(15), out.write_all(&data)).await;
            });
            tokio::spawn(async move {
                let (mut all, mut buf) = (Vec::new(), [0u8; 4096]);
                while let Ok(Ok(n @ 1..)) = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
                    all.extend_from_slice(&buf[..n]);
                    assert!(all.len() <= 1 << 20, "more than was ever sent");
                }
                let _ = read_to.send(all);
            });
        }
    });
    let send = |packet| drop(phone.send(packet));
    send(segment(SYN, PHONE_FIRST, 0, 65535, &[]));
    let Some(syn_ack) = heard.recv().await else { return };
    let theirs = u32::from_be_bytes(syn_ack[24..28].try_into().expect("a TCP header")).wrapping_add(1);
    let first = PHONE_FIRST.wrapping_add(1);
    send(segment(16, first, theirs, 65535, &[]));
    let mut highest = 0u32;
    // Seven bytes make a segment: flags, where it begins (around the highest so far), length, acknowledgement and window.
    for op in input.chunks_exact(7).take(64) {
        let offset = highest.saturating_add_signed(i32::from(i16::from_be_bytes([op[1], op[2]])) % 3000);
        let len = u32::from(op[3]) * 6;
        let payload: Vec<u8> = (offset..offset + len).map(byte_at).collect();
        let ack = theirs.wrapping_add(u32::from(op[4]) * 100);
        let flags = op[0] & 0x3f & !SYN;
        send(segment(flags, first.wrapping_add(offset), ack, u16::from_be_bytes([op[5], op[6]]), &payload));
        highest = highest.max(offset + len);
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_secs(20)).await;
    accept.abort();
    let mut to_phone = 0;
    while let Ok(packet) = heard.try_recv() {
        let from = 20 + usize::from(packet[32] >> 4) * 4;
        let offset = u32::from_be_bytes(packet[24..28].try_into().expect("a TCP header")).wrapping_sub(theirs);
        for (at, got) in packet[from..].iter().enumerate() {
            let at = offset.wrapping_add(at as u32);
            assert!(at < SERVED, "a byte at {at}, past all that the server sent");
            assert_eq!(*got, byte_at(at), "to the phone, at {at}");
        }
        to_phone += packet.len() - from;
        assert!(to_phone <= 8 << 20, "sent again without an end");
    }
    if let Ok(all) = read.try_recv() {
        assert!(all.len() <= highest as usize);
        for (at, got) in all.iter().enumerate() {
            assert_eq!(*got, byte_at(at as u32), "at {at} of {}", all.len());
        }
    }
}

fuzz_target!(|input: &[u8]| {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().expect("a runtime");
    runtime.block_on(run(input));
});

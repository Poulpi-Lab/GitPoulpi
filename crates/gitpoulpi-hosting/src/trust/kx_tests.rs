//! What the real transport puts on the wire: the key exchange groups it
//! offers with `general.post_quantum_tls` on, off and changed while the
//! transport lives, and what several servers negotiate with it. Loopback
//! only. `--nocapture` prints the figures (the size of the first message
//! included).

use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{HandshakeKind, NamedGroup, ProtocolVersion, ServerConfig, SupportedProtocolVersion};

use super::fixtures::{SELF, SELF_KEY, SELF_SPKI};
use super::tls::{set_policy, TlsPolicy};
use crate::http::{post_quantum_tls, set_post_quantum_tls};
use crate::http::{HttpRequest, HttpTransport, ReqwestTransport};

const X25519MLKEM768: u16 = 0x11ec;
const X25519: u16 = 0x001d;
const SECP256R1: u16 = 0x0017;
const SECP384R1: u16 = 0x0018;

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([b[at], b[at + 1]]))
}

/// (supported groups, key share groups) of a ClientHello TLS record.
fn groups_of(record: &[u8]) -> (Vec<u16>, Vec<u16>) {
    assert_eq!((record[0], record[5]), (22, 1), "a ClientHello record");
    let mut at = 5 + 4 + 2 + 32;
    at += 1 + usize::from(record[at]);
    at += 2 + u16_at(record, at);
    at += 1 + usize::from(record[at]);
    at += 2;
    let (mut groups, mut shares) = (Vec::new(), Vec::new());
    while at < record.len() {
        let (kind, len) = (u16_at(record, at), u16_at(record, at + 2));
        let body = &record[at + 4..at + 4 + len];
        match kind {
            10 => {
                groups = body[2..]
                    .chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect()
            }
            51 => {
                let mut i = 2;
                while i < body.len() {
                    shares.push(u16_at(body, i) as u16);
                    i += 4 + u16_at(body, i + 2);
                }
            }
            _ => {}
        }
        at += 4 + len;
    }
    (groups, shares)
}

/// Name, groups the server accepts, protocol versions it accepts.
type Case = (
    &'static str,
    Option<&'static [NamedGroup]>,
    &'static [&'static SupportedProtocolVersion],
);

struct Seen {
    hello: Vec<u8>,
    group: Option<NamedGroup>,
    version: Option<ProtocolVersion>,
    kind: Option<HandshakeKind>,
}

/// One request of `transport` to a loopback server limited to `groups`
/// (`None`: all the provider's defaults, the hybrid group included) and
/// `versions`.
async fn visit(
    transport: &ReqwestTransport,
    groups: Option<&[NamedGroup]>,
    versions: &[&'static SupportedProtocolVersion],
) -> Seen {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    if let Some(wanted) = groups {
        provider.kx_groups.retain(|g| wanted.contains(&g.name()));
        assert_eq!(provider.kx_groups.len(), wanted.len());
    }
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(bytes(SELF))],
            PrivatePkcs8KeyDer::from(bytes(SELF_KEY)).into(),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        sock.set_read_timeout(Some(std::time::Duration::from_secs(20)))
            .unwrap();
        let mut hello = vec![0u8; 5];
        sock.read_exact(&mut hello).unwrap();
        let len = u16_at(&hello, 3);
        hello.resize(5 + len, 0);
        sock.read_exact(&mut hello[5..]).unwrap();
        let mut tls = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut replay = Cursor::new(hello.clone());
        while (replay.position() as usize) < hello.len() {
            tls.read_tls(&mut replay).unwrap();
        }
        tls.process_new_packets().unwrap();
        let mut stream = rustls::Stream::new(&mut tls, &mut sock);
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0u8; 1];
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 4\r\nconnection: close\r\n\r\npong")
            .unwrap();
        stream.conn.send_close_notify();
        stream.flush().unwrap();
        Seen {
            hello,
            group: tls.negotiated_key_exchange_group().map(|g| g.name()),
            version: tls.protocol_version(),
            kind: tls.handshake_kind(),
        }
    });
    let reply = transport
        .send(HttpRequest::get(format!("https://kx.localhost:{port}/")))
        .await
        .unwrap();
    assert_eq!((reply.status, reply.body.as_str()), (200, "pong"));
    server.join().unwrap()
}

/// The groups of the whole run: what a ClientHello offers, in order.
fn offered(pq: bool) -> Vec<u16> {
    let classical = [X25519, SECP256R1, SECP384R1];
    if pq {
        [X25519MLKEM768].into_iter().chain(classical).collect()
    } else {
        classical.to_vec()
    }
}

/// Every server kind, against the transport in its current state.
async fn survey(transport: &ReqwestTransport, pq: bool) {
    let all = rustls::ALL_VERSIONS;
    static TLS12: &[&SupportedProtocolVersion] = &[&rustls::version::TLS12];
    let cases: [Case; 5] = [
        ("modern server", None, all),
        ("X25519 only", Some(&[NamedGroup::X25519]), all),
        ("P-256 only", Some(&[NamedGroup::secp256r1]), all),
        ("P-384 only", Some(&[NamedGroup::secp384r1]), all),
        ("TLS 1.2, X25519", Some(&[NamedGroup::X25519]), TLS12),
    ];
    let mut seen = Vec::new();
    for (name, groups, versions) in cases {
        let s = visit(transport, groups, versions).await;
        let (groups_offered, shares) = groups_of(&s.hello);
        println!(
            "post-quantum {pq}, {name}: ClientHello record {} bytes, groups {groups_offered:04x?}, \
             key shares {shares:04x?}, negotiated {:?} {:?} {:?}",
            s.hello.len(),
            s.version.unwrap(),
            s.group,
            s.kind.unwrap(),
        );
        assert_eq!(groups_offered, offered(pq), "{name}: the offered groups");
        // The key share is only checked on the first request: rustls then
        // remembers the group a host settled on and shares just that next time.
        if seen.is_empty() {
            assert_eq!(shares.contains(&X25519MLKEM768), pq, "the hybrid key share");
        }
        seen.push(s);
    }
    // The server's own preference picks among what the client offers.
    if pq {
        assert_eq!(seen[0].group, Some(NamedGroup::X25519MLKEM768));
    } else {
        let group = seen[0].group.unwrap();
        assert!(
            [
                NamedGroup::X25519,
                NamedGroup::secp256r1,
                NamedGroup::secp384r1
            ]
            .contains(&group),
            "a classical group, not {group:?}"
        );
    }
    assert_eq!(seen[1].group, Some(NamedGroup::X25519));
    assert_eq!(seen[2].group, Some(NamedGroup::secp256r1));
    assert_eq!(seen[3].group, Some(NamedGroup::secp384r1));
    assert_eq!(seen[4].version, Some(ProtocolVersion::TLSv1_2));
    assert_eq!(seen[4].group, Some(NamedGroup::X25519));
}

/// One test: the setting is process-wide, so the states must not interleave.
#[tokio::test]
async fn the_hybrid_group_is_offered_first_when_on_and_left_out_when_off() {
    set_policy(
        "kx.localhost",
        Some(TlsPolicy::Tofu {
            spki: SELF_SPKI.into(),
        }),
    );
    assert!(post_quantum_tls(), "on until a program says otherwise");
    let kept = ReqwestTransport::new().unwrap();
    survey(&kept, true).await;
    // Changed while `kept` lives: its next request follows, no restart.
    set_post_quantum_tls(false);
    survey(&kept, false).await;
    // A transport built while it is off starts off.
    survey(&ReqwestTransport::new().unwrap(), false).await;
    set_post_quantum_tls(true);
    survey(&kept, true).await;
    set_policy("kx.localhost", None);
}

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use eravon_chain::attest::{fetch, Attested};
use eravon_chain::transport::Tls;

const ROOT_PEM: &[u8] = include_bytes!("fixtures/tls-root-cert.pem");
const ROOT_CERT: &[u8] = include_bytes!("fixtures/tls-root-cert.der");
const ROOT_KEY: &[u8] = include_bytes!("fixtures/tls-root-key.pk8.der");
const PENDING: &[u8] = b"{\"messages\":[{\"status\":\"pending_confirmations\",\"attestation\":\"PENDING\",\"message\":\"0x\",\"cctpVersion\":2}]}";

#[test]
fn the_root_given_by_roots_is_the_one_the_attestation_fetch_trusts() {
    let cert = rustls_pki_types::CertificateDer::from(ROOT_CERT.to_vec());
    let key = rustls_pki_types::PrivateKeyDer::try_from(ROOT_KEY.to_vec()).expect("key");
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    let port = listener.local_addr().expect("addr").port();
    let cfg = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("versions")
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)
            .expect("cert"),
    );
    let server = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().expect("accept");
        let mut conn = rustls::ServerConnection::new(cfg).expect("server");
        let mut tls = rustls::Stream::new(&mut conn, &mut sock);
        let mut head = Vec::new();
        let mut one = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            match tls.read(&mut one) {
                Ok(0) | Err(_) => break,
                Ok(_) => head.push(one[0]),
            }
        }
        let _ = tls.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", PENDING.len()).as_bytes());
        let _ = tls.write_all(PENDING);
        let _ = tls.flush();
        conn.send_close_notify();
        let _ = rustls::Stream::new(&mut conn, &mut sock).flush();
        String::from_utf8_lossy(&head).to_string()
    });
    Tls::with_pem_roots(ROOT_PEM).expect("roots");
    let got = fetch(&format!("https://localhost:{port}"), 0, "0xab");
    let asked = server.join().expect("server");
    assert!(asked.starts_with("GET /v2/messages/0?transactionHash=0xab "), "{asked}");
    assert_eq!(got, Attested::Pending, "victim: a person behind a proxy that re-signs with its own root, given by --roots, whose claim can never fetch its attestation");
}

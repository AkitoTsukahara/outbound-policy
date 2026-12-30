//! Run only via scripts/test-isolated.sh in a fresh Linux network namespace.
mod common;
use common::*;
use outbound_policy_core::ReasonCode::{self, *};
use outbound_policy_guard::*;
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned,
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::Duration,
};

const PUBLIC: &str = "8.0.0.1";
const INTERNAL: &str = "10.1.1.2";
const DENIED: &str = "10.1.1.1";
const TIMEOUT: Duration = Duration::from_secs(3);

fn bounded(socket: &TcpStream) {
    socket.set_read_timeout(Some(TIMEOUT)).unwrap();
    socket.set_write_timeout(Some(TIMEOUT)).unwrap();
}

struct Fixture {
    guard: Guard,
    origin: String,
    server: Arc<ServerConfig>,
    trusted: Arc<ClientConfig>,
    attempts: Vec<SocketAddr>,
    queries: Vec<String>,
}

impl Fixture {
    fn new(port: u16, certificate_name: &str) -> Self {
        let origin = format!("https://api.example:{port}");
        let guard = Guard::new(
            policy("report_only", &origin),
            org(&origin),
            Route::DedicatedDirectHttps,
        )
        .unwrap();
        let cert = rcgen::generate_simple_self_signed(vec![certificate_name.into()]).unwrap();
        let mut roots = RootCertStore::empty();
        roots.add(cert.cert.der().clone()).unwrap();
        // Test-only provider for ephemeral fixture certificates, no production traffic.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let server = ServerConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.cert.der().clone()],
                rustls::pki_types::PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der())
                    .into(),
            )
            .unwrap();
        let trusted = ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Self {
            guard,
            origin,
            server: server.into(),
            trusted: trusted.into(),
            attempts: vec![],
            queries: vec![],
        }
    }

    // A deliberately small test adapter: GET /, no redirect, proxy, pool or retry.
    fn get(
        &mut self,
        url: &str,
        answer: Answer,
        now: u64,
        wrong_peer: bool,
    ) -> Result<u16, ReasonCode> {
        let plan = self.guard.plan(
            "app",
            "GET",
            url,
            url,
            |name| {
                self.queries.push(name.to_owned());
                answer
            },
            || Some(now),
        )?;
        let peer = plan.peer();
        let host = plan.url().host_str().unwrap().to_owned();
        let port = peer.port();
        self.attempts.push(peer);
        let socket = TcpStream::connect_timeout(&peer, TIMEOUT).map_err(|_| ConnectionFailed)?;
        bounded(&socket);
        let mut actual = socket.peer_addr().unwrap();
        if wrong_peer {
            actual.set_port(0);
        }
        let connection = plan.connected(actual)?;
        let mut tls =
            ClientConnection::new(self.trusted.clone(), host.clone().try_into().unwrap()).unwrap();
        let mut socket = socket;
        tls.complete_io(&mut socket).map_err(|_| TlsFailed)?;
        let mut stream = StreamOwned::new(tls, socket);
        connection.before_send(&self.guard, Some(now))?;
        write!(
            stream,
            "GET / HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
        )
        .map_err(|_| DeliveryUnknown)?;
        stream.flush().map_err(|_| DeliveryUnknown)?;
        let mut status = String::new();
        BufReader::new(stream)
            .read_line(&mut status)
            .map_err(|_| DeliveryUnknown)?;
        status
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or(DeliveryUnknown)
    }

    // Exactly one accept. Count plaintext only after certificate exchange.
    fn roundtrip(
        &mut self,
        listener: &TcpListener,
        response: String,
        expected: Result<u16, ReasonCode>,
    ) {
        let before = self.attempts.len();
        let queries = self.queries.len();
        let address = listener.local_addr().unwrap();
        let server = self.server.clone();
        let port = address.port();
        let bytes = thread::scope(|scope| {
            let handler = scope.spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                bounded(&socket);
                let mut tls = StreamOwned::new(ServerConnection::new(server).unwrap(), socket);
                let mut bytes = Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") {
                    let mut buf = [0; 512];
                    match tls.read(&mut buf) {
                        Ok(0) | Err(_) => return bytes,
                        Ok(n) => bytes.extend_from_slice(&buf[..n]),
                    }
                }
                assert_eq!(tls.conn.server_name(), Some("api.example"));
                assert_eq!(
                    bytes,
                    format!(
                        "GET / HTTP/1.1\r\nHost: api.example:{port}\r\nConnection: close\r\n\r\n"
                    )
                    .as_bytes()
                );
                if !response.is_empty() {
                    tls.write_all(response.as_bytes()).unwrap();
                    tls.flush().unwrap();
                }
                bytes
            });
            let result = self.get(
                &self.origin.clone(),
                answers(&[&address.ip().to_string()]),
                9,
                expected == Err(PeerMismatch),
            );
            assert_eq!(result, expected);
            handler.join().unwrap()
        });
        assert_eq!(&self.queries[queries..], ["api.example."]);
        assert_eq!(&self.attempts[before..], [address]);
        assert_eq!(
            bytes.is_empty(),
            matches!(expected, Err(PeerMismatch | TlsFailed))
        );
        println!(
            "result={expected:?} resolve=1 connect=1 accept=1 http={}",
            usize::from(!bytes.is_empty())
        );
    }
}

fn no_accept(listener: &TcpListener) {
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
#[ignore = "requires scripts/test-isolated.sh"]
fn g01_to_g14_one_shot_https() {
    assert_eq!(std::env::var("ISOLATED_GUARD_TEST").as_deref(), Ok("1"));
    let public = TcpListener::bind((PUBLIC, 0)).unwrap();
    let port = public.local_addr().unwrap().port();
    let private = TcpListener::bind((INTERNAL, port)).unwrap();
    let trap = TcpListener::bind((DENIED, port)).unwrap();
    let mut f = Fixture::new(port, "api.example");
    let origin = f.origin.clone();
    let ok = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
    f.roundtrip(&public, ok.into(), Ok(200));
    // Independent next lookup returns a protected IP. Never try the old connection.
    assert_eq!(
        f.get(&origin, answers(&[DENIED]), 9, false),
        Err(AddressForbidden)
    );
    assert_eq!(f.queries.len(), 2);
    assert_eq!(f.attempts.len(), 1);
    // No listener on the first address. Never fall back to the second.
    assert_eq!(
        f.get(&origin, answers(&["8.0.0.2", PUBLIC]), 9, false),
        Err(ConnectionFailed)
    );
    assert_eq!(f.attempts.len(), 2);
    assert_eq!(
        f.attempts[1],
        SocketAddr::new("8.0.0.2".parse().unwrap(), port)
    );
    f.roundtrip(&private, ok.into(), Ok(200));
    let before = f.attempts.len();
    for (answer, reason) in [
        (answers(&[INTERNAL]), ExceptionExpired),
        (answers(&[PUBLIC, DENIED]), AddressForbidden),
        (Answer::Incomplete, DnsIncomplete),
    ] {
        assert_eq!(f.get(&origin, answer, 10, false), Err(reason));
    }
    assert_eq!(f.attempts.len(), before);
    f.roundtrip(&public, String::new(), Err(PeerMismatch));
    Fixture::new(port, "other.example").roundtrip(&public, String::new(), Err(TlsFailed));
    f.roundtrip(&public, String::new(), Err(DeliveryUnknown));
    for (status, location) in [
        (301, "/again"),
        (302, "https://next.example"),
        (303, "http://api.example"),
        (307, "https://blocked.example"),
        (308, origin.as_str()),
    ] {
        f.roundtrip(
            &public,
            format!(
                "HTTP/1.1 {status} Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n"
            ),
            Ok(status),
        );
    }
    let before = f.attempts.len();
    let queries = f.queries.len();
    assert_eq!(
        f.get("https://blocked.example", answers(&[DENIED]), 9, false),
        Err(AddressForbidden)
    );
    assert_eq!(
        f.get("http://api.example", answers(&[PUBLIC]), 9, false),
        Err(TransportUnsupported)
    );
    assert_eq!(f.queries.len(), queries);
    assert_eq!(
        f.get("https://next.example", answers(&[DENIED]), 9, false),
        Err(AddressForbidden)
    );
    assert_eq!(f.attempts.len(), before);
    for listener in [&public, &private, &trap] {
        no_accept(listener);
    }
    println!("denied connect=0 accept=0 http=0");
}

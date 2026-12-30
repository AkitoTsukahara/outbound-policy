//! Real sockets in a fresh Linux network namespace. No external routes.
use hickory_proto::{
    op::{Message, ResponseCode},
    rr::{
        Name, RData, Record, RecordType,
        rdata::{A, AAAA, CNAME, SOA},
    },
};
use outbound_policy_core::{
    Policy,
    ReasonCode::{self, *},
};
use outbound_policy_guard::{Exception, Organization, Route, diagnostics::Diagnostics};
use outbound_policy_https::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::Duration,
};
use tokio_rustls::rustls::{self, ServerConfig, ServerConnection, StreamOwned};

const PUBLIC: &str = "8.0.0.1";
const PRIVATE: &str = "10.1.1.2";
const IPV6: &str = "2400::1";
const LIMIT: Duration = Duration::from_secs(3);

// Linux counts active TCP opens even if nobody accepts the connection.
// The isolated namespace runs this test alone.
fn opens() -> u64 {
    let snmp = std::fs::read_to_string("/proc/net/snmp").unwrap();
    let mut tcp = snmp.lines().filter(|s| s.starts_with("Tcp:"));
    let index = tcp
        .next()
        .unwrap()
        .split_whitespace()
        .position(|f| f == "ActiveOpens")
        .unwrap();
    tcp.next()
        .unwrap()
        .split_whitespace()
        .nth(index)
        .unwrap()
        .parse()
        .unwrap()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dns {
    Public,
    Internal,
    Mixed,
    Dual,
    Refused,
    V6,
    Broken,
    Alias,
    Inconsistent,
}

fn answer(listener: &TcpListener, kind: Dns) -> thread::JoinHandle<()> {
    let listener = listener.try_clone().unwrap();
    thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(LIMIT)).unwrap();
        for family in [RecordType::A, RecordType::AAAA] {
            let mut len = [0; 2];
            s.read_exact(&mut len).unwrap();
            let mut buf = vec![0; u16::from_be_bytes(len) as usize];
            s.read_exact(&mut buf).unwrap();
            let mut response = Message::from_vec(&buf).unwrap().into_response();
            let mut name = response.queries[0].name().clone();
            assert_eq!(name.to_ascii(), "api.example.");
            assert_eq!(response.queries[0].query_type(), family);
            if kind == Dns::Alias || (kind == Dns::Inconsistent && family == RecordType::A) {
                let target = Name::from_ascii("edge.example.").unwrap();
                response.add_answer(Record::from_rdata(
                    name,
                    60,
                    RData::CNAME(CNAME(target.clone())),
                ));
                name = target;
            }
            match family {
                RecordType::A if kind != Dns::V6 => {
                    let ip = match kind {
                        Dns::Internal => PRIVATE,
                        Dns::Refused => "8.0.0.2",
                        _ => PUBLIC,
                    };
                    response.add_answer(Record::from_rdata(
                        name,
                        60,
                        RData::A(A(ip.parse().unwrap())),
                    ));
                }
                RecordType::AAAA if kind == Dns::Broken => {
                    response.metadata.response_code = ResponseCode::ServFail
                }
                RecordType::AAAA
                    if matches!(kind, Dns::Mixed | Dns::V6 | Dns::Dual | Dns::Refused) =>
                {
                    let ip = if kind == Dns::Mixed { "::1" } else { IPV6 };
                    response.add_answer(Record::from_rdata(
                        name,
                        60,
                        RData::AAAA(AAAA(ip.parse().unwrap())),
                    ));
                }
                _ => {
                    let zone = Name::from_ascii("example.").unwrap();
                    let soa = SOA::new(zone.clone(), zone.clone(), 1, 60, 60, 60, 60);
                    response.add_authority(Record::from_rdata(zone, 60, RData::SOA(soa)));
                }
            }
            let bytes = response.to_vec().unwrap();
            s.write_all(&(bytes.len() as u16).to_be_bytes()).unwrap();
            s.write_all(&bytes).unwrap();
        }
    })
}

struct Fixture {
    dns: TcpListener,
    public: TcpListener,
    private: TcpListener,
    v6: TcpListener,
    origin: String,
    root: Vec<u8>,
    server: Arc<ServerConfig>,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let public = TcpListener::bind((PUBLIC, 0)).unwrap();
        let port = public.local_addr().unwrap().port();
        let cert = rcgen::generate_simple_self_signed(vec![name.into()]).unwrap();
        let root = cert.cert.der().to_vec();
        let server = ServerConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![root.clone().into()],
            rustls::pki_types::PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()).into(),
        )
        .unwrap();
        Self {
            dns: TcpListener::bind("127.0.0.1:0").unwrap(),
            public,
            private: TcpListener::bind((PRIVATE, port)).unwrap(),
            v6: TcpListener::bind((IPV6, port)).unwrap(),
            origin: format!("https://api.example:{port}"),
            root,
            server: server.into(),
        }
    }

    fn client(&self, mode: &str, id: &str, exception: bool) -> Result<Client, ReasonCode> {
        let config = serde_json::json!({"schema_version":1,"policy_version":"test","mode":mode,
            "rules":[{"id":"one","effect":"allow","client":"billing","origin":self.origin,"methods":["POST"],"path":"/send"},
                {"id":"deny","effect":"deny","client":"blocked","origin":self.origin,"methods":["POST"]}]});
        let policy = Policy::parse_schema(&config.to_string())
            .unwrap()
            .compile()
            .unwrap();
        let mut org = Organization {
            environment: "test".into(),
            internal: vec![],
            protected: vec![],
            protected_hosts: vec![],
            exceptions: vec![],
        };
        if exception {
            org.exceptions.push(Exception {
                id: "test".into(),
                environment: "test".into(),
                client: "billing".into(),
                origin: self.origin.clone(),
                networks: vec!["10.1.1.2/32".parse().unwrap()],
                purpose: "test".into(),
                owner: "app".into(),
                approver: "admin".into(),
                expires_unix: 4_000_000_000,
            });
        }
        Client::new(
            id,
            policy,
            org,
            Config {
                route: Route::DedicatedDirectHttps,
                resolver: self.dns.local_addr().unwrap(),
                timeout: LIMIT,
                additional_roots_der: vec![self.root.clone()],
            },
        )
    }

    fn serve(&self, listener: &TcpListener, status: u16) -> thread::JoinHandle<()> {
        let listener = listener.try_clone().unwrap();
        let server = self.server.clone();
        let literal = self.origin.starts_with("https://8.0.0.1:");
        thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(LIMIT)).unwrap();
            let port = socket.local_addr().unwrap().port();
            let mut tls = StreamOwned::new(ServerConnection::new(server).unwrap(), socket);
            let mut bytes = vec![];
            while !bytes.ends_with(b"\r\n\r\nmarker-body") {
                let mut buf = [0; 2048];
                match tls.read(&mut buf) {
                    Ok(0) | Err(_) if status == 0 => {
                        assert!(bytes.is_empty());
                        return;
                    }
                    Ok(n) if n > 0 => bytes.extend_from_slice(&buf[..n]),
                    _ => panic!("request incomplete"),
                }
                assert!(bytes.len() < 8192);
            }
            assert_ne!(status, 0);
            assert_eq!(tls.conn.server_name(), (!literal).then_some("api.example"));
            let host = if literal { PUBLIC } else { "api.example" };
            let request = String::from_utf8(bytes).unwrap().to_lowercase();
            assert!(request.starts_with("post /send?token=marker http/1.1\r\n"));
            assert!(request.contains(&format!("\r\nhost: {host}:{port}\r\n")));
            assert!(request.contains("\r\nauthorization: bearer marker\r\n"));
            assert!(request.contains("\r\nconnection: close\r\n"));
            if status == 999 {
                return;
            }
            write!(tls,"HTTP/1.1 {status} Test\r\nLocation: https://denied.example/\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
            tls.flush().unwrap();
        })
    }

    async fn run(
        &self,
        client: &Client,
        dns: Option<Dns>,
        expected: Result<u16, ReasonCode>,
        notification: &str,
    ) {
        let before = opens();
        let resolver = dns.map(|kind| answer(&self.dns, kind));
        let status = match expected {
            Ok(s) => Some(s),
            Err(TlsFailed) => Some(0),
            Err(DeliveryUnknown) => Some(999),
            _ => None,
        };
        let server = status.map(|s| {
            self.serve(
                match dns {
                    Some(Dns::Internal) => &self.private,
                    Some(Dns::V6) => &self.v6,
                    _ => &self.public,
                },
                s,
            )
        });
        let url = format!("{}/send?token=marker", self.origin);
        let mut request = Request::new(Method::Post, &url);
        request.body = Bytes::from_static(b"marker-body");
        request.authorization = Some((&self.origin, HeaderValue::from_static("Bearer marker")));
        let mut report = serde_json::Value::Null;
        let execution = client
            .send(request, &mut Diagnostics::default(), |event| {
                report = serde_json::to_value(event)?;
                Ok::<_, serde_json::Error>(())
            })
            .await;
        assert_eq!(execution.audit, Ok(()));
        let actual = execution.result.map(|response| {
            assert_eq!(response.body, "ok");
            if response.status.is_redirection() {
                assert_eq!(response.headers["location"], "https://denied.example/");
            }
            response.status.as_u16()
        });
        assert_eq!(actual, expected);
        assert!(!report.to_string().contains("marker"));
        assert_eq!(report["notification"], notification);
        if expected == Err(ConnectionFailed) {
            assert_eq!(report["action"], "not_sent");
            assert_eq!(report["guard_decision"], "incomplete");
            assert_eq!(report["outcome"]["failed"], "connection_failed");
        }
        assert_eq!(
            report["action"] == "send",
            expected.is_ok() || expected == Err(DeliveryUnknown)
        );
        if let Some(t) = resolver {
            t.join().unwrap();
        }
        if let Some(t) = server {
            t.join().unwrap();
        }
        let attempts = opens() - before;
        let target_attempts = u64::from(status.is_some() || expected == Err(ConnectionFailed));
        assert_eq!(attempts, u64::from(dns.is_some()) + target_attempts);
        println!(
            "mode={} result={actual:?} dns_tcp={} target_tcp={} notification={notification}",
            report["mode"],
            u8::from(dns.is_some()),
            target_attempts
        );
    }
}

#[tokio::test(flavor = "current_thread")]
#[ignore = "requires scripts/test-isolated.sh"]
async fn public_adapter() {
    assert_eq!(std::env::var("ISOLATED_GUARD_TEST").as_deref(), Ok("1"));
    let f = Fixture::new("api.example");
    for mode in ["discovery", "report_only", "enforce"] {
        let c = f.client(mode, "billing", false).unwrap();
        f.run(&c, Some(Dns::Public), Ok(200), "none").await;
        for kind in [Dns::Internal, Dns::Mixed] {
            f.run(&c, Some(kind), Err(AddressForbidden), "guard_blocked")
                .await;
        }
        for kind in [Dns::Broken, Dns::Inconsistent] {
            f.run(&c, Some(kind), Err(DnsIncomplete), "guard_blocked")
                .await;
        }
        for (id, reason) in [("unlisted", NoMatch), ("blocked", ExplicitDeny)] {
            let c = f.client(mode, id, false).unwrap();
            if mode == "enforce" {
                f.run(&c, None, Err(reason), "policy_violation").await;
            } else {
                f.run(
                    &c,
                    Some(Dns::Public),
                    Ok(200),
                    if mode == "discovery" {
                        "none"
                    } else {
                        "policy_violation"
                    },
                )
                .await;
            }
        }
    }
    let c = f.client("enforce", "billing", true).unwrap();
    f.run(&c, Some(Dns::Internal), Ok(200), "none").await;
    f.run(&c, Some(Dns::V6), Ok(200), "none").await;
    f.run(&c, Some(Dns::Dual), Ok(200), "none").await;
    f.run(
        &c,
        Some(Dns::Refused),
        Err(ConnectionFailed),
        "connection_failed",
    )
    .await;
    let mut literal = Fixture::new(PUBLIC);
    literal.origin = literal.origin.replace("api.example", PUBLIC);
    literal
        .run(
            &literal.client("enforce", "billing", false).unwrap(),
            None,
            Ok(200),
            "none",
        )
        .await;
    for status in [301, 302, 303, 307, 308] {
        f.run(&c, Some(Dns::Alias), Ok(status), "none").await;
    }
    let before = opens();
    let next = c
        .send(
            Request::new(Method::Get, "https://denied.example/"),
            &mut Diagnostics::default(),
            |_| Ok::<_, ()>(()),
        )
        .await;
    assert_eq!(next.result.err(), Some(NoMatch));
    assert_eq!(opens(), before);
    f.run(&c, Some(Dns::Public), Err(DeliveryUnknown), "none")
        .await;
    let bad = Fixture::new("wrong.example");
    bad.run(
        &bad.client("enforce", "billing", false).unwrap(),
        Some(Dns::Public),
        Err(TlsFailed),
        "guard_blocked",
    )
    .await;
    for l in [&f.public, &f.private, &f.v6, &f.dns] {
        l.set_nonblocking(true).unwrap();
        assert_eq!(
            l.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

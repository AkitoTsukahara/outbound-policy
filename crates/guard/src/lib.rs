//! Connection planning for a trusted, one-shot direct HTTPS adapter.
//! No DNS, sockets, clocks or TLS implementation are provided by this crate.
#![forbid(unsafe_code)]

mod address;
pub mod diagnostics;

struct Rejected {
    decision: Decision,
    reason: ReasonCode,
}
use address::contains;
pub use address::{Scope, classify};
use ipnet::IpNet;
use outbound_policy_core::{
    CompiledPolicy, Decision, Mode,
    ReasonCode::{self, *},
    RequestObservation, Resolution, Verdict,
};
use std::{
    collections::BTreeSet,
    net::{IpAddr, SocketAddr},
};
use url::{Host, Url};

/// The adapter must reject unknown routing, proxy requirements, shared
/// connections, resolver overrides and automatic retries or redirects.
#[derive(PartialEq, Eq)]
pub enum Route {
    DedicatedDirectHttps,
    Unsupported,
}

/// A trusted resolver must finish both families, following CNAMEs to terminal
/// addresses. Empty family = authoritative NODATA. Any error is Incomplete.
pub enum Answer {
    Complete {
        a: Vec<std::net::Ipv4Addr>,
        aaaa: Vec<std::net::Ipv6Addr>,
    },
    Incomplete,
}

pub struct Exception {
    pub id: String,
    pub environment: String,
    pub client: String,
    pub origin: String,
    pub networks: Vec<IpNet>,
    pub purpose: String,
    pub owner: String,
    pub approver: String,
    pub expires_unix: u64,
}

pub struct Organization {
    pub environment: String,
    pub protected_hosts: Vec<String>,
    pub protected: Vec<IpNet>,
    pub internal: Vec<IpNet>,
    pub exceptions: Vec<Exception>,
}

pub struct Guard {
    policy: CompiledPolicy,
    org: Organization,
}

fn valid_network(net: &IpNet) -> bool {
    net.addr() == net.network() && net.prefix_len() > 0 && net.addr().to_canonical() == net.addr()
}

fn valid_origin(origin: &str) -> bool {
    origin.starts_with("https://")
        && Url::parse(origin).is_ok_and(|u| {
            u.origin().ascii_serialization() == origin
                && u.port() != Some(0)
                && u.host_str()
                    .is_some_and(|h| !h.ends_with('.') && !h.contains('*'))
        })
}

// The synchronous entry points supply only immediately ready futures.
// Poll once without starting an executor or blocking an existing runtime.
fn immediate<T>(future: impl Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};
    match std::pin::pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => unreachable!("synchronous adapter suspended"),
    }
}

impl Guard {
    /// Organization settings come from a separate trusted administrative source.
    pub fn new(
        policy: CompiledPolicy,
        org: Organization,
        route: Route,
    ) -> Result<Self, ReasonCode> {
        if route != Route::DedicatedDirectHttps {
            return Err(TransportUnsupported);
        }
        let invalid_host = |s: &String| {
            !matches!(Host::parse(s), Ok(Host::Domain(ref name)) if name == s
                && !name.ends_with('.') && !name.contains('*'))
        };
        if org.environment.trim().is_empty()
            || !org.protected.iter().chain(&org.internal).all(valid_network)
            || org.protected_hosts.iter().any(invalid_host)
        {
            return Err(ConfigInvalid);
        }
        let mut ids = BTreeSet::new();
        for e in &org.exceptions {
            if [
                &e.id,
                &e.environment,
                &e.client,
                &e.purpose,
                &e.owner,
                &e.approver,
            ]
            .iter()
            .any(|s| s.trim().is_empty() || s.trim() != s.as_str())
                || !ids.insert(&e.id)
                || !valid_origin(&e.origin)
                || e.owner == e.approver
                || e.networks.is_empty()
                || !e
                    .networks
                    .iter()
                    .all(|net| valid_network(net) && address::internal_subnet(net, &org.internal))
            {
                return Err(ConfigInvalid);
            }
        }
        Ok(Self { policy, org })
    }

    fn scope(&self, ip: IpAddr) -> Scope {
        let ip = ip.to_canonical();
        if contains(&self.org.protected, ip) {
            return Scope::Forbidden;
        }
        match classify(ip) {
            Scope::Public if contains(&self.org.internal, ip) => Scope::Internal,
            scope => scope,
        }
    }

    /// A new request (including any manually submitted redirect) starts here.
    /// Resolve once, then pass only the returned socket address to connect.
    pub fn plan(
        &self,
        client: &str,
        method: &str,
        raw_url: &str,
        adapter_url: &str,
        resolve: impl FnOnce(&str) -> Answer,
        clock: impl FnOnce() -> Option<u64>,
    ) -> Result<Plan<'_>, ReasonCode> {
        immediate(self.assess(
            client,
            method,
            raw_url,
            adapter_url,
            |name| std::future::ready(resolve(&name)),
            clock,
        ))
        .map_err(|failure| failure.reason)
    }

    async fn assess<F: Future<Output = Answer>>(
        &self,
        client: &str,
        method: &str,
        raw_url: &str,
        adapter_url: &str,
        resolve: impl FnOnce(String) -> F,
        clock: impl FnOnce() -> Option<u64>,
    ) -> Result<Plan<'_>, Rejected> {
        let evaluate = |resolution| {
            self.policy.evaluate_with_url(
                &RequestObservation {
                    client,
                    method,
                    raw_url,
                    resolution,
                },
                adapter_url,
            )
        };
        let enforce = self.policy.policy().mode() == Mode::Enforce;
        let mut decision = evaluate(Resolution::NotRun);
        if decision.verdict == Verdict::Invalid || (enforce && decision.verdict == Verdict::Deny) {
            return Err(Rejected {
                reason: decision.reason,
                decision,
            });
        }
        let (url, ips) = match self.resolve(raw_url, resolve).await {
            Ok(resolved) => resolved,
            Err(reason) => return Err(Rejected { decision, reason }),
        };
        if !ips.is_empty() {
            decision = evaluate(Resolution::Complete(&ips));
        }
        let (peer, exception) = match self.authorize(client, &decision, &url, &ips, clock) {
            Ok(authorized) => authorized,
            Err(reason) => return Err(Rejected { decision, reason }),
        };
        Ok(Plan {
            guard: self,
            peer,
            url,
            decision,
            exception,
        })
    }

    async fn resolve<F: Future<Output = Answer>>(
        &self,
        raw_url: &str,
        resolve: impl FnOnce(String) -> F,
    ) -> Result<(Url, Vec<IpAddr>), ReasonCode> {
        let url = Url::parse(raw_url).map_err(|_| InvalidUrl)?;
        if url.scheme() != "https" {
            return Err(TransportUnsupported);
        }
        let ips: Vec<IpAddr> = match url.host().ok_or(InvalidUrl)? {
            Host::Ipv4(ip) => vec![ip.into()],
            Host::Ipv6(ip) => vec![ip.into()],
            Host::Domain(name) => {
                if matches!(
                    name,
                    "localhost"
                        | "metadata.google.internal"
                        | "metadata.goog"
                        | "instance-data.ec2.internal"
                ) || name.ends_with(".localhost")
                    || self.org.protected_hosts.iter().any(|h| h == name)
                {
                    return Err(AddressForbidden);
                }
                let Answer::Complete { a, aaaa } = resolve(format!("{name}.")).await else {
                    return Err(DnsIncomplete);
                };
                a.into_iter()
                    .map(IpAddr::V4)
                    .chain(aaaa.into_iter().map(IpAddr::V6))
                    .collect()
            }
        };
        Ok((url, ips))
    }

    fn authorize(
        &self,
        client: &str,
        decision: &Decision,
        url: &Url,
        ips: &[IpAddr],
        clock: impl FnOnce() -> Option<u64>,
    ) -> Result<(SocketAddr, Option<&Exception>), ReasonCode> {
        let enforce = self.policy.policy().mode() == Mode::Enforce;
        let addr = *ips.first().ok_or(DnsIncomplete)?;
        let scope = self.scope(addr);
        if scope == Scope::Forbidden || ips.iter().any(|ip| self.scope(*ip) != scope) {
            return Err(AddressForbidden);
        }
        if decision.verdict != Verdict::Allow && (enforce || decision.verdict != Verdict::Deny) {
            return Err(decision.reason);
        }
        let exception = if scope == Scope::Internal {
            if decision.verdict != Verdict::Allow {
                return Err(AddressForbidden);
            }
            let origin = url.origin().ascii_serialization();
            let mut matches = self
                .org
                .exceptions
                .iter()
                .filter(|e| {
                    e.environment == self.org.environment
                        && e.client == client
                        && e.origin == origin
                        && ips
                            .iter()
                            .all(|ip| contains(&e.networks, ip.to_canonical()))
                })
                .peekable();
            matches.peek().ok_or(AddressForbidden)?;
            let now = clock().ok_or(ExceptionExpired)?;
            Some(
                matches
                    .filter(|e| now < e.expires_unix)
                    .min_by_key(|e| &e.id)
                    .ok_or(ExceptionExpired)?,
            )
        } else {
            None
        };
        Ok((
            SocketAddr::new(addr.to_canonical(), url.port().unwrap_or(443)),
            exception,
        ))
    }
}

/// Single-use connection plan. The original host remains the TLS identity.
pub struct Plan<'a> {
    guard: &'a Guard,
    peer: SocketAddr,
    url: Url,
    decision: Decision,
    exception: Option<&'a Exception>,
}

impl<'a> Plan<'a> {
    pub fn peer(&self) -> SocketAddr {
        self.peer
    }
    pub fn url(&self) -> &Url {
        &self.url
    }
    pub fn decision(&self) -> &Decision {
        &self.decision
    }
    pub fn exception_id(&self) -> Option<&str> {
        self.exception.map(|e| e.id.as_str())
    }

    /// Call immediately after connect, before starting TLS.
    pub fn connected(self, actual: SocketAddr) -> Result<Connected<'a>, ReasonCode> {
        if actual != self.peer {
            return Err(PeerMismatch);
        }
        Ok(Connected(self))
    }
}

pub struct Connected<'a>(Plan<'a>);

impl Connected<'_> {
    /// After successful certificate verification, check the live configuration
    /// and exception again immediately before writing HTTP bytes.
    pub fn before_send(self, current: &Guard, now: Option<u64>) -> Result<(), ReasonCode> {
        if !std::ptr::eq(self.0.guard, current) {
            return Err(PolicyChanged);
        }
        if let Some(e) = self.0.exception
            && now.is_none_or(|n| n >= e.expires_unix)
        {
            return Err(ExceptionExpired);
        }
        Ok(())
    }
}

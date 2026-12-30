//! Dedicated Tokio HTTPS/1.1 client. One checked connection per request.
#![forbid(unsafe_code)]
mod dns;

use http_body_util::{BodyExt, Full, Limited};
pub use hyper::{HeaderMap, StatusCode, body::Bytes, header::HeaderValue};
use hyper::{
    Uri,
    client::conn::http1,
    header::{AUTHORIZATION, CONNECTION, CONTENT_TYPE, HOST},
};
use hyper_util::rt::TokioIo;
use outbound_policy_core::{
    CompiledPolicy,
    ReasonCode::{self, *},
    report::Report,
    valid_id,
};
use outbound_policy_guard::{
    Guard, Organization, Plan, Route,
    diagnostics::{self, Diagnostics, Execution},
};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::TcpStream,
    time::{Instant, timeout_at},
};
use tokio_rustls::{
    TlsConnector,
    rustls::{self, RootCertStore, pki_types::ServerName},
};
use url::{Host, Position, Url};

/// Administrator-controlled settings. Never construct these from request data.
pub struct Config {
    pub route: Route,
    pub resolver: SocketAddr,
    pub timeout: Duration,
    pub additional_roots_der: Vec<Vec<u8>>,
}

pub struct Client {
    id: String,
    guard: Guard,
    resolver: SocketAddr,
    timeout: Duration,
    tls: TlsConnector,
}

/// Sensitive request. No caller-defined routing, Host, cookies or framing headers.
pub struct Request<'a> {
    pub url: &'a str,
    pub method: Method,
    pub body: Bytes,
    pub content_type: Option<HeaderValue>,
    /// Explicit canonical HTTPS origin and single-request Authorization value.
    pub authorization: Option<(&'a str, HeaderValue)>,
    pub call_site: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
    Options,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Options => "OPTIONS",
        }
    }
}

impl<'a> Request<'a> {
    pub fn new(method: Method, url: &'a str) -> Self {
        Self {
            url,
            method,
            body: Bytes::new(),
            content_type: None,
            authorization: None,
            call_site: None,
        }
    }
}

/// Includes redirects verbatim. Response payloads are never sent to diagnostics.
pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

fn now() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

fn proxy_configured() -> bool {
    std::env::vars_os().any(|(k, v)| {
        !v.is_empty()
            && ["http_proxy", "https_proxy", "all_proxy"]
                .iter()
                .any(|p| k.eq_ignore_ascii_case(p))
    })
}

impl Client {
    pub fn new(
        id: &str,
        policy: CompiledPolicy,
        organization: Organization,
        config: Config,
    ) -> Result<Self, ReasonCode> {
        if proxy_configured() {
            return Err(TransportUnsupported);
        }
        if !valid_id(id)
            || config.timeout.is_zero()
            || config.timeout > Duration::from_secs(300)
            || config.resolver.port() == 0
            || config.resolver.ip().is_unspecified()
            || config.resolver.ip().is_multicast()
        {
            return Err(ConfigInvalid);
        }
        let guard = Guard::new(policy, organization, config.route)?;
        let mut roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        for cert in config.additional_roots_der {
            roots.add(cert.into()).map_err(|_| ConfigInvalid)?;
        }
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(|_| TransportUnsupported)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        tls.alpn_protocols = vec![b"http/1.1".to_vec()];
        tls.resumption = rustls::client::Resumption::disabled();
        Ok(Self {
            id: id.into(),
            guard,
            resolver: config.resolver,
            timeout: config.timeout,
            tls: Arc::new(tls).into(),
        })
    }

    /// Use a Tokio runtime with time and I/O enabled. Cancelling the future
    /// cancels the operation but may leave delivery and audit status unknown.
    pub async fn send<E>(
        &self,
        request: Request<'_>,
        diagnostics: &mut Diagnostics,
        emit: impl FnOnce(&Report<'_>) -> Result<(), E>,
    ) -> Execution<Response> {
        let deadline = Instant::now() + self.timeout;
        let parsed = Url::parse(request.url).ok();
        let observation = diagnostics::Request {
            client: &self.id,
            method: request.method.name(),
            raw_url: request.url,
            adapter_url: parsed.as_ref().map_or("", Url::as_str),
            call_site: request.call_site,
            unix_seconds: now().and_then(|v| i64::try_from(v).ok()).unwrap_or(0),
        };
        diagnostics
            .execute_async(
                &self.guard,
                observation,
                |name| dns::resolve(self.resolver, name, deadline),
                now,
                |plan| self.transmit(plan, request, deadline),
                emit,
            )
            .await
    }

    async fn transmit(
        &self,
        plan: Plan<'_>,
        request: Request<'_>,
        deadline: Instant,
    ) -> Result<Response, ReasonCode> {
        let url = plan.url();
        let identity = match url.host().ok_or(InvalidUrl)? {
            Host::Domain(host) => ServerName::try_from(host.to_owned()).map_err(|_| InvalidUrl)?,
            Host::Ipv4(ip) => ServerName::IpAddress(ip.into()),
            Host::Ipv6(ip) => ServerName::IpAddress(ip.into()),
        };
        let outgoing = build_request(url, request)?;
        let socket = timeout_at(deadline, TcpStream::connect(plan.peer()))
            .await
            .map_err(|_| ConnectionFailed)?
            .map_err(|_| ConnectionFailed)?;
        let checked = plan.connected(socket.peer_addr().map_err(|_| PeerMismatch)?)?;
        let tls = timeout_at(deadline, self.tls.connect(identity, socket))
            .await
            .map_err(|_| TlsFailed)?
            .map_err(|_| TlsFailed)?;
        let (mut sender, connection) = http1::handshake(TokioIo::new(tls))
            .await
            .map_err(|_| TransportUnsupported)?;
        if Instant::now() >= deadline {
            return Err(ConnectionFailed);
        }
        checked.before_send(&self.guard, now())?;
        // Drive exactly this connection, without spawning a detached task.
        let exchange = async {
            let response = sender
                .send_request(outgoing)
                .await
                .map_err(|_| DeliveryUnknown)?;
            let (parts, body) = response.into_parts();
            let body = Limited::new(body, 8 * 1024 * 1024)
                .collect()
                .await
                .map_err(|_| DeliveryUnknown)?
                .to_bytes();
            Ok(Response {
                status: parts.status,
                headers: parts.headers,
                body,
            })
        };
        timeout_at(deadline, async {
            tokio::pin!(exchange);
            tokio::select! {
                result=&mut exchange=>result,
                _=connection=>exchange.await,
            }
        })
        .await
        .map_err(|_| DeliveryUnknown)?
    }
}

fn build_request(
    url: &Url,
    request: Request<'_>,
) -> Result<hyper::Request<Full<Bytes>>, ReasonCode> {
    let target = &url[Position::BeforePath..];
    let uri: Uri = target.parse().map_err(|_| ParserMismatch)?;
    if uri.scheme().is_some()
        || uri.authority().is_some()
        || uri.path() != url.path()
        || uri.query() != url.query()
    {
        return Err(ParserMismatch);
    }
    let authority = &url[Position::BeforeHost..Position::AfterPort];
    let mut builder = hyper::Request::builder()
        .method(request.method.name())
        .uri(uri)
        .header(HOST, authority)
        .header(CONNECTION, "close");
    if let Some(value) = request.content_type {
        builder = builder.header(CONTENT_TYPE, value);
    }
    if let Some((origin, mut value)) = request.authorization {
        if origin != url.origin().ascii_serialization() {
            return Err(InvalidRequest);
        }
        value.set_sensitive(true);
        builder = builder.header(AUTHORIZATION, value);
    }
    builder
        .body(Full::new(request.body))
        .map_err(|_| InvalidRequest)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_origin_form_and_original_authority_reach_hyper() {
        for (input, host) in [
            ("https://BÜCHER.example:443/x?q=a", "xn--bcher-kva.example"),
            ("https://[2001:db8::1]:8443/x?q=a", "[2001:db8::1]:8443"),
        ] {
            let url = Url::parse(input).unwrap();
            let built = build_request(&url, Request::new(Method::Get, input)).unwrap();
            assert_eq!(built.uri(), "/x?q=a");
            assert_eq!(built.headers()[HOST], host);
            assert!(!built.headers().contains_key(AUTHORIZATION));
        }
    }

    #[test]
    fn authorization_requires_the_exact_origin() {
        let input = "https://api.example:8443/";
        let url = Url::parse(input).unwrap();
        let mut request = Request::new(Method::Get, input);
        request.authorization = Some(("https://api.example", HeaderValue::from_static("marker")));
        assert_eq!(build_request(&url, request).err(), Some(InvalidRequest));
    }
}

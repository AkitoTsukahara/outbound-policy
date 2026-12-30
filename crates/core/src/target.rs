use std::net::IpAddr;
use url::{Host, Origin, Url};

pub(crate) struct Target {
    pub origin: Origin,
    pub literal: Option<IpAddr>,
    pub url: Url,
}

pub(crate) fn valid_path(path: &str) -> bool {
    if !path.starts_with('/')
        || path.contains(['?', '#', '\\'])
        || path.split('/').any(|s| matches!(s, "." | ".."))
    {
        return false;
    }
    let mut bytes = path.bytes();
    while let Some(b) = bytes.next() {
        if !b.is_ascii_graphic() {
            return false;
        }
        if b == b'%' {
            let mut hex = || bytes.next().and_then(|c| char::from(c).to_digit(16));
            let (Some(hi), Some(lo)) = (hex(), hex()) else {
                return false;
            };
            if matches!(
                hi * 16 + lo,
                0..=31 | 0x7f | 0x25 | 0x2e | 0x2f | 0x5c | 0x3f | 0x23
            ) {
                return false;
            }
        }
    }
    true
}

fn valid_domain(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl Target {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.contains(['#', '\\']) || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        // Check authority before the URL parser can erase empty ports or credentials.
        let (scheme, rest) = raw.split_once("://")?;
        if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
            return None;
        }
        let authority = rest.split(['/', '?']).next()?;
        if authority.is_empty() || authority.contains(['@', '%', '*']) || authority.ends_with(':') {
            return None;
        }
        let raw_path = rest[authority.len()..].split('?').next()?;
        let path = if raw_path.is_empty() { "/" } else { raw_path };
        if !valid_path(path) {
            return None;
        }
        let url = Url::parse(raw).ok()?;
        if url.port() == Some(0) || url.path() != path {
            return None;
        }
        let literal = match url.host()? {
            Host::Domain(name) if valid_domain(name) => None,
            Host::Ipv4(ip) if authority.split(':').next()? == ip.to_string() => Some(ip.into()),
            Host::Ipv6(ip) => Some(ip.into()),
            _ => return None,
        };
        Some(Self {
            origin: url.origin(),
            literal,
            url,
        })
    }

    pub fn rule_origin(raw: &str) -> Option<Origin> {
        if raw.split_once("://")?.1.contains(['/', '?']) {
            return None;
        }
        Some(Self::parse(raw)?.origin)
    }
}

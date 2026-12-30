use super::{
    target::{Target, valid_path},
    *,
};
use ipnet::IpNet;
use url::Origin;

struct Matcher {
    origin: Origin,
    networks: Vec<IpNet>,
}

/// Immutable, validated policy for offline evaluation.
pub struct CompiledPolicy {
    policy: Policy,
    matchers: Vec<Matcher>,
}

fn method_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn network(value: &str) -> Option<IpNet> {
    let net = if value.contains('/') {
        value.parse::<IpNet>().ok()?
    } else {
        IpNet::from(value.parse::<IpAddr>().ok()?)
    };
    // Do not silently broaden a host address to its enclosing subnet.
    if net.addr() != net.network() {
        return None;
    }
    if let IpAddr::V6(ip) = net.addr()
        && let Some(v4) = ip.to_ipv4_mapped()
    {
        return IpNet::new(v4.into(), net.prefix_len().checked_sub(96)?).ok();
    }
    Some(net)
}

impl Policy {
    /// Validate every rule before making evaluation available.
    pub fn compile(self) -> Result<CompiledPolicy, ConfigError> {
        let mut matchers = Vec::new();
        for (index, rule) in self.rules().iter().enumerate() {
            let invalid = || ConfigError::InvalidRule { index };
            let origin = Target::rule_origin(&rule.origin).ok_or_else(invalid)?;
            if !rule.methods.iter().all(|m| method_token(m)) {
                return Err(invalid());
            }
            if let Some(path) = &rule.path
                && (!valid_path(path) || Target::parse(&format!("{}{path}", rule.origin)).is_none())
            {
                return Err(invalid());
            }
            let networks = rule
                .ips
                .iter()
                .flatten()
                .map(|s| network(s).ok_or_else(invalid))
                .collect::<Result<_, _>>()?;
            matchers.push(Matcher { origin, networks });
        }
        Ok(CompiledPolicy {
            policy: self,
            matchers,
        })
    }
}

impl Decision {
    fn empty(verdict: Verdict, reason: ReasonCode) -> Self {
        Self {
            verdict,
            reason,
            rule_ids: BTreeSet::new(),
        }
    }
}

impl CompiledPolicy {
    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    /// Compare the URL as interpreted by the adapter with the original input.
    /// Callers must independently enforce Host, DNS and transport constraints.
    pub fn evaluate_with_url(
        &self,
        request: &RequestObservation<'_>,
        adapter_url: &str,
    ) -> Decision {
        self.evaluate_inner(request, Some(adapter_url))
    }

    pub fn evaluate(&self, request: &RequestObservation<'_>) -> Decision {
        self.evaluate_inner(request, None)
    }

    fn evaluate_inner(
        &self,
        request: &RequestObservation<'_>,
        adapter_url: Option<&str>,
    ) -> Decision {
        use ReasonCode::*;
        use Verdict::*;
        if !valid_id(request.client) || !method_token(request.method) {
            return Decision::empty(Invalid, InvalidRequest);
        }
        let Some(target) = Target::parse(request.raw_url) else {
            return Decision::empty(Invalid, InvalidUrl);
        };
        if let Some(other) = adapter_url
            && Target::parse(other).is_none_or(|parsed| parsed.url != target.url)
        {
            return Decision::empty(Invalid, ParserMismatch);
        }
        let ips = match (&target.literal, &request.resolution) {
            (Some(ip), Resolution::NotRun) => Some(std::slice::from_ref(ip)),
            (Some(ip), Resolution::Complete([only])) if ip == only => {
                Some(std::slice::from_ref(ip))
            }
            (Some(_), _) => return Decision::empty(Invalid, ParserMismatch),
            (None, Resolution::NotRun) => None,
            (None, Resolution::Complete(addresses)) if !addresses.is_empty() => Some(*addresses),
            _ => return Decision::empty(Invalid, DnsIncomplete),
        };

        let mut allow = BTreeSet::new();
        let mut deny = BTreeSet::new();
        let mut pending = false;
        let mut possible_allow = false;
        for (rule, matcher) in self.policy.rules().iter().zip(&self.matchers) {
            if rule.client != request.client
                || matcher.origin != target.origin
                || !rule.methods.iter().any(|m| m == request.method)
                || rule.path.as_ref().is_some_and(|p| p != target.url.path())
            {
                continue;
            }
            if !matcher.networks.is_empty() {
                let Some(addresses) = ips else {
                    pending = true;
                    possible_allow |= rule.effect == Effect::Allow;
                    continue;
                };
                let covered = |ip: &IpAddr| {
                    matcher
                        .networks
                        .iter()
                        .any(|net| net.contains(&ip.to_canonical()))
                };
                let matches = match rule.effect {
                    Effect::Allow => addresses.iter().all(covered),
                    Effect::Deny => addresses.iter().any(covered),
                };
                if !matches {
                    continue;
                }
            }
            match rule.effect {
                Effect::Allow => allow.insert(rule.id.clone()),
                Effect::Deny => deny.insert(rule.id.clone()),
            };
        }
        if !deny.is_empty() {
            Decision {
                verdict: Deny,
                reason: ExplicitDeny,
                rule_ids: deny,
            }
        } else if pending && (possible_allow || !allow.is_empty()) {
            Decision::empty(Pending, NeedsResolution)
        } else if !allow.is_empty() {
            Decision {
                verdict: Allow,
                reason: ExplicitAllow,
                rule_ids: allow,
            }
        } else {
            Decision::empty(Deny, NoMatch)
        }
    }
}

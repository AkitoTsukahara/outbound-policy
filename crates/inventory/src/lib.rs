//! Offline aggregation of local diagnostic callbacks and saved JSON lines.
#![forbid(unsafe_code)]

mod comparison;
mod output;
mod snapshot;
pub use comparison::{Comparison, Difference, Incompatible};
use outbound_policy_core::{
    CompiledPolicy, Decision, Effect, Mode, ReasonCode, Verdict,
    report::{Action, Destination, GuardDecision, Notification, Outcome, Report},
    valid_id,
};
use outbound_policy_guard::{Scope, classify};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Borrow,
    collections::{BTreeMap, BTreeSet},
};
use url::{Host, Url};

/// Trusted observation metadata, independent of the event stream.
/// Times are Unix seconds in the half-open interval [start, end).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub environment: String,
    pub workload: String,
    pub clients: BTreeSet<String>,
    pub start: i64,
    pub end: i64,
    pub sampling_percent: u8,
    pub dropped: u64,
    pub alias_scope: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidWindow,
    InvalidEvent,
    OutsideWindow,
    PolicyMismatch,
    UnapprovedOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Endpoint {
    PublicOrigin(String),
    LocalAlias(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub struct Key {
    pub client: String,
    pub destination: Endpoint,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Counts {
    pub total: u64,
    pub sent: u64,
    #[serde(default)]
    pub sent_no_match: u64,
    pub blocked: u64,
    #[serde(default)]
    pub connection_failures: u64,
    pub delivery_unknown: u64,
    pub internal_exception: u64,
    pub policy: BTreeMap<ReasonCode, u64>,
    pub guard_blocks: BTreeMap<ReasonCode, u64>,
}

#[derive(Deserialize, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub key: Key,
    pub first_seen: i64,
    pub last_seen: i64,
    pub counts: Counts,
    pub methods: BTreeMap<String, Counts>,
    pub matched_rules: BTreeSet<String>,
    pub(crate) decisions: BTreeMap<String, BTreeSet<Decision>>,
}

#[derive(PartialEq, Eq, Deserialize, Serialize)]
pub struct Draft {
    pub client: String,
    pub origin: String,
    pub methods: BTreeSet<String>,
    pub related_rule_ids: BTreeSet<String>,
    pub path_review_required: bool,
    pub approved: bool,
}

#[derive(Serialize)]
pub struct Inventory {
    schema_version: u32,
    window: Window,
    policy_version: String,
    mode: Mode,
    recorded: u64,
    rejected: u64,
    unattributed: u64,
    connection_failures: u64,
    incomplete: bool,
    rows: Vec<Row>,
    drafts: Vec<Draft>,
    unobserved_allow_ids: BTreeSet<String>,
    #[serde(skip)]
    approved_origins: BTreeSet<String>,
}

pub struct Collector<'a> {
    policy: &'a CompiledPolicy,
    origins: BTreeMap<&'a str, String>,
    window: Window,
    approved_origins: BTreeSet<String>,
    rows: BTreeMap<Key, Row>,
    recorded: u64,
    rejected: u64,
    unattributed: u64,
    connection_failures: u64,
}

fn public_origin(value: &str) -> bool {
    let Ok(url) = Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.origin().ascii_serialization() == value
        && url.port() != Some(0)
        && match url.host() {
            Some(Host::Domain(host)) => {
                host != "localhost"
                    && !host.ends_with(".localhost")
                    && !host.ends_with('.')
                    && !host.contains('*')
            }
            Some(Host::Ipv4(ip)) => classify(ip.into()) == Scope::Public,
            Some(Host::Ipv6(ip)) => classify(ip.into()) == Scope::Public,
            None => false,
        }
}

fn valid_alias(s: &str, scope: Option<&str>) -> bool {
    if let Some(scope) = scope
        && let Some(tag) = scope.strip_prefix("map-")
    {
        let hex = |v: &str| {
            v.len() == 32
                && v.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        };
        return hex(tag)
            && s.strip_prefix(scope)
                .and_then(|v| v.strip_prefix('-'))
                .is_some_and(hex);
    }
    false
}

fn local_sequence(s: &str) -> bool {
    s.strip_prefix("host-")
        .and_then(|n| n.parse::<usize>().ok())
        .is_some_and(|n| (1..=4096).contains(&n) && s == format!("host-{n}"))
}

impl Counts {
    fn add<D: Borrow<Decision>>(&mut self, event: &Report<'_, D>) {
        self.total += 1;
        match event.outcome {
            Outcome::Sent => {
                self.sent += 1;
                self.sent_no_match +=
                    u64::from(event.policy_decision.borrow().reason == ReasonCode::NoMatch);
            }
            Outcome::Failed(ReasonCode::ConnectionFailed) => self.connection_failures += 1,
            Outcome::DeliveryUnknown => self.delivery_unknown += 1,
            Outcome::NotSent | Outcome::Failed(_) => self.blocked += 1,
        }
        self.internal_exception += u64::from(event.internal_exception);
        *self
            .policy
            .entry(event.policy_decision.borrow().reason)
            .or_default() += 1;
        if let GuardDecision::Block(reason) = event.guard_decision
            && reason != ReasonCode::ConnectionFailed
        {
            *self.guard_blocks.entry(reason).or_default() += 1;
        }
    }
}

impl<'a> Collector<'a> {
    /// Pass the same disclosure allowlist as the diagnostic producer.
    /// Unobserved origins from this input are never exported.
    pub fn new(
        policy: &'a CompiledPolicy,
        window: Window,
        approved_origins: BTreeSet<String>,
    ) -> Result<Self, Error> {
        if window.start >= window.end
            || !(1..=100).contains(&window.sampling_percent)
            || window.clients.is_empty()
            || !valid_id(&window.environment)
            || !valid_id(&window.workload)
            || !window.clients.iter().all(|s| valid_id(s))
            || window.alias_scope.as_deref().is_some_and(|s| !valid_id(s))
            || !approved_origins.iter().all(|s| public_origin(s))
        {
            return Err(Error::InvalidWindow);
        }
        let origins = policy
            .policy()
            .rules()
            .iter()
            .map(|r| {
                let url = Url::parse(&r.origin).map_err(|_| Error::PolicyMismatch)?;
                Ok((r.id.as_str(), url.origin().ascii_serialization()))
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self {
            policy,
            origins,
            window,
            approved_origins,
            rows: BTreeMap::new(),
            recorded: 0,
            rejected: 0,
            unattributed: 0,
            connection_failures: 0,
        })
    }

    /// Parse one saved report. No source text is included in errors.
    pub fn record_json(&mut self, line: &str) -> Result<(), Error> {
        let event: Report<'_, Decision> = serde_json::from_str(line).map_err(|_| {
            self.rejected += 1;
            Error::InvalidEvent
        })?;
        self.record(&event)
    }

    pub fn record<D: Borrow<Decision>>(&mut self, event: &Report<'_, D>) -> Result<(), Error> {
        let result = self.try_record(event);
        if result.is_err() {
            self.rejected += 1;
        }
        result
    }

    fn try_record<D: Borrow<Decision>>(&mut self, event: &Report<'_, D>) -> Result<(), Error> {
        let policy = self.policy.policy();
        if !matches!(event.schema_version, 1 | 2) {
            return Err(Error::InvalidEvent);
        }
        if event.policy_version != policy.version() || event.mode != policy.mode() {
            return Err(Error::PolicyMismatch);
        }
        if !(self.window.start..self.window.end).contains(&event.unix_seconds)
            || event
                .client
                .is_some_and(|s| !self.window.clients.contains(s))
        {
            return Err(Error::OutsideWindow);
        }
        let decision = event.policy_decision.borrow();
        let method = event.method;
        let effect = match (
            decision.verdict,
            decision.reason,
            decision.rule_ids.is_empty(),
        ) {
            (Verdict::Allow, ReasonCode::ExplicitAllow, false) => Some(Effect::Allow),
            (Verdict::Deny, ReasonCode::ExplicitDeny, false) => Some(Effect::Deny),
            (Verdict::Deny, ReasonCode::NoMatch, true)
            | (Verdict::Pending, ReasonCode::NeedsResolution, true)
            | (Verdict::Invalid, _, true) => None,
            _ => return Err(Error::InvalidEvent),
        };
        if !known_method(method)
            || !decision.rule_ids.iter().all(|id| {
                policy.rules().iter().any(|r| {
                    r.id == *id
                        && Some(r.effect) == effect
                        && (method == "UNKNOWN" || r.methods.iter().any(|m| m == method))
                        && event.client.is_none_or(|c| r.client == c)
                })
            })
        {
            return Err(Error::InvalidEvent);
        }
        // Read v1 TCP failures without treating the old synthetic block as a violation.
        let failed = event.outcome == Outcome::Failed(ReasonCode::ConnectionFailed);
        let legacy = event.guard_decision == GuardDecision::Block(ReasonCode::ConnectionFailed);
        if failed
            || event.notification == Notification::ConnectionFailed
            || legacy
            || event.guard_decision == GuardDecision::Incomplete
            || event.action == Action::NotSent
        {
            let valid = match event.schema_version {
                1 => {
                    legacy
                        && event.action == Action::Block
                        && event.notification == Notification::GuardBlocked
                }
                2 => {
                    event.guard_decision == GuardDecision::Incomplete
                        && event.action == Action::NotSent
                        && event.notification == Notification::ConnectionFailed
                }
                _ => false,
            };
            if !failed || !valid {
                return Err(Error::InvalidEvent);
            }
        }
        let sent = event.action == Action::Send;
        if sent != matches!(event.outcome, Outcome::Sent | Outcome::DeliveryUnknown)
            || sent != (event.guard_decision == GuardDecision::Pass)
            || (sent && !matches!(decision.verdict, Verdict::Allow | Verdict::Deny))
            || (sent
                && (event.mode == Mode::Enforce || event.internal_exception)
                && decision.verdict != Verdict::Allow)
        {
            return Err(Error::InvalidEvent);
        }
        let destination = match event.destination {
            Destination::PublicOrigin(origin)
                if !event.internal_exception && sent && self.approved_origins.contains(origin) =>
            {
                // Paths and IPs are intentionally absent. Only reject conflicts
                // that can be proven from the retained dimensions.
                if decision
                    .rule_ids
                    .iter()
                    .any(|id| self.origins[id.as_str()] != origin)
                    || (decision.reason == ReasonCode::NoMatch
                        && policy.rules().iter().any(|r| {
                            Some(r.client.as_str()) == event.client
                                && self.origins[r.id.as_str()] == origin
                                && r.methods.iter().any(|m| m == method)
                                && r.path.is_none()
                                && r.ips.is_none()
                        }))
                {
                    return Err(Error::PolicyMismatch);
                }
                Some(Endpoint::PublicOrigin(origin.into()))
            }
            Destination::PublicOrigin(_) => return Err(Error::UnapprovedOrigin),
            // Bare host-N labels carry no recorder identity, even in a single window.
            Destination::LocalAlias(s) if local_sequence(s) => None,
            Destination::LocalAlias(s) if valid_alias(s, self.window.alias_scope.as_deref()) => {
                Some(Endpoint::LocalAlias(s.into()))
            }
            Destination::LocalAlias(_) => return Err(Error::InvalidEvent),
            Destination::Unknown => None,
        };
        self.recorded += 1;
        self.connection_failures += u64::from(failed);
        let (Some(client), Some(destination)) = (event.client, destination) else {
            self.unattributed += 1;
            return Ok(());
        };
        let key = Key {
            client: client.into(),
            destination,
        };
        let time = event.unix_seconds;
        let row = self.rows.entry(key.clone()).or_insert_with(|| Row {
            key,
            first_seen: time,
            last_seen: time,
            counts: Counts::default(),
            methods: BTreeMap::new(),
            matched_rules: BTreeSet::new(),
            decisions: BTreeMap::new(),
        });
        row.first_seen = row.first_seen.min(time);
        row.last_seen = row.last_seen.max(time);
        row.counts.add(event);
        row.methods.entry(method.into()).or_default().add(event);
        row.matched_rules.extend(decision.rule_ids.iter().cloned());
        row.decisions
            .entry(method.into())
            .or_default()
            .insert(decision.clone());
        Ok(())
    }

    pub fn finish(self) -> Inventory {
        let policy = self.policy.policy();
        let mut unobserved_allow_ids: BTreeSet<_> = policy
            .rules()
            .iter()
            .filter(|r| r.effect == Effect::Allow && self.window.clients.contains(&r.client))
            .map(|r| r.id.clone())
            .collect();
        for row in self.rows.values() {
            for id in &row.matched_rules {
                unobserved_allow_ids.remove(id);
            }
        }
        let drafts = self
            .rows
            .values()
            .filter_map(|row| {
                let Endpoint::PublicOrigin(origin) = &row.key.destination else {
                    return None;
                };
                if policy.mode() != Mode::Discovery {
                    return None;
                }
                let methods: BTreeSet<_> = row
                    .methods
                    .iter()
                    .filter(|(m, c)| m.as_str() != "UNKNOWN" && c.sent_no_match > 0)
                    .map(|(m, _)| m.clone())
                    .collect();
                if methods.is_empty() {
                    return None;
                }
                let client = row.key.client.clone();
                let origin = origin.clone();
                Some(Draft {
                    related_rule_ids: policy
                        .rules()
                        .iter()
                        .filter(|r| r.client == client && self.origins[r.id.as_str()] == origin)
                        .map(|r| r.id.clone())
                        .collect(),
                    client,
                    origin,
                    methods,
                    path_review_required: true,
                    approved: false,
                })
            })
            .collect();
        Inventory {
            schema_version: 3,
            policy_version: policy.version().into(),
            mode: policy.mode(),
            incomplete: self.rejected > 0
                || self.window.dropped > 0
                || self.unattributed > 0
                || self.window.sampling_percent < 100,
            window: self.window,
            recorded: self.recorded,
            rejected: self.rejected,
            unattributed: self.unattributed,
            connection_failures: self.connection_failures,
            rows: self.rows.into_values().collect(),
            drafts,
            unobserved_allow_ids,
            approved_origins: self.approved_origins,
        }
    }
}

impl Inventory {
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn policy_version(&self) -> &str {
        &self.policy_version
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }
    pub fn incomplete(&self) -> bool {
        self.incomplete
    }
    pub fn window(&self) -> &Window {
        &self.window
    }
    pub fn unobserved_allow_ids(&self) -> &BTreeSet<String> {
        &self.unobserved_allow_ids
    }
}

fn known_method(method: &str) -> bool {
    matches!(
        method,
        "GET"
            | "HEAD"
            | "POST"
            | "PUT"
            | "DELETE"
            | "PATCH"
            | "OPTIONS"
            | "TRACE"
            | "CONNECT"
            | "UNKNOWN"
    )
}

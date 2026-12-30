//! Local, synchronous audit callback. Raw inputs and the alias map never enter a report.
use super::{Answer, Guard, Plan, Rejected, valid_origin};
use outbound_policy_core::{
    Mode,
    ReasonCode::{self, *},
    Verdict,
    report::{Action, Destination, GuardDecision, Notification, Outcome, Report},
};
use std::collections::{BTreeMap, BTreeSet};
use url::Url;

/// Sensitive adapter input. The caller keeps headers and body inside the transport.
pub struct Request<'a> {
    pub client: &'a str,
    pub method: &'a str,
    pub raw_url: &'a str,
    pub adapter_url: &'a str,
    pub call_site: Option<&'a str>,
    pub unix_seconds: i64,
}

/// Trusted labels approved for local disclosure. Default: disclose no names.
#[derive(Default)]
pub struct Labels {
    pub clients: BTreeSet<String>,
    pub call_sites: BTreeSet<String>,
    pub public_origins: BTreeSet<String>,
}

#[derive(Default)]
pub struct Diagnostics {
    labels: Labels,
    aliases: BTreeMap<String, String>,
    dropped: u64,
}

#[must_use]
pub struct Execution<T> {
    pub result: Result<T, ReasonCode>,
    pub audit: Result<(), ReasonCode>,
}

fn safe_method(method: &str) -> &str {
    match method {
        "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "TRACE" | "CONNECT" => {
            method
        }
        _ => "UNKNOWN",
    }
}

fn notify(mode: Mode, verdict: Verdict, guard: GuardDecision) -> Notification {
    if matches!(guard, GuardDecision::Block(_)) {
        Notification::GuardBlocked
    } else if verdict == Verdict::Deny && mode != Mode::Discovery {
        Notification::PolicyViolation
    } else {
        Notification::None
    }
}

impl Diagnostics {
    pub fn new(labels: Labels) -> Result<Self, ReasonCode> {
        if !labels.public_origins.iter().all(|s| valid_origin(s))
            || labels.clients.iter().chain(&labels.call_sites).any(|s| {
                !(1..=64).contains(&s.len())
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            return Err(ConfigInvalid);
        }
        Ok(Self {
            labels,
            ..Self::default()
        })
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    fn destination(&mut self, origin: Option<String>, public: bool) -> Destination<'_> {
        let Some(origin) = origin else {
            return Destination::Unknown;
        };
        if public && let Some(approved) = self.labels.public_origins.get(&origin) {
            return Destination::PublicOrigin(approved);
        }
        // Do not let untrusted hosts grow the local alias table without bound.
        let count = self.aliases.len();
        if count >= 4096 && !self.aliases.contains_key(&origin) {
            return Destination::Unknown;
        }
        Destination::LocalAlias(
            self.aliases
                .entry(origin)
                .or_insert_with(|| format!("host-{}", count + 1)),
        )
    }

    /// Invoke the trusted one-shot transport only for a permitted plan, then
    /// emit exactly one local report. Return DeliveryUnknown for any error
    /// after HTTP bytes may have been sent. Never retry on an audit failure.
    pub fn execute<T, E>(
        &mut self,
        guard: &Guard,
        request: Request<'_>,
        resolve: impl FnOnce(&str) -> Answer,
        clock: impl FnOnce() -> Option<u64>,
        transport: impl FnOnce(Plan<'_>) -> Result<T, ReasonCode>,
        emit: impl FnOnce(&Report<'_>) -> Result<(), E>,
    ) -> Execution<T> {
        let policy = guard.policy.policy();
        let (decision, result, guard_decision, action, outcome, internal) =
            match guard.assess(&request, resolve, clock) {
                Err(Rejected { decision, reason }) => {
                    let check = match reason {
                        NoMatch | ExplicitDeny | InvalidRequest | InvalidUrl | ParserMismatch => {
                            GuardDecision::NotRun
                        }
                        _ => GuardDecision::Block(reason),
                    };
                    (
                        decision,
                        Err(reason),
                        check,
                        Action::Block,
                        Outcome::NotSent,
                        false,
                    )
                }
                Ok(plan) => {
                    let decision = plan.decision().clone();
                    let internal = plan.exception_id().is_some();
                    let result = transport(plan);
                    let (check, action, outcome) = match &result {
                        Ok(_) => (GuardDecision::Pass, Action::Send, Outcome::Sent),
                        Err(DeliveryUnknown) => {
                            (GuardDecision::Pass, Action::Send, Outcome::DeliveryUnknown)
                        }
                        Err(reason) => (
                            GuardDecision::Block(*reason),
                            Action::Block,
                            Outcome::Failed(*reason),
                        ),
                    };
                    (decision, result, check, action, outcome, internal)
                }
            };
        let origin = if decision.verdict == Verdict::Invalid {
            None
        } else {
            Url::parse(request.raw_url)
                .ok()
                .map(|u| u.origin().ascii_serialization())
        };
        let client = self
            .labels
            .clients
            .contains(request.client)
            .then_some(request.client);
        let call_site = request
            .call_site
            .filter(|s| self.labels.call_sites.contains(*s));
        let event = Report {
            schema_version: 1,
            policy_version: policy.version(),
            mode: policy.mode(),
            unix_seconds: request.unix_seconds,
            client,
            call_site,
            destination: self
                .destination(origin, !internal && guard_decision == GuardDecision::Pass),
            method: safe_method(request.method),
            notification: notify(policy.mode(), decision.verdict, guard_decision),
            internal_exception: internal,
            policy_decision: &decision,
            guard_decision,
            action,
            outcome,
        };
        let audit = emit(&event).map_err(|_| {
            self.dropped = self.dropped.saturating_add(1);
            AuditFailed
        });
        Execution { result, audit }
    }
}

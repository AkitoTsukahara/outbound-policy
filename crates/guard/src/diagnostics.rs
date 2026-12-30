//! Local, synchronous audit callback. Raw inputs and the alias map never enter a report.
use super::{Answer, Guard, Plan, Rejected, valid_origin};
use outbound_policy_core::{
    Mode,
    ReasonCode::{self, *},
    Verdict,
    report::{Action, AuditError, Destination, GuardDecision, Notification, Outcome, Report},
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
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
    aliases: Mutex<BTreeMap<String, String>>,
    dropped: AtomicU64,
    stable: Option<StableAliases>,
}

// Keep the key private. Each in-flight request owns its temporary pseudonym.
struct StableAliases {
    key: [u8; 32],
    scope: String,
}

#[must_use]
pub struct Execution<T> {
    pub result: Result<T, ReasonCode>,
    pub audit: Result<(), AuditError>,
}

fn safe_method(method: &str) -> &str {
    match method {
        "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "TRACE" | "CONNECT" => {
            method
        }
        _ => "UNKNOWN",
    }
}

struct Status {
    guard: GuardDecision,
    action: Action,
    outcome: Outcome,
}

impl Status {
    fn rejected(reason: ReasonCode) -> Self {
        let guard = match reason {
            NoMatch | ExplicitDeny | InvalidRequest | InvalidUrl | ParserMismatch => {
                GuardDecision::NotRun
            }
            _ => GuardDecision::Block(reason),
        };
        Self {
            guard,
            action: Action::Block,
            outcome: Outcome::NotSent,
        }
    }

    fn transported<T>(result: &Result<T, ReasonCode>) -> Self {
        let outcome = match result {
            Ok(_) => Outcome::Sent,
            Err(DeliveryUnknown) => Outcome::DeliveryUnknown,
            Err(ConnectionFailed) => {
                return Self {
                    guard: GuardDecision::Incomplete,
                    action: Action::NotSent,
                    outcome: Outcome::Failed(ConnectionFailed),
                };
            }
            Err(reason) => {
                return Self {
                    guard: GuardDecision::Block(*reason),
                    action: Action::Block,
                    outcome: Outcome::Failed(*reason),
                };
            }
        };
        Self {
            guard: GuardDecision::Pass,
            action: Action::Send,
            outcome,
        }
    }
}

fn notify(mode: Mode, verdict: Verdict, guard: GuardDecision) -> Notification {
    if guard == GuardDecision::Incomplete {
        Notification::ConnectionFailed
    } else if matches!(guard, GuardDecision::Block(_)) {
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

    /// Start a new recorder using a locally managed random key. Reuse the
    /// same key only for recordings intended to be compared.
    pub fn with_alias_key(labels: Labels, key: [u8; 32]) -> Result<Self, ReasonCode> {
        let mut diagnostics = Self::new(labels)?;
        let tag = blake3::keyed_hash(&key, b"outbound-policy/alias-scope/v1").to_hex();
        diagnostics.stable = Some(StableAliases {
            key,
            scope: format!("map-{}", &tag[..32]),
        });
        Ok(diagnostics)
    }

    pub fn alias_scope(&self) -> Option<&str> {
        self.stable.as_ref().map(|s| s.scope.as_str())
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    fn destination<'a>(
        &'a self,
        origin: Option<String>,
        public: bool,
        alias: &'a mut String,
    ) -> Destination<'a> {
        let Some(origin) = origin else {
            return Destination::Unknown;
        };
        if public && let Some(approved) = self.labels.public_origins.get(&origin) {
            return Destination::PublicOrigin(approved);
        }
        if let Some(stable) = &self.stable {
            let id = blake3::keyed_hash(&stable.key, origin.as_bytes()).to_hex();
            *alias = format!("{}-{}", stable.scope, &id[..32]);
            return Destination::LocalAlias(alias);
        }
        // Do not let untrusted hosts grow the local alias table without bound.
        let Ok(mut aliases) = self.aliases.lock() else {
            return Destination::Unknown;
        };
        let count = aliases.len();
        if count >= 4096 && !aliases.contains_key(&origin) {
            return Destination::Unknown;
        }
        alias.clone_from(
            aliases
                .entry(origin)
                .or_insert_with(|| format!("host-{}", count + 1)),
        );
        Destination::LocalAlias(alias)
    }

    /// Invoke the trusted one-shot transport only for a permitted plan, then
    /// emit exactly one local report. Return DeliveryUnknown for any error
    /// after HTTP bytes may have been sent. Never retry on an audit failure.
    pub fn execute<T, E>(
        &self,
        guard: &Guard,
        request: Request<'_>,
        resolve: impl FnOnce(&str) -> Answer,
        clock: impl FnOnce() -> Option<u64>,
        transport: impl FnOnce(Plan<'_>) -> Result<T, ReasonCode>,
        emit: impl FnOnce(&Report<'_>) -> Result<(), E>,
    ) -> Execution<T> {
        super::immediate(self.execute_async(
            guard,
            request,
            |name| std::future::ready(resolve(&name)),
            clock,
            |plan| std::future::ready(transport(plan)),
            emit,
        ))
    }

    /// Asynchronous version of execute. The resolver is polled only after
    /// preflight and the transport only after complete address authorization.
    pub async fn execute_async<
        'a,
        T,
        E,
        R: Future<Output = Answer>,
        S: Future<Output = Result<T, ReasonCode>>,
    >(
        &self,
        guard: &'a Guard,
        request: Request<'_>,
        resolve: impl FnOnce(String) -> R,
        clock: impl FnOnce() -> Option<u64>,
        transport: impl FnOnce(Plan<'a>) -> S,
        emit: impl FnOnce(&Report<'_>) -> Result<(), E>,
    ) -> Execution<T> {
        let policy = guard.policy.policy();
        let assessment = guard
            .assess(
                request.client,
                request.method,
                request.raw_url,
                request.adapter_url,
                resolve,
                clock,
            )
            .await;
        let (decision, result, status, internal) = match assessment {
            Err(Rejected { decision, reason }) => {
                (decision, Err(reason), Status::rejected(reason), false)
            }
            Ok(plan) => {
                let decision = plan.decision().clone();
                let internal = plan.exception_id().is_some();
                let result = transport(plan).await;
                let status = Status::transported(&result);
                (decision, result, status, internal)
            }
        };
        let Status {
            guard: guard_decision,
            action,
            outcome,
        } = status;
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
        let mut alias = String::new();
        let event = Report {
            schema_version: 2,
            policy_version: policy.version(),
            mode: policy.mode(),
            unix_seconds: request.unix_seconds,
            client,
            call_site,
            destination: self.destination(
                origin,
                !internal && guard_decision == GuardDecision::Pass,
                &mut alias,
            ),
            method: safe_method(request.method),
            notification: notify(policy.mode(), decision.verdict, guard_decision),
            internal_exception: internal,
            policy_decision: &decision,
            guard_decision,
            action,
            outcome,
        };
        let audit = emit(&event).map_err(|_| {
            let _ = self
                .dropped
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1));
            AuditError::AuditFailed
        });
        Execution { result, audit }
    }
}

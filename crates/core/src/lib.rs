//! Offline policy data contracts. Schema validation alone cannot authorize a request.
#![forbid(unsafe_code)]

use serde::{Deserialize, Deserializer, Serialize};
use std::{collections::BTreeSet, net::IpAddr};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod evaluate;
pub mod offline;
pub mod report;
mod target;
pub use evaluate::CompiledPolicy;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Discovery,
    ReportOnly,
    Enforce,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Allow,
    Deny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema_version: u32,
    policy_version: String,
    mode: Mode,
    rules: Vec<Rule>,
}

// Omitting a constraint is permitted. An explicit null must not widen access.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub effect: Effect,
    pub client: String,
    pub origin: String,
    pub methods: Vec<String>,
    #[serde(default, deserialize_with = "present")]
    pub path: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub ips: Option<Vec<String>>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigError {
    InvalidSchema,
    UnsupportedVersion,
    InvalidPolicyVersion,
    DuplicateId { index: usize },
    InvalidRule { index: usize },
}

/// A structurally valid configuration. URL and network semantics are not checked here.
pub struct Policy(Config);

pub fn valid_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

impl Policy {
    pub fn parse_schema(json: &str) -> Result<Self, ConfigError> {
        let config: Config = serde_json::from_str(json).map_err(|_| ConfigError::InvalidSchema)?;
        if config.schema_version != 1 {
            return Err(ConfigError::UnsupportedVersion);
        }
        if !valid_id(&config.policy_version) {
            return Err(ConfigError::InvalidPolicyVersion);
        }
        let mut ids = BTreeSet::new();
        for (index, rule) in config.rules.iter().enumerate() {
            if !valid_id(&rule.id)
                || !valid_id(&rule.client)
                || rule.origin.trim().is_empty()
                || rule.origin.contains('*')
                || rule.methods.is_empty()
                || rule.methods.iter().any(|m| m.trim().is_empty())
                || rule.path.as_ref().is_some_and(|p| !p.starts_with('/'))
                || rule
                    .ips
                    .as_ref()
                    .is_some_and(|ips| ips.is_empty() || ips.iter().any(|ip| ip.trim().is_empty()))
            {
                return Err(ConfigError::InvalidRule { index });
            }
            if !ids.insert(&rule.id) {
                return Err(ConfigError::DuplicateId { index });
            }
        }
        Ok(Self(config))
    }

    pub fn mode(&self) -> Mode {
        self.0.mode
    }
    pub fn version(&self) -> &str {
        &self.0.policy_version
    }
    pub fn rules(&self) -> &[Rule] {
        &self.0.rules
    }
}

pub enum Resolution<'a> {
    NotRun,
    Incomplete,
    Complete(&'a [IpAddr]),
}

/// Sensitive input. Never serialize or log this object.
pub struct RequestObservation<'a> {
    pub client: &'a str,
    pub method: &'a str,
    pub raw_url: &'a str,
    pub resolution: Resolution<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReasonCode {
    ExplicitAllow,
    ExplicitDeny,
    NoMatch,
    NeedsResolution,
    InvalidUrl,
    InvalidRequest,
    ParserMismatch,
    DnsIncomplete,
    AddressForbidden,
    ExceptionExpired,
    TransportUnsupported,
    PolicyChanged,
    ConnectionFailed,
    PeerMismatch,
    TlsFailed,
    DeliveryUnknown,
    AuditFailed,
    ConfigInvalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Allow,
    Deny,
    Pending,
    Invalid,
}

/// Ordinary policy result only. This is never permission to send HTTP data.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub verdict: Verdict,
    #[serde(deserialize_with = "policy_reason")]
    pub reason: ReasonCode,
    pub rule_ids: BTreeSet<String>,
}

fn policy_reason<'de, D: Deserializer<'de>>(d: D) -> Result<ReasonCode, D::Error> {
    use ReasonCode::*;
    match ReasonCode::deserialize(d)? {
        reason @ (ExplicitAllow | ExplicitDeny | NoMatch | NeedsResolution | InvalidUrl
        | InvalidRequest | ParserMismatch | DnsIncomplete) => Ok(reason),
        _ => Err(serde::de::Error::custom("invalid_policy_reason")),
    }
}

//! Output contract for the adapter. Only pass approved identifiers and masked destinations.
use crate::{Decision, Mode, ReasonCode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardDecision {
    NotRun,
    Incomplete,
    Pass,
    Block(ReasonCode),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Block,
    NotSent,
    Send,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    NotSent,
    Sent,
    Failed(ReasonCode),
    DeliveryUnknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination<'a> {
    PublicOrigin(&'a str),
    LocalAlias(&'a str),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notification {
    None,
    PolicyViolation,
    GuardBlocked,
    ConnectionFailed,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report<'a, D = &'a Decision> {
    pub schema_version: u32,
    pub policy_version: &'a str,
    pub unix_seconds: i64,
    pub mode: Mode,
    pub client: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_site: Option<&'a str>,
    pub notification: Notification,
    pub internal_exception: bool,
    #[serde(borrow)]
    pub destination: Destination<'a>,
    pub method: &'a str,
    pub policy_decision: D,
    pub guard_decision: GuardDecision,
    pub action: Action,
    pub outcome: Outcome,
}

/// A callback failure does not change transport success or justify a retry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AuditError {
    AuditFailed,
}
impl From<AuditError> for ReasonCode {
    fn from(value: AuditError) -> Self {
        match value {
            AuditError::AuditFailed => Self::AuditFailed,
        }
    }
}

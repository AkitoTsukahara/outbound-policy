//! Output contract for the adapter. Only pass approved identifiers and masked destinations.
use crate::{Decision, Mode, ReasonCode};
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardDecision {
    NotRun,
    Pass,
    Block(ReasonCode),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Block,
    Send,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    NotSent,
    Sent,
    Failed(ReasonCode),
    DeliveryUnknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination<'a> {
    PublicOrigin(&'a str),
    LocalAlias(&'a str),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notification {
    None,
    PolicyViolation,
    GuardBlocked,
}

#[derive(Serialize)]
pub struct Report<'a> {
    pub schema_version: u32,
    pub policy_version: &'a str,
    pub unix_seconds: i64,
    pub mode: Mode,
    pub client: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call_site: Option<&'a str>,
    pub notification: Notification,
    pub internal_exception: bool,
    pub destination: Destination<'a>,
    pub method: &'a str,
    pub policy_decision: &'a Decision,
    pub guard_decision: GuardDecision,
    pub action: Action,
    pub outcome: Outcome,
}

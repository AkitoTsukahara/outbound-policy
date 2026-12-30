//! Output contract for the adapter. Only pass approved identifiers and masked destinations.
use crate::{Decision, Mode, ReasonCode};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardDecision {
    NotRun,
    Pass,
    Block(ReasonCode),
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Block,
    Send,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    NotSent,
    Sent,
    Failed(ReasonCode),
    DeliveryUnknown,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination<'a> {
    PublicOrigin(&'a str),
    LocalAlias(&'a str),
    Unknown,
}

#[derive(Serialize)]
pub struct Report<'a> {
    pub schema_version: u32,
    pub policy_version: &'a str,
    pub unix_seconds: i64,
    pub mode: Mode,
    pub client: &'a str,
    pub destination: Destination<'a>,
    pub method: &'a str,
    pub policy_decision: &'a Decision,
    pub guard_decision: GuardDecision,
    pub action: Action,
    pub outcome: Outcome,
}

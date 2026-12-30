//! Input for offline evaluation. Never log or echo this data.
use crate::{CompiledPolicy, Decision, RequestObservation, Resolution};
use serde::Deserialize;
use std::net::IpAddr;

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum Lookup {
    #[default]
    NotRun,
    Incomplete,
    Complete(Vec<IpAddr>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    client: String,
    method: String,
    raw_url: String,
    #[serde(default)]
    resolution: Lookup,
}

impl Observation {
    pub fn evaluate(&self, policy: &CompiledPolicy) -> Decision {
        policy.evaluate(&RequestObservation {
            client: &self.client,
            method: &self.method,
            raw_url: &self.raw_url,
            resolution: match &self.resolution {
                Lookup::NotRun => Resolution::NotRun,
                Lookup::Incomplete => Resolution::Incomplete,
                Lookup::Complete(ips) => Resolution::Complete(ips),
            },
        })
    }
}

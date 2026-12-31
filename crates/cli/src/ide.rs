//! Stdin-only IDE protocol. No project paths, raw requests or source lines in responses.
use super::*;
use outbound_policy_core::ReasonCode;
use outbound_policy_inventory::Key;
use std::fmt::Write as _;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Query {
    Inspect {
        policy: String,
        observations: Vec<Observation>,
    },
    Review {
        current: Period,
        previous: Option<Period>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Period {
    policy: String,
    scope: String,
    data: String,
}

impl Period {
    fn load(self) -> Result<Inventory, Error> {
        let invalid = Error::Input("report_invalid");
        let policy = Policy::parse_schema(&self.policy)
            .and_then(Policy::compile)
            .map_err(|_| Error::Input("config_invalid"))?;
        let scope: Scope =
            serde_json::from_str(&self.scope).map_err(|_| Error::Input("scope_invalid"))?;
        let mut collector = Collector::new(&policy, scope.window, scope.approved_origins)
            .map_err(|_| Error::Input("scope_invalid"))?;
        if self.data.trim().is_empty() {
            return Err(invalid);
        }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&self.data) {
            if value.get("rows").is_some() {
                return collector.read_snapshot(&self.data).map_err(|_| invalid);
            }
            if value.is_array() {
                let events: Vec<Report<'_, Decision>> =
                    serde_json::from_str(&self.data).map_err(|_| Error::Input("event_invalid"))?;
                if events.is_empty() {
                    return Err(invalid);
                }
                for event in events {
                    collector
                        .record(&event)
                        .map_err(|_| Error::Input("event_invalid"))?;
                }
            } else {
                let event: Report<'_, Decision> =
                    serde_json::from_str(&self.data).map_err(|_| Error::Input("event_invalid"))?;
                collector.record(&event).map_err(|_| invalid)?;
            }
        } else {
            for line in self.data.lines() {
                collector
                    .record_json(line)
                    .map_err(|_| Error::Input("event_invalid"))?;
            }
        }
        Ok(collector.finish())
    }
}

// A violation is keyed by destination, method and category. Never infer it from
// the mere presence of an endpoint in an earlier observation window.
fn violations(inv: &Inventory) -> BTreeSet<(&Key, &str, &'static str)> {
    let mut found = BTreeSet::new();
    for row in inv.rows() {
        for (method, counts) in &row.methods {
            if [ReasonCode::ExplicitDeny, ReasonCode::NoMatch]
                .iter()
                .any(|r| counts.policy.get(r).is_some_and(|n| *n > 0))
            {
                found.insert((&row.key, method.as_str(), "policy"));
            }
            if counts.guard_blocks.values().any(|n| *n > 0) {
                found.insert((&row.key, method.as_str(), "guard"));
            }
        }
    }
    found
}

fn review(current: Inventory, previous: Option<Inventory>) -> String {
    let mut text = current.to_string();
    let before = previous.as_ref().and_then(|old| {
        let diff = old.compare(&current);
        if !diff.can_classify_violations() {
            let _ = writeln!(
                text,
                "UNKNOWN · 比較不能（期間・欠損・収集条件を確認） {:?}",
                diff.violation_incomparable
            );
            return None;
        }
        Some(violations(old))
    });
    for item @ (key, method, kind) in violations(&current) {
        let status = match &before {
            Some(set) if set.contains(&item) => "継続違反",
            Some(_) => "新規違反",
            None => "違反（比較なし）",
        };
        let _ = writeln!(text, "{status}  {kind}  {key}  {method}");
    }
    text
}

pub(super) fn respond(out: &mut impl Write) -> Result<u8, Error> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    io::stdin().lock().take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Error::Input("ide_invalid"));
    }
    let query: Query = serde_json::from_slice(&bytes).map_err(|_| Error::Input("ide_invalid"))?;
    let mut reply = match query {
        Query::Inspect {
            policy,
            observations,
        } => match Policy::parse_schema(&policy).and_then(Policy::compile) {
            Ok(p) => {
                json!({"decisions":observations.iter().map(|o| o.evaluate(&p)).collect::<Vec<_>>()})
            }
            Err(e) => json!({"config_error":e}),
        },
        Query::Review { current, previous } => {
            json!({"report": review(current.load()?,previous.map(Period::load).transpose()?)})
        }
    };
    reply["version"] = env!("CARGO_PKG_VERSION").into();
    reply["core"] = outbound_policy_core::VERSION.into();
    render(out, &reply, String::new, true)?;
    Ok(0)
}

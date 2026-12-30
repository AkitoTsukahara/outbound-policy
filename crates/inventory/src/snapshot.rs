//! A saved inventory is a display-only summary, never evidence of permission.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema_version: u32,
    window: Window,
    policy_version: String,
    mode: Mode,
    recorded: u64,
    rejected: u64,
    unattributed: u64,
    #[serde(default)]
    connection_failures: u64,
    incomplete: bool,
    rows: Vec<Row>,
    drafts: Vec<Draft>,
    unobserved_allow_ids: BTreeSet<String>,
}

fn consistent(c: &Counts) -> bool {
    let sum = |m: &BTreeMap<ReasonCode, u64>| m.values().try_fold(0u64, |n, v| n.checked_add(*v));
    c.total > 0
        && c.internal_exception <= c.total
        && c.sent
            .checked_add(c.blocked)
            .and_then(|n| n.checked_add(c.connection_failures))
            .and_then(|n| n.checked_add(c.delivery_unknown))
            == Some(c.total)
        && sum(&c.policy) == Some(c.total)
        && !c.guard_blocks.contains_key(&ReasonCode::ConnectionFailed)
        && sum(&c.guard_blocks).is_some_and(|n| n <= c.blocked)
}

impl Collector<'_> {
    /// Recheck every displayed identifier and destination against an independently
    /// supplied scope. Never accept a disclosure list from the report itself.
    pub fn read_snapshot(mut self, text: &str) -> Result<Inventory, Error> {
        let saved: Snapshot = serde_json::from_str(text).map_err(|_| Error::InvalidEvent)?;
        if self.recorded != 0
            || self.rejected != 0
            || !matches!(saved.schema_version, 1 | 2)
            || saved.window != self.window
            || saved.mode != self.policy.policy().mode()
            || saved.policy_version != self.policy.policy().version()
            || saved.recorded == 0
        {
            return Err(Error::PolicyMismatch);
        }
        let mut total = saved.unattributed;
        let mut failures = 0u64;
        for row in saved.rows {
            match &row.key.destination {
                Endpoint::PublicOrigin(s) if self.approved_origins.contains(s) => (),
                Endpoint::LocalAlias(s) if valid_alias(s, self.window.alias_scope.as_deref()) => (),
                _ => return Err(Error::UnapprovedOrigin),
            }
            if !self.window.clients.contains(&row.key.client)
                || row.first_seen < self.window.start
                || row.last_seen >= self.window.end
                || row.first_seen > row.last_seen
                || row.methods.is_empty()
                || !consistent(&row.counts)
                || row
                    .methods
                    .values()
                    .try_fold(0u64, |n, c| n.checked_add(c.connection_failures))
                    != Some(row.counts.connection_failures)
                || !row.methods.values().all(consistent)
                || !row.methods.keys().all(|m| known_method(m))
                || !row.decisions.keys().eq(row.methods.keys())
                || row
                    .methods
                    .values()
                    .try_fold(0u64, |n, c| n.checked_add(c.total))
                    != Some(row.counts.total)
                || !row
                    .matched_rules
                    .iter()
                    .chain(row.decisions.values().flatten().flat_map(|d| &d.rule_ids))
                    .all(|id| self.origins.contains_key(id.as_str()))
            {
                return Err(Error::InvalidEvent);
            }
            failures = failures
                .checked_add(row.counts.connection_failures)
                .ok_or(Error::InvalidEvent)?;
            total = total
                .checked_add(row.counts.total)
                .ok_or(Error::InvalidEvent)?;
            if self.rows.insert(row.key.clone(), row).is_some() {
                return Err(Error::InvalidEvent);
            }
        }
        if total != saved.recorded
            || !(failures..=failures.saturating_add(saved.unattributed))
                .contains(&saved.connection_failures)
        {
            return Err(Error::InvalidEvent);
        }
        for draft in saved.drafts {
            let key = Key {
                client: draft.client.clone(),
                destination: Endpoint::PublicOrigin(draft.origin.clone()),
            };
            let row = self.rows.get(&key).ok_or(Error::InvalidEvent)?;
            if saved.mode != Mode::Discovery
                || draft.approved
                || !draft.path_review_required
                || draft.methods.is_empty()
                || !draft.methods.iter().all(|m| {
                    m != "UNKNOWN"
                        && row.methods.get(m).is_some_and(|c| {
                            c.sent > 0 && c.policy.get(&ReasonCode::NoMatch).is_some_and(|n| *n > 0)
                        })
                })
            {
                return Err(Error::InvalidEvent);
            }
            self.candidates
                .insert((draft.client, draft.origin), draft.methods);
        }
        self.connection_failures = saved.connection_failures;
        self.recorded = saved.recorded;
        self.rejected = saved.rejected;
        self.unattributed = saved.unattributed;
        let result = self.finish();
        if saved.incomplete != result.incomplete
            || saved.unobserved_allow_ids != result.unobserved_allow_ids
        {
            return Err(Error::InvalidEvent);
        }
        Ok(result)
    }
}

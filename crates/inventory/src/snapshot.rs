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
    let misses = c
        .policy
        .get(&ReasonCode::NoMatch)
        .copied()
        .unwrap_or_default();
    c.total > 0
        && c.sent_no_match <= c.sent.min(misses)
        && misses - c.sent_no_match <= c.total.saturating_sub(c.sent)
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

fn method_totals_match(row: &Row) -> bool {
    let matches = |field: fn(&Counts) -> u64| {
        row.methods
            .values()
            .try_fold(0u64, |n, c| n.checked_add(field(c)))
            == Some(field(&row.counts))
    };
    let reasons_match = |field: fn(&Counts) -> &BTreeMap<ReasonCode, u64>| {
        let mut totals = BTreeMap::new();
        for (reason, count) in row.methods.values().flat_map(field) {
            let n = totals.entry(*reason).or_insert(0u64);
            let Some(sum) = n.checked_add(*count) else {
                return false;
            };
            *n = sum;
        }
        &totals == field(&row.counts)
    };
    reasons_match(|c| &c.policy)
        && reasons_match(|c| &c.guard_blocks)
        && matches(|c| c.total)
        && matches(|c| c.sent)
        && matches(|c| c.blocked)
        && matches(|c| c.delivery_unknown)
        && matches(|c| c.connection_failures)
        && matches(|c| c.internal_exception)
        && matches(|c| c.sent_no_match)
}

impl Collector<'_> {
    /// Recheck every displayed identifier and destination against an independently
    /// supplied scope. Never accept a disclosure list from the report itself.
    pub fn read_snapshot(mut self, text: &str) -> Result<Inventory, Error> {
        let saved: Snapshot = serde_json::from_str(text).map_err(|_| Error::InvalidEvent)?;
        if self.recorded != 0
            || self.rejected != 0
            || !matches!(saved.schema_version, 1..=3)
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
                || !method_totals_match(&row)
                || (saved.schema_version < 3 && row.counts.sent_no_match != 0)
                || !row.methods.values().all(consistent)
                || !row.methods.keys().all(|m| known_method(m))
                || !row.decisions.keys().eq(row.methods.keys())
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
        self.connection_failures = saved.connection_failures;
        self.recorded = saved.recorded;
        self.rejected = saved.rejected;
        self.unattributed = saved.unattributed;
        let result = self.finish();
        if saved.drafts != result.drafts
            || saved.incomplete != result.incomplete
            || saved.unobserved_allow_ids != result.unobserved_allow_ids
        {
            return Err(Error::InvalidEvent);
        }
        Ok(result)
    }
}

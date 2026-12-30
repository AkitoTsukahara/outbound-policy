use super::*;

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Incompatible {
    Environment,
    Workload,
    Clients,
    Sampling,
    Duration,
    Mode,
    AliasScope,
    Disclosure,
    MissingEvents,
    PartialSample,
    OverlappingWindows,
    ReversedWindows,
}

#[derive(Serialize)]
/// Presence is based on confirmed sends. Method and policy changes also
/// consider blocked attempts observed in both periods.
pub struct Difference {
    pub new: Vec<Key>,
    pub continuing: Vec<Key>,
    pub not_observed_this_period: Vec<Key>,
    pub changes: Vec<Change>,
}

#[derive(Serialize)]
pub struct Change {
    pub key: Key,
    pub new_methods: BTreeSet<String>,
    pub not_observed_methods: BTreeSet<String>,
    pub changed_decisions: BTreeMap<String, DecisionChange>,
    pub sent_before: u64,
    pub sent_after: u64,
}

#[derive(Serialize)]
pub struct DecisionChange {
    pub before: BTreeSet<Decision>,
    pub after: BTreeSet<Decision>,
}

#[derive(Serialize)]
pub struct Comparison<'a> {
    pub before: &'a Window,
    pub after: &'a Window,
    pub modes: [Mode; 2],
    pub versions: [&'a str; 2],
    pub policy_version_changed: bool,
    /// Reasons that prevent even an exploratory difference.
    pub incomparable: Vec<Incompatible>,
    /// All reasons that prevent new/continuing violation classification.
    pub violation_incomparable: Vec<Incompatible>,
    pub difference: Option<Difference>,
}

impl Comparison<'_> {
    pub fn can_classify_violations(&self) -> bool {
        self.violation_incomparable.is_empty()
    }
}

impl Inventory {
    pub fn compare<'a>(&'a self, next: &'a Inventory) -> Comparison<'a> {
        let before = &self.window;
        let after = &next.window;
        let aliases = self
            .rows
            .iter()
            .chain(&next.rows)
            .any(|r| matches!(r.key.destination, Endpoint::LocalAlias(_)));
        let mut reasons = Vec::new();
        for (different, reason) in [
            (
                before.environment != after.environment,
                Incompatible::Environment,
            ),
            (before.workload != after.workload, Incompatible::Workload),
            (before.clients != after.clients, Incompatible::Clients),
            (
                before.sampling_percent != after.sampling_percent,
                Incompatible::Sampling,
            ),
            (
                before.end.abs_diff(before.start) != after.end.abs_diff(after.start),
                Incompatible::Duration,
            ),
            (self.mode != next.mode, Incompatible::Mode),
            (
                aliases
                    && (before.alias_scope.is_none() || before.alias_scope != after.alias_scope),
                Incompatible::AliasScope,
            ),
            (
                aliases && self.approved_origins != next.approved_origins,
                Incompatible::Disclosure,
            ),
            (
                self.rejected > 0
                    || next.rejected > 0
                    || before.dropped > 0
                    || after.dropped > 0
                    || self.unattributed > 0
                    || next.unattributed > 0,
                Incompatible::MissingEvents,
            ),
        ] {
            if different {
                reasons.push(reason);
            }
        }
        let mut violation_incomparable = reasons.clone();
        if before.sampling_percent < 100 || after.sampling_percent < 100 {
            violation_incomparable.push(Incompatible::PartialSample);
        }
        // Half-open windows may touch, but must be ordered and disjoint.
        if after.end <= before.start {
            violation_incomparable.push(Incompatible::ReversedWindows);
        } else if before.end > after.start {
            violation_incomparable.push(Incompatible::OverlappingWindows);
        }
        Comparison {
            violation_incomparable,
            before,
            after,
            modes: [self.mode, next.mode],
            versions: [&self.policy_version, &next.policy_version],
            policy_version_changed: self.policy_version != next.policy_version,
            difference: reasons.is_empty().then(|| difference(self, next)),
            incomparable: reasons,
        }
    }
}

fn difference(a: &Inventory, b: &Inventory) -> Difference {
    let previous: BTreeMap<_, _> = a.rows.iter().map(|r| (&r.key, r)).collect();
    let sent_keys = |inventory: &Inventory| {
        inventory
            .rows
            .iter()
            .filter(|r| r.counts.sent > 0)
            .map(|r| r.key.clone())
            .collect::<BTreeSet<_>>()
    };
    let before = sent_keys(a);
    let after = sent_keys(b);
    let mut diff = Difference {
        new: after.difference(&before).cloned().collect(),
        continuing: after.intersection(&before).cloned().collect(),
        not_observed_this_period: before.difference(&after).cloned().collect(),
        changes: Vec::new(),
    };
    for row in &b.rows {
        let Some(old) = previous.get(&row.key) else {
            continue;
        };
        let old_methods: BTreeSet<_> = old.methods.keys().cloned().collect();
        let new_methods: BTreeSet<_> = row.methods.keys().cloned().collect();
        let changed_decisions: BTreeMap<_, _> = old_methods
            .intersection(&new_methods)
            .filter(|method| old.decisions[*method] != row.decisions[*method])
            .map(|method| {
                (
                    method.clone(),
                    DecisionChange {
                        before: old.decisions[method].clone(),
                        after: row.decisions[method].clone(),
                    },
                )
            })
            .collect();
        if old_methods != new_methods
            || !changed_decisions.is_empty()
            || old.counts.sent != row.counts.sent
        {
            diff.changes.push(Change {
                key: row.key.clone(),
                new_methods: new_methods.difference(&old_methods).cloned().collect(),
                not_observed_methods: old_methods.difference(&new_methods).cloned().collect(),
                changed_decisions,
                sent_before: old.counts.sent,
                sent_after: row.counts.sent,
            });
        }
    }
    diff
}

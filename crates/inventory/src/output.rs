use super::*;
use std::fmt::{self, Display, Formatter};

fn names(ids: &BTreeSet<String>) -> String {
    if ids.is_empty() {
        return "-".into();
    }
    ids.iter().cloned().collect::<Vec<_>>().join(",")
}

impl Display for Window {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} / {}  [{}..{}) UTC  clients={}  sample={}%  dropped={}  aliases={}",
            self.environment,
            self.workload,
            self.start,
            self.end,
            names(&self.clients),
            self.sampling_percent,
            self.dropped,
            self.alias_scope.as_deref().unwrap_or("-")
        )
    }
}

impl Display for Key {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let target = match &self.destination {
            Endpoint::PublicOrigin(s) | Endpoint::LocalAlias(s) => s,
        };
        write!(f, "{}  {}", self.client, target)
    }
}

impl Display for Inventory {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{}  policy={}  mode={:?}",
            self.window, self.policy_version, self.mode
        )?;
        writeln!(
            f,
            "記録={}  読込拒否={}  集計先不明={}  不完全={}  接続失敗={}",
            self.recorded,
            self.rejected,
            self.unattributed,
            self.incomplete,
            self.connection_failures
        )?;
        for r in &self.rows {
            let c = &r.counts;
            writeln!(
                f,
                "{}  初回={} 最終={} 計={} 送信={} 遮断={} 送達不明={} 内部例外={} 接続失敗={}",
                r.key,
                r.first_seen,
                r.last_seen,
                c.total,
                c.sent,
                c.blocked,
                c.delivery_unknown,
                c.internal_exception,
                c.connection_failures
            )?;
            for (method, m) in &r.methods {
                writeln!(
                    f,
                    "  {method} × {}  通常={:?}  ガード拒否={:?}  接続失敗={}",
                    m.total, m.policy, m.guard_blocks, m.connection_failures
                )?;
            }
            if !r.matched_rules.is_empty() {
                writeln!(f, "  一致ルール={}", names(&r.matched_rules))?;
            }
        }
        writeln!(
            f,
            "今回一致しなかった許可ルール（要確認） {}",
            names(&self.unobserved_allow_ids)
        )?;
        for d in &self.drafts {
            writeln!(
                f,
                "未承認・パス要確認  {}  {}  {}  関連ルール={}",
                d.client,
                d.origin,
                names(&d.methods),
                names(&d.related_rule_ids)
            )?;
        }
        Ok(())
    }
}

impl Display for Comparison<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "前回 {}  policy={}  mode={:?}",
            self.before, self.versions[0], self.modes[0]
        )?;
        writeln!(
            f,
            "今回 {}  policy={}  mode={:?}",
            self.after, self.versions[1], self.modes[1]
        )?;
        if self.policy_version_changed {
            writeln!(f, "ポリシー版変更")?;
        }
        let Some(diff) = &self.difference else {
            return writeln!(
                f,
                "差分・違反ともに比較不能 {:?}",
                self.violation_incomparable
            );
        };
        if !self.can_classify_violations() {
            writeln!(
                f,
                "違反の新規・継続は比較不能 {:?}",
                self.violation_incomparable
            )?;
        }
        writeln!(f, "送信を確認できた宛先")?;
        for (label, keys) in [
            ("新規", &diff.new),
            ("継続", &diff.continuing),
            ("今回未観測", &diff.not_observed_this_period),
        ] {
            for key in keys {
                writeln!(f, "{label}  {key}")?;
            }
        }
        let reasons = |ds: &BTreeSet<Decision>| {
            ds.iter()
                .map(|d| format!("{:?}({})", d.reason, names(&d.rule_ids)))
                .collect::<Vec<_>>()
                .join(",")
        };
        for change in &diff.changes {
            writeln!(
                f,
                "変化  {}  送信={}→{}  新規メソッド={}  今回未観測メソッド={}",
                change.key,
                change.sent_before,
                change.sent_after,
                names(&change.new_methods),
                names(&change.not_observed_methods),
            )?;
            for (method, decisions) in &change.changed_decisions {
                writeln!(
                    f,
                    "  判定変更 {method}  {} → {}",
                    reasons(&decisions.before),
                    reasons(&decisions.after)
                )?;
            }
        }
        Ok(())
    }
}

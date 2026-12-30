use outbound_policy_core::{report::*, *};
use serde_json::{Value, json};

const BILLING: &str = include_str!("../../../examples/billing.json");

fn config() -> Value {
    serde_json::from_str(BILLING).unwrap()
}

#[test]
fn reads_spec_example_and_optional_constraints() {
    let policy = Policy::parse_schema(BILLING).unwrap();
    assert_eq!(policy.version(), "billing-07");
    assert_eq!(policy.mode(), Mode::ReportOnly);
    assert_eq!(policy.rules()[0].path.as_deref(), Some("/v1/invoices"));
    assert!(policy.rules()[0].ips.is_none());
    let mut data = config();
    data["rules"] = json!([]);
    assert!(
        Policy::parse_schema(&data.to_string())
            .unwrap()
            .rules()
            .is_empty()
    );
}

#[test]
fn p03_rejects_unknown_version_and_duplicate_ids() {
    let mut data = config();
    data["schema_version"] = json!(2);
    assert_eq!(
        Policy::parse_schema(&data.to_string()).err(),
        Some(ConfigError::UnsupportedVersion)
    );
    let mut data = config();
    data["rules"] = json!([data["rules"][0], data["rules"][0]]);
    assert_eq!(
        Policy::parse_schema(&data.to_string()).err(),
        Some(ConfigError::DuplicateId { index: 1 })
    );
}

#[test]
fn p03_rejects_missing_ambiguous_or_unknown_fields() {
    let mut data = config();
    data.as_object_mut().unwrap().remove("mode");
    assert!(Policy::parse_schema(&data.to_string()).is_err());
    for (key, value) in [
        ("path", Value::Null),
        ("ips", Value::Null),
        ("ips", json!([])),
        ("ip", json!(["192.0.2.1"])),
        ("origin", json!("https://*.example")),
        ("methods", json!([])),
        ("id", json!("bad id")),
    ] {
        let mut data = config();
        data["rules"][0][key] = value;
        assert!(Policy::parse_schema(&data.to_string()).is_err(), "{key}");
    }
    let repeated = BILLING.replace("\"report_only\"", "\"enforce\", \"mode\": \"discovery\"");
    assert!(Policy::parse_schema(&repeated).is_err());
}

#[test]
fn unknown_keys_do_not_leak_through_errors() {
    let mut data = config();
    data["private-value"] = json!("sensitive");
    let error = Policy::parse_schema(&data.to_string()).err().unwrap();
    assert_eq!(
        serde_json::to_value(error).unwrap(),
        json!("invalid_schema")
    );
}

#[test]
fn stable_report_distinguishes_skipped_guard_from_pass() {
    let decision = Decision {
        verdict: Verdict::Deny,
        reason: ReasonCode::ExplicitDeny,
        rule_ids: ["z".into(), "a".into()].into(),
    };
    let event = Report {
        schema_version: 1,
        policy_version: "billing-07",
        unix_seconds: 0,
        mode: Mode::Enforce,
        client: Some("billing"),
        call_site: None,
        notification: Notification::PolicyViolation,
        internal_exception: false,
        destination: Destination::LocalAlias("host-1"),
        method: "POST",
        policy_decision: &decision,
        guard_decision: GuardDecision::NotRun,
        action: Action::Block,
        outcome: Outcome::NotSent,
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!({
            "schema_version":1, "policy_version":"billing-07", "unix_seconds":0,
            "mode":"enforce","client":"billing","destination":{"local_alias":"host-1"},
            "method":"POST","policy_decision":{"verdict":"deny","reason":"explicit_deny","rule_ids":["a","z"]},
            "notification":"policy_violation","internal_exception":false,"guard_decision":"not_run","action":"block","outcome":"not_sent"
        })
    );
}

#[test]
fn rejects_non_policy_and_unknown_decision_reasons() {
    for reason in ["audit_failed", "connection_failed", "future_code"] {
        let input = serde_json::json!({"verdict":"invalid","reason":reason,"rule_ids":[]});
        assert!(serde_json::from_value::<outbound_policy_core::Decision>(input).is_err());
    }
}

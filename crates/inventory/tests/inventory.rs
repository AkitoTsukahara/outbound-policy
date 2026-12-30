use outbound_policy_core::{CompiledPolicy, Policy};
use outbound_policy_guard::{diagnostics::*, *};
use outbound_policy_inventory::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const P1: &str = include_str!("../../../fixtures/inventory/policy-1.json");
const P2: &str = include_str!("../../../fixtures/inventory/policy-2.json");
const E1: &str = include_str!("../../../fixtures/inventory/events-1.jsonl");
const E2: &str = include_str!("../../../fixtures/inventory/events-2.jsonl");

fn policy(s: &str) -> CompiledPolicy {
    Policy::parse_schema(s).unwrap().compile().unwrap()
}
fn window(start: i64) -> Window {
    Window {
        environment: "test".into(),
        workload: "invoices".into(),
        clients: ["billing".into()].into(),
        start,
        end: start + 100,
        sampling_percent: 100,
        dropped: 0,
        alias_scope: None,
    }
}
fn origins() -> BTreeSet<String> {
    ["old", "new", "notify"]
        .map(|s| format!("https://{s}.example"))
        .into()
}
fn load(p: &str, lines: &str, w: Window) -> Inventory {
    let config = policy(p);
    let mut c = Collector::new(&config, w, origins()).unwrap();
    for line in lines.lines() {
        c.record_json(line).unwrap();
    }
    c.finish()
}
fn first() -> Value {
    serde_json::from_str(E2.lines().next().unwrap()).unwrap()
}

#[test]
fn e03_stable_reports_and_policy_changes() {
    let a = load(P1, E1, window(100));
    let b = load(P2, E2, window(200));
    let reversed = load(
        P2,
        &E2.lines().rev().collect::<Vec<_>>().join("\n"),
        window(200),
    );
    assert_eq!(b.to_string(), reversed.to_string());
    assert_eq!(
        serde_json::to_vec(&b).unwrap(),
        serde_json::to_vec(&reversed).unwrap()
    );
    assert_eq!(json!(a.compare(&b)), json!(a.compare(&reversed)));
    assert!(a.drafts().is_empty());
    assert_eq!(b.rows().len(), 2);
    let row = &b.rows()[1];
    assert_eq!(
        (row.first_seen, row.last_seen, row.counts.sent),
        (210, 290, 2)
    );
    assert_eq!(row.methods["POST"].total, 2);
    assert_eq!(b.drafts().len(), 2);
    assert!(b.unobserved_allow_ids().contains("old"));
    assert!(b.to_string().contains("未承認・パス要確認"));
    for draft in b.drafts() {
        assert!(draft.path_review_required && !draft.approved);
        assert!(Policy::parse_schema(&json!(draft).to_string()).is_err());
        let mut config: Value = serde_json::from_str(P2).unwrap();
        config["rules"] = json!([draft]);
        assert!(Policy::parse_schema(&config.to_string()).is_err());
    }
    let diff = a.compare(&b);
    assert!(diff.policy_version_changed);
    let d = diff.difference.unwrap();
    assert_eq!(
        d.new[0].destination,
        Endpoint::PublicOrigin("https://new.example".into())
    );
    assert_eq!(
        d.continuing[0].destination,
        Endpoint::PublicOrigin("https://notify.example".into())
    );
    assert_eq!(
        d.not_observed_this_period[0].destination,
        Endpoint::PublicOrigin("https://old.example".into())
    );
    assert!(d.changes[0].changed_decisions.contains_key("POST"));
    assert_eq!(b.compare(&reversed).difference.unwrap().changes.len(), 0);
}

#[test]
fn e02_missing_or_different_coverage_suppresses_diff() {
    let a = load(P1, E1, window(100));
    for reason in [
        Incompatible::Workload,
        Incompatible::Environment,
        Incompatible::Clients,
        Incompatible::Sampling,
        Incompatible::MissingEvents,
    ] {
        let mut w = window(200);
        match reason {
            Incompatible::Workload => w.workload = "batch".into(),
            Incompatible::Environment => w.environment = "prod".into(),
            Incompatible::Clients => {
                w.clients.insert("other".into());
            }
            Incompatible::Sampling => w.sampling_percent = 50,
            Incompatible::MissingEvents => w.dropped = 2,
            _ => unreachable!(),
        }
        let b = load(P2, E2, w);
        let diff = a.compare(&b);
        assert_eq!(diff.incomparable, vec![reason]);
        assert!(diff.difference.is_none());
        assert!(diff.to_string().contains("比較不能"));
        if reason == Incompatible::MissingEvents {
            assert!(b.incomplete());
        }
    }
}

#[test]
fn e01_untrusted_values_never_reach_output_or_errors() {
    let p = policy(P2);
    let mut c = Collector::new(&p, window(200), origins()).unwrap();
    for (key, value) in [
        (
            "destination",
            json!({"public_origin":"https://marker.example/path?key=marker"}),
        ),
        (
            "destination",
            json!({"public_origin":"https://marker.example"}),
        ),
        ("destination", json!({"local_alias":"marker"})),
        ("client", json!("marker")),
        ("method", json!("marker")),
        ("policy_version", json!("marker")),
        ("headers", json!("marker")),
        ("unix_seconds", json!(300)),
        ("schema_version", json!(3)),
        (
            "policy_decision",
            json!({"verdict":"allow","reason":"explicit_allow","rule_ids":["marker"]}),
        ),
    ] {
        let mut e = first();
        e[key] = value;
        let err = c.record_json(&e.to_string()).unwrap_err();
        assert!(!format!("{err:?}").contains("marker"));
    }
    let mut e = first();
    e["call_site"] = json!("marker");
    c.record_json(&e.to_string()).unwrap();
    let b = c.finish();
    assert_eq!(b.rows().len(), 1);
    assert!(b.incomplete());
    assert!(!format!("{}{}", b, json!(b)).contains("marker"));
}

#[test]
fn e04_only_confirmed_public_discovery_misses_become_drafts() {
    let mut config: Value = serde_json::from_str(P2).unwrap();
    config["rules"][0]["effect"] = json!("deny");
    let p = policy(&config.to_string());
    let mut scope = window(200);
    scope.alias_scope = Some("map-0123456789abcdef0123456789abcdef".into());
    let mut c = Collector::new(&p, scope, origins()).unwrap();
    let mut denied = first();
    denied["destination"] = json!({"public_origin":"https://old.example"});
    denied["policy_decision"] =
        json!({"verdict":"deny","reason":"explicit_deny","rule_ids":["old"]});
    c.record_json(&denied.to_string()).unwrap();
    let mut unknown = first();
    unknown["outcome"] = json!("delivery_unknown");
    c.record_json(&unknown.to_string()).unwrap();
    let mut blocked = first();
    blocked["action"] = json!("block");
    blocked["outcome"] = json!("not_sent");
    blocked["guard_decision"] = json!({"block":"address_forbidden"});
    blocked["destination"] = json!({"local_alias":"map-0123456789abcdef0123456789abcdef-0123456789abcdef0123456789abcdef"});
    blocked["notification"] = json!("guard_blocked");
    c.record_json(&blocked.to_string()).unwrap();
    let b = c.finish();
    assert!(b.drafts().is_empty());
    assert_eq!(b.rows().iter().map(|r| r.counts.blocked).sum::<u64>(), 1);
    assert_eq!(
        b.rows()
            .iter()
            .map(|r| r.counts.delivery_unknown)
            .sum::<u64>(),
        1
    );
    let report = load(
        &P2.replace("discovery", "report_only"),
        &E2.replace("discovery", "report_only")
            .replace("\"none\"", "\"policy_violation\""),
        window(200),
    );
    assert!(report.drafts().is_empty());
}

#[test]
fn e01_e04_callback_and_saved_keyed_aliases_agree() {
    let p = policy(P1);
    let mut org = Organization {
        environment: "test".into(),
        protected_hosts: vec![],
        internal: vec![],
        protected: vec![],
        exceptions: vec![],
    };
    org.exceptions.push(Exception {
        id: "marker".into(),
        environment: "test".into(),
        client: "billing".into(),
        origin: "https://notify.example".into(),
        networks: vec!["10.0.0.0/24".parse().unwrap()],
        purpose: "marker".into(),
        owner: "team".into(),
        approver: "admin".into(),
        expires_unix: 500,
    });
    let guard = Guard::new(policy(P1), org, Route::DedicatedDirectHttps).unwrap();
    let observe = |key, start| {
        let d = Diagnostics::with_alias_key(
            Labels {
                clients: ["billing".into()].into(),
                ..Labels::default()
            },
            key,
        )
        .unwrap();
        let mut w = window(start);
        w.alias_scope = d.alias_scope().map(str::to_owned);
        let mut live = Collector::new(&p, w.clone(), origins()).unwrap();
        let mut saved = String::new();
        let url = "https://notify.example/marker?token=marker";
        let execution = d.execute(
            &guard,
            Request {
                client: "billing",
                method: "POST",
                call_site: None,
                raw_url: url,
                adapter_url: url,
                unix_seconds: start,
            },
            |_| Answer::Complete {
                a: vec!["10.0.0.1".parse().unwrap()],
                aaaa: vec![],
            },
            || Some(100),
            |plan| {
                let peer = plan.peer();
                plan.connected(peer)?.before_send(&guard, Some(100))
            },
            |event| {
                saved = json!(event).to_string();
                live.record(event)
            },
        );
        assert_eq!(execution.result, Ok(()));
        assert_eq!(execution.audit, Ok(()));
        let report = load(P1, &saved, w);
        assert_eq!(json!(report), json!(live.finish()));
        assert!(report.drafts().is_empty());
        assert_eq!(report.rows()[0].counts.internal_exception, 1);
        let output = format!("{saved}{}{}", report, json!(report));
        assert!(!output.contains("notify.example") && !output.contains("marker"));
        report
    };
    let a = observe([1; 32], 100);
    let b = observe([1; 32], 200);
    assert_eq!(a.compare(&b).difference.unwrap().continuing.len(), 1);
    let other = observe([2; 32], 200);
    assert!(
        a.compare(&other)
            .incomparable
            .contains(&Incompatible::AliasScope)
    );
}

#[test]
fn constrained_rules_are_referenced_without_disclosing_paths() {
    let mut config: Value = serde_json::from_str(P2).unwrap();
    config["rules"][0]["origin"] = json!("HTTPS://NOTIFY.EXAMPLE:443");
    config["rules"][0]["path"] = json!("/marker");
    let b = load(&config.to_string(), E2, window(200));
    assert!(b.drafts()[1].related_rule_ids.contains("old"));
    assert!(!format!("{b}{}", json!(b)).contains("marker"));
    config["rules"][0].as_object_mut().unwrap().remove("path");
    let p = policy(&config.to_string());
    let mut c = Collector::new(&p, window(200), origins()).unwrap();
    assert_eq!(
        c.record_json(E2.lines().next().unwrap()),
        Err(Error::PolicyMismatch)
    );
    assert!(c.finish().drafts().is_empty());
}

#[test]
fn client_boundaries_method_deduplication_and_alias_scope() {
    let p = policy(P2);
    let mut w = window(200);
    w.clients.insert("batch".into());
    let mut c = Collector::new(&p, w, origins()).unwrap();
    for (client, method) in [
        ("batch", "GET"),
        ("billing", "GET"),
        ("billing", "POST"),
        ("billing", "POST"),
    ] {
        let mut event = first();
        event["client"] = json!(client);
        event["method"] = json!(method);
        c.record_json(&event.to_string()).unwrap();
    }
    let b = c.finish();
    assert_eq!(b.rows().len(), 2);
    assert_eq!(b.rows()[1].counts.total, 3);
    assert_eq!(b.drafts()[1].methods.len(), 2);
    let mut e = first();
    e["destination"] = json!({"local_alias":"host-1"});
    let a = load(P2, &e.to_string(), window(200));
    assert!(a.drafts().is_empty());
    assert!(a.rows().is_empty() && a.incomplete());
    assert_eq!(
        a.compare(&a).incomparable,
        vec![Incompatible::MissingEvents]
    );
}

#[test]
fn delivery_unknown_does_not_count_as_a_confirmed_send() {
    let mut unknown = first();
    unknown["outcome"] = json!("delivery_unknown");
    let a = load(P2, &unknown.to_string(), window(200));
    let b = load(P2, &first().to_string(), window(200));
    let diff = a.compare(&b).difference.unwrap();
    assert_eq!(diff.new.len(), 1);
    assert!(diff.continuing.is_empty());
    let mut w = window(200);
    w.end = 301;
    let longer = load(P2, E2, w);
    assert!(
        a.compare(&longer)
            .incomparable
            .contains(&Incompatible::Duration)
    );
}

#[test]
fn saved_drafts_require_a_confirmed_miss_in_one_event() {
    let mut config: Value = serde_json::from_str(P1).unwrap();
    config["rules"][1]["path"] = json!("/invoices");
    let p = policy(&config.to_string());
    let collector = || Collector::new(&p, window(100), origins()).unwrap();
    let sent = E1.lines().next().unwrap();
    let mut miss = first();
    miss["policy_version"] = json!("billing-01");
    miss["unix_seconds"] = json!(125);
    let make = |miss: &Value| {
        let mut c = collector();
        c.record_json(sent).unwrap();
        c.record_json(&miss.to_string()).unwrap();
        json!(c.finish())
    };
    let valid = make(&miss);
    assert_eq!(valid["drafts"].as_array().unwrap().len(), 1);
    assert_eq!(
        json!(collector().read_snapshot(&valid.to_string()).unwrap()),
        valid
    );
    let mut legacy = valid.clone();
    legacy["schema_version"] = json!(2);
    legacy["rows"][0]["counts"]
        .as_object_mut()
        .unwrap()
        .remove("sent_no_match");
    legacy["rows"][0]["methods"]["POST"]
        .as_object_mut()
        .unwrap()
        .remove("sent_no_match");
    assert!(collector().read_snapshot(&legacy.to_string()).is_err());
    miss["outcome"] = json!("delivery_unknown");
    let mut mixed = make(&miss);
    assert_eq!(mixed["drafts"], json!([]));
    assert!(collector().read_snapshot(&mixed.to_string()).is_ok());
    mixed["drafts"] = valid["drafts"].clone();
    assert!(collector().read_snapshot(&mixed.to_string()).is_err());
    mixed["drafts"] = json!([]);
    mixed["rows"][0]["counts"]["delivery_unknown"] = json!(0);
    mixed["rows"][0]["counts"]["sent"] = json!(2);
    assert!(collector().read_snapshot(&mixed.to_string()).is_err());
}

#[test]
fn exploratory_differences_and_violation_classification_have_distinct_requirements() {
    let a = load(P1, E1, window(100));
    let b = load(P2, E2, window(200));
    assert!(a.compare(&b).can_classify_violations());
    let overlap = load(P1, E1, window(110));
    let sample = |start| Window {
        sampling_percent: 50,
        ..window(start)
    };
    let first = load(P1, E1, sample(100));
    let second = load(P2, E2, sample(200));
    for (comparison, reason) in [
        (a.compare(&overlap), Incompatible::OverlappingWindows),
        (b.compare(&a), Incompatible::ReversedWindows),
        (first.compare(&second), Incompatible::PartialSample),
    ] {
        assert!(comparison.difference.is_some());
        assert!(comparison.incomparable.is_empty());
        assert!(!comparison.can_classify_violations());
        assert_eq!(comparison.violation_incomparable, vec![reason]);
        assert!(comparison.to_string().contains("比較不能"));
    }
    let mixed = a.compare(&second);
    assert!(mixed.difference.is_none());
    assert_eq!(
        mixed.violation_incomparable,
        vec![Incompatible::Sampling, Incompatible::PartialSample]
    );
}

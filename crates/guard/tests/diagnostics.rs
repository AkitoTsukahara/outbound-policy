mod common;
use common::*;
use outbound_policy_core::{Policy, ReasonCode::*, report::*};
use outbound_policy_guard::{diagnostics::*, *};
use serde_json::{Value, json};

const API: &str = "https://api.example";
const PUBLIC: &str = "8.0.0.1";

fn guard(mode: &str) -> Guard {
    Guard::new(policy(mode, API), org(API), Route::DedicatedDirectHttps).unwrap()
}

fn req(url: &str) -> Request<'_> {
    Request {
        client: "app",
        method: "GET",
        raw_url: url,
        adapter_url: url,
        call_site: Some("invoice"),
        unix_seconds: 123,
    }
}

fn collect(d: &Diagnostics, g: &Guard, r: Request<'_>, ip: &str) -> Value {
    let mut event = Value::Null;
    let execution = d.execute(
        g,
        r,
        |_| answers(&[ip]),
        || Some(9),
        |plan| {
            let peer = plan.peer();
            plan.connected(peer)?.before_send(g, Some(9))?;
            Ok(("Authorization: Bearer marker", "marker-body"))
        },
        |report| {
            event = serde_json::to_value(report)?;
            Ok::<_, serde_json::Error>(())
        },
    );
    assert_eq!(execution.audit, Ok(()));
    assert!(!event.to_string().contains("marker"));
    event
}

#[test]
fn e01_minimal_report_and_normalized_public_origin() {
    let d = Diagnostics::new(Labels {
        clients: ["app".into()].into(),
        call_sites: ["invoice".into()].into(),
        public_origins: [API.into()].into(),
    })
    .unwrap();
    let g = guard("report_only");
    let report = collect(
        &d,
        &g,
        req("HTTPS://API.EXAMPLE:443/marker-path?token=marker"),
        PUBLIC,
    );
    assert_eq!(
        report,
        json!({
            "schema_version":2,"policy_version":"test","unix_seconds":123,"mode":"report_only",
            "client":"app","call_site":"invoice","method":"GET","destination":{"public_origin":API},
            "internal_exception":false,"policy_decision":{"verdict":"allow","reason":"explicit_allow","rule_ids":["one"]},
            "guard_decision":"pass","action":"send","outcome":"sent","notification":"none"
        })
    );
    let internal = collect(&d, &g, req(API), "10.1.1.2");
    assert_eq!(internal["destination"], json!({"local_alias":"host-1"}));
    assert_eq!(internal["internal_exception"], true);
    assert_eq!(internal["outcome"], "sent");
}

#[test]
fn e01_unknown_hosts_and_unregistered_metadata_never_appear() {
    let d = Diagnostics::default();
    let g = guard("discovery");
    for url in [
        "https://marker.example/first",
        "https://MARKER.example:443/marker?marker",
    ] {
        let mut r = req(url);
        r.client = "marker-client";
        r.call_site = Some("marker-site");
        r.method = "marker-method";
        let event = collect(&d, &g, r, PUBLIC);
        assert_eq!(event["destination"], json!({"local_alias":"host-1"}));
        assert_eq!(event["method"], "UNKNOWN");
        assert!(event["client"].is_null());
        assert!(event.get("call_site").is_none());
    }
    let other = collect(&d, &g, req("https://marker.example:8443"), PUBLIC);
    assert_eq!(other["destination"], json!({"local_alias":"host-2"}));
    let invalid = collect(
        &d,
        &g,
        req("https://marker:marker@api.example/marker"),
        PUBLIC,
    );
    assert_eq!(invalid["destination"], "unknown");
    assert_eq!(invalid["guard_decision"], "not_run");
    assert_eq!(invalid["action"], "block");
    assert_eq!(invalid["policy_decision"]["reason"], "invalid_url");
    assert!(
        Diagnostics::new(Labels {
            public_origins: ["https://api.example/marker".into()].into(),
            ..Labels::default()
        })
        .is_err()
    );
}

#[test]
fn e02_audit_loss_is_counted_separately_and_never_retries() {
    let d = Diagnostics::default();
    let g = guard("enforce");
    let mut attempts = 0;
    for (i, result) in [Ok(200), Err(DeliveryUnknown), Err(ConnectionFailed)]
        .into_iter()
        .enumerate()
    {
        let execution = d.execute(
            &g,
            req(API),
            |_| answers(&[PUBLIC]),
            || None,
            |_| {
                attempts += 1;
                result
            },
            |_| Err("marker-write-error"),
        );
        assert_eq!(execution.result, result);
        assert_eq!(execution.audit, Err(AuditError::AuditFailed));
        assert_eq!(d.dropped(), (i + 1) as u64);
        assert_eq!(attempts, i + 1);
    }
    let execution: Execution<()> = d.execute(
        &g,
        req("https://other.example"),
        |_| panic!(),
        || None,
        |_| panic!(),
        |event| {
            assert!(event.guard_decision == GuardDecision::NotRun);
            assert_eq!(event.notification, Notification::PolicyViolation);
            Err("marker")
        },
    );
    assert_eq!(execution.result, Err(NoMatch));
    assert_eq!(execution.audit, Err(AuditError::AuditFailed));
    assert_eq!(d.dropped(), 4);
}

#[test]
fn guard_precedes_policy_alert_and_retains_resolved_rule_ids() {
    let config = json!({
        "schema_version":1,"policy_version":"v1","mode":"report_only",
        "rules":[{"id":"deny-ip","client":"app","effect":"deny","origin":API,"methods":["GET"],"ips":["127.0.0.0/8"]}]
    });
    let g = Guard::new(
        Policy::parse_schema(&config.to_string())
            .unwrap()
            .compile()
            .unwrap(),
        org(API),
        Route::DedicatedDirectHttps,
    )
    .unwrap();
    let event = collect(&Diagnostics::default(), &g, req(API), "127.0.0.1");
    assert_eq!(
        event["policy_decision"],
        json!({"verdict":"deny","reason":"explicit_deny","rule_ids":["deny-ip"]})
    );
    assert_eq!(
        event["guard_decision"],
        json!({"block":"address_forbidden"})
    );
    assert_eq!(event["notification"], "guard_blocked");
    assert_eq!(event["outcome"], "not_sent");
}

#[test]
fn mode_changes_enforcement_only_and_never_disables_guard() {
    for mode in ["discovery", "report_only", "enforce"] {
        let g = guard(mode);
        let d = Diagnostics::default();
        let event = collect(&d, &g, req("https://unlisted.example"), PUBLIC);
        assert_eq!(
            event["policy_decision"],
            json!({"verdict":"deny","reason":"no_match","rule_ids":[]})
        );
        assert_eq!(event["action"] == "send", mode != "enforce");
        assert_eq!(
            event["notification"] == "policy_violation",
            mode != "discovery"
        );
        let blocked = collect(&d, &g, req(API), "169.254.169.254");
        assert_eq!(blocked["notification"], "guard_blocked");
        assert_eq!(blocked["action"], "block");
        assert_eq!(blocked["policy_decision"]["verdict"], "allow");
    }
}

#[test]
fn release_guard_contract_is_independent_of_policy_mode() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../fixtures/guard-regression.json")).unwrap();
    for mode in ["discovery", "report_only", "enforce"] {
        let diagnostics = Diagnostics::default();
        let guard = guard(mode);
        for case in &cases {
            let report = collect(
                &diagnostics,
                &guard,
                req("https://api.example/marker?token=marker"),
                case["ip"].as_str().unwrap(),
            );
            assert_eq!(report["policy_decision"]["verdict"], "allow");
            assert_eq!(report["action"], case["action"]);
            assert_eq!(report["outcome"], case["outcome"]);
            assert!(!report.to_string().contains("api.example"));
            if case["action"] == "block" {
                assert_eq!(report["guard_decision"]["block"], "address_forbidden");
            }
        }
    }
}

#[test]
fn readme_get_is_blocked_before_dns_only_in_enforce() {
    let shown = include_str!("../../../README.md")
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    assert_eq!(
        shown,
        include_str!("../../../examples/billing-enforce.json").trim()
    );
    for (source, observe) in [
        (shown, false),
        (include_str!("../../../examples/billing.json"), true),
    ] {
        let g = Guard::new(
            Policy::parse_schema(source).unwrap().compile().unwrap(),
            org("https://notify.example"),
            Route::DedicatedDirectHttps,
        )
        .unwrap();
        let mut r = req("https://notify.example/v1/invoices");
        r.client = "billing";
        let mut resolved = false;
        let mut sent = false;
        let d = Diagnostics::new(Labels::default()).unwrap();
        let execution = d.execute(
            &g,
            r,
            |_| {
                resolved = true;
                answers(&[PUBLIC])
            },
            || Some(9),
            |plan| {
                let peer = plan.peer();
                plan.connected(peer)?.before_send(&g, Some(9))?;
                sent = true;
                Ok(())
            },
            |report| {
                assert_eq!(report.policy_decision.reason, NoMatch);
                assert_eq!(report.notification, Notification::PolicyViolation);
                Ok::<_, ()>(())
            },
        );
        assert_eq!(
            execution.result,
            if observe { Ok(()) } else { Err(NoMatch) }
        );
        assert_eq!((resolved, sent), (observe, observe));
    }
}

#[test]
fn shared_recorder_does_not_serialize_pending_transports() {
    use std::task::{Context, Poll, Waker};
    for d in [
        Diagnostics::default(),
        Diagnostics::with_alias_key(Labels::default(), [7; 32]).unwrap(),
    ] {
        let g = guard("enforce");
        let mut cx = Context::from_waker(Waker::noop());
        let mut slow_alias = Value::Null;
        let fast;
        {
            let mut waiting = true;
            let slow = d.execute_async(
                &g,
                req(API),
                |_| async { answers(&[PUBLIC]) },
                || Some(9),
                |_| {
                    std::future::poll_fn(|cx| {
                        if std::mem::take(&mut waiting) {
                            cx.waker().wake_by_ref();
                            Poll::Pending
                        } else {
                            Poll::Ready(Err::<(), _>(ConnectionFailed))
                        }
                    })
                },
                |r| {
                    slow_alias = json!(r.destination);
                    Err(())
                },
            );
            let mut slow = std::pin::pin!(slow);
            assert!(slow.as_mut().poll(&mut cx).is_pending());
            fast = collect(&d, &g, req(API), PUBLIC);
            assert_eq!(d.dropped(), 0);
            let Poll::Ready(done) = slow.as_mut().poll(&mut cx) else {
                panic!()
            };
            assert_eq!(done.audit, Err(AuditError::AuditFailed));
            assert_eq!(json!(done.audit.err()), "audit_failed");
        }
        assert_eq!(slow_alias, fast["destination"]);
        assert!(slow_alias["local_alias"].is_string());
        assert_eq!(d.dropped(), 1);
    }
}

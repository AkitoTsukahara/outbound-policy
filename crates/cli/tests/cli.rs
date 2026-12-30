use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn run(args: &[&str], input: &str, code: i32) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_outbound-policy"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .arg("--json")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(code), "{result:?}");
    let (data, empty) = if matches!(code, 2 | 3) {
        (result.stderr, result.stdout)
    } else {
        (result.stdout, result.stderr)
    };
    assert!(empty.is_empty());
    assert!(!String::from_utf8_lossy(&data).contains("secret"));
    serde_json::from_slice(&data).unwrap()
}
const POLICY: &str = "examples/billing.json";
#[test]
fn validation_and_offline_verdicts() {
    assert_eq!(run(&["validate", POLICY], "", 0)["valid"], true);
    assert_eq!(
        run(&["validate", "-"], "secret", 2)["error"],
        "config_invalid"
    );
    assert_eq!(
        run(&["validate", "missing-secret"], "", 3)["error"],
        "io_failed"
    );
    let inputs = include_str!("../../../fixtures/observations.jsonl");
    let decisions = run(&["evaluate", POLICY, "-"], inputs, 1);
    let expected: Value =
        serde_json::from_str(include_str!("../../../fixtures/billing-decisions.json")).unwrap();
    assert_eq!(decisions, expected);
    assert_eq!(decisions[0]["verdict"], "allow");
    assert_eq!(decisions[1]["reason"], "no_match");
    run(&["evaluate", POLICY, "-"], &format!("{inputs}secret"), 2);
    run(&["evaluate", POLICY, "-"], "", 2);
    let pending = run(&["evaluate", "fixtures/ip-policy.json", "-"], inputs, 4);
    assert_eq!(pending[0]["verdict"], "pending");
    let invalid = run(
        &["evaluate", POLICY, "-"],
        r#"{"client":"billing","method":"POST","raw_url":"secret"}"#,
        4,
    );
    assert_eq!(invalid[0]["verdict"], "invalid");
}
#[test]
fn saved_reports_and_review_only_drafts() {
    let [p, s, e] = [
        "fixtures/inventory/policy-1.json",
        "fixtures/inventory/scope-1.json",
        "fixtures/inventory/events-1.jsonl",
    ];
    let [q, t, f] = [
        "fixtures/inventory/policy-2.json",
        "fixtures/inventory/scope-2.json",
        "fixtures/inventory/events-2.jsonl",
    ];
    assert_eq!(run(&["audit", p, s, e], "", 0)["recorded"], 2);
    assert_eq!(run(&["audit", q, t, f], "", 1)["denied"], 3);
    run(&["audit", p, s, f], "", 2);
    run(&["audit", p, s, "-"], "", 2);
    assert_eq!(run(&["inventory", p, s, e], "", 0)["mode"], "discovery");
    let changed = include_str!("../../../fixtures/inventory/scope-1.json")
        .replace("\"dropped\": 0", "\"dropped\": 1");
    assert_eq!(run(&["audit", p, "-", e], &changed, 4)["incomplete"], true);
    assert!(run(&["diff", p, s, e, q, t, f], "", 0)["difference"].is_object());
    let draft = run(&["draft", q, t, f], "", 0);
    assert_eq!(draft["drafts"].as_array().unwrap().len(), 2);
    assert_eq!(draft["drafts"][0]["approved"], false);
}

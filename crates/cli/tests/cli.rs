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
    let overlap = run(&["diff", p, s, e, p, s, e], "", 4);
    assert!(overlap["difference"].is_object());
    assert_eq!(
        overlap["violation_incomparable"],
        serde_json::json!(["overlapping_windows"])
    );
    let draft = run(&["draft", q, t, f], "", 0);
    assert_eq!(draft["drafts"].as_array().unwrap().len(), 2);
    assert_eq!(draft["drafts"][0]["approved"], false);
}

#[test]
fn ide_checks_models_without_disclosing_inputs() {
    use serde_json::json;
    let policy = include_str!("../../../examples/billing.json");
    let request = json!({"op":"inspect","policy":policy,"observations":[{"client":"billing","method":"GET","raw_url":"https://notify.example/secret"}]});
    let response = run(&["ide"], &request.to_string(), 0);
    assert_eq!(response["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(response["core"], outbound_policy_core::VERSION);
    assert_eq!(response["decisions"][0]["reason"], "no_match");
    let invalid = json!({"op":"inspect","policy":policy.replace("https://notify.example","*"),"observations":[]});
    assert_eq!(
        run(&["ide"], &invalid.to_string(), 0)["config_error"]["invalid_rule"]["index"],
        0
    );

    let data = run(
        &[
            "inventory",
            "fixtures/inventory/policy-2.json",
            "fixtures/inventory/scope-2.json",
            "fixtures/inventory/events-2.jsonl",
        ],
        "",
        0,
    );
    let current = json!({"policy":include_str!("../../../fixtures/inventory/policy-2.json"),
        "scope":include_str!("../../../fixtures/inventory/scope-2.json"), "data":data.to_string()});
    let previous = json!({"policy":include_str!("../../../fixtures/inventory/policy-1.json"),
        "scope":include_str!("../../../fixtures/inventory/scope-1.json"),"data":include_str!("../../../fixtures/inventory/events-1.jsonl")});
    let mut review = json!({"op":"review","current":current,"previous":previous});
    let response = run(&["ide"], &review.to_string(), 0);
    let text = response["report"].as_str().unwrap();
    assert!(text.contains("新規違反") && text.contains("未承認"));
    let events: Vec<Value> = include_str!("../../../fixtures/inventory/events-2.jsonl")
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    review["current"]["data"] = json!(json!(events).to_string());
    assert_eq!(run(&["ide"], &review.to_string(), 0), response);
    review["current"]["data"] = json!(data.to_string().replace("new.example", "secret.example"));
    run(&["ide"], &review.to_string(), 2);
    review["current"]["data"] = json!(
        data.to_string()
            .replace("\"approved\":false", "\"approved\":true")
    );
    run(&["ide"], &review.to_string(), 2);
}

#[test]
fn shared_release_contract() {
    use outbound_policy_core::{Policy, offline::Observation};
    let mut data: Value =
        serde_json::from_str(include_str!("../../../fixtures/conformance.json")).unwrap();
    let inputs = data["observations"].as_array().unwrap();
    let lines = inputs
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    let requests: Vec<Observation> = serde_json::from_value(data["observations"].clone()).unwrap();
    for mode in ["discovery", "report_only", "enforce"] {
        data["policy"]["mode"] = mode.into();
        let source = data["policy"].to_string();
        let policy = Policy::parse_schema(&source).unwrap().compile().unwrap();
        let actual: Vec<_> = requests.iter().map(|r| r.evaluate(&policy)).collect();
        assert_eq!(serde_json::json!(actual), data["decisions"]);
        let file =
            std::env::temp_dir().join(format!("outbound-{}-{mode}.jsonl", std::process::id()));
        let mut fd = std::fs::File::create_new(&file).unwrap();
        fd.write_all(lines.as_bytes()).unwrap();
        drop(fd);
        let cli = run(&["evaluate", "-", file.to_str().unwrap()], &source, 4);
        std::fs::remove_file(file).unwrap();
        assert_eq!(cli, data["decisions"]);
    }
}

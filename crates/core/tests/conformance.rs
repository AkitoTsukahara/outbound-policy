use outbound_policy_core::{Policy, offline::Observation};
use serde_json::Value;

#[test]
fn shared_release_contract() {
    let mut data: Value =
        serde_json::from_str(include_str!("../fixtures/conformance.json")).unwrap();
    let requests: Vec<Observation> = serde_json::from_value(data["observations"].take()).unwrap();
    assert_eq!(requests.len(), 12);
    for mode in ["discovery", "report_only", "enforce"] {
        data["policy"]["mode"] = mode.into();
        let policy = Policy::parse_schema(&data["policy"].to_string())
            .unwrap()
            .compile()
            .unwrap();
        let actual: Vec<_> = requests.iter().map(|r| r.evaluate(&policy)).collect();
        assert_eq!(serde_json::json!(actual), data["decisions"]);
    }
}

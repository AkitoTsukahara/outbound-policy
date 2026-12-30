//! Run with --json to get a machine-readable local report.
use outbound_policy_core::Policy;
use outbound_policy_inventory::{Collector, Inventory, Window};

fn load(json: &str, lines: &str, start: i64) -> Inventory {
    let policy = Policy::parse_schema(json).unwrap().compile().unwrap();
    let window = Window {
        environment: "test".into(),
        workload: "invoices".into(),
        clients: ["billing".into()].into(),
        start,
        end: start + 100,
        sampling_percent: 100,
        dropped: 0,
        alias_scope: None,
    };
    let origins = ["old", "notify", "new"]
        .map(|name| format!("https://{name}.example"))
        .into();
    let mut collector = Collector::new(&policy, window, origins).unwrap();
    for line in lines.lines() {
        collector.record_json(line).unwrap();
    }
    collector.finish()
}

fn main() {
    let previous = load(
        include_str!("../../../fixtures/inventory/policy-1.json"),
        include_str!("../../../fixtures/inventory/events-1.jsonl"),
        100,
    );
    let current = load(
        include_str!("../../../fixtures/inventory/policy-2.json"),
        include_str!("../../../fixtures/inventory/events-2.jsonl"),
        200,
    );
    let diff = previous.compare(&current);
    if std::env::args().nth(1).as_deref() == Some("--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &serde_json::json!({"inventory":current,"comparison":diff})
            )
            .unwrap()
        );
    } else {
        println!("{current}\n{diff}");
    }
}

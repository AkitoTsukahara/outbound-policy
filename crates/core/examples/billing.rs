use outbound_policy_core::{ConfigError, Policy, RequestObservation, Resolution};

fn main() -> Result<(), ConfigError> {
    let policy =
        Policy::parse_schema(include_str!("../../../examples/billing-enforce.json"))?.compile()?;
    for method in ["POST", "GET"] {
        let result = policy.evaluate(&RequestObservation {
            client: "billing",
            method,
            raw_url: "https://notify.example/v1/invoices",
            resolution: Resolution::NotRun,
        });
        println!("{method}  {:?}  {:?}", result.verdict, result.reason);
    }
    Ok(())
}

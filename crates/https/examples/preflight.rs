//! Enforce denies this GET before DNS. No external services are needed.
use outbound_policy_core::{Policy, ReasonCode};
use outbound_policy_guard::{Organization, Route, diagnostics::Diagnostics};
use outbound_policy_https::{Client, Config, Method, Request};
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), ReasonCode> {
    let policy = Policy::parse_schema(
        r#"{
        "schema_version":1, "policy_version":"billing-01", "mode":"enforce",
        "rules":[{"id":"invoice","effect":"allow","client":"billing",
            "origin":"https://notify.example","methods":["POST"],"path":"/v1/invoices"}]
    }"#,
    )
    .and_then(Policy::compile)
    .map_err(|_| ReasonCode::ConfigInvalid)?;
    let organization = Organization {
        environment: "demo".into(),
        protected_hosts: vec![],
        protected: vec![],
        internal: vec![],
        exceptions: vec![],
    };
    let config = Config {
        route: Route::DedicatedDirectHttps,
        resolver: "127.0.0.1:53".parse().unwrap(),
        timeout: Duration::from_secs(5),
        additional_roots_der: vec![],
    };
    let client = Client::new("billing", policy, organization, config)?;
    let mut diagnostics = Diagnostics::default();
    let request = Request::new(Method::Get, "https://notify.example/v1/invoices");
    let execution = client
        .send(request, &mut diagnostics, |report| {
            serde_json::to_writer_pretty(std::io::stdout().lock(), report)
        })
        .await;
    execution.audit?;
    assert_eq!(execution.result.err(), Some(ReasonCode::NoMatch));
    Ok(())
}

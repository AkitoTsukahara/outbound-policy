//! A synthetic DNS answer demonstrates blocking without opening a socket.
use outbound_policy_core::{Policy, ReasonCode};
use outbound_policy_guard::{
    Answer, Guard, Organization, Route,
    diagnostics::{Diagnostics, Labels, Request},
};
fn main() {
    let policy = Policy::parse_schema(include_str!("../../../examples/billing-enforce.json"))
        .unwrap()
        .compile()
        .unwrap();
    let guard = Guard::new(
        policy,
        Organization {
            environment: "demo".into(),
            protected_hosts: vec![],
            protected: vec![],
            internal: vec![],
            exceptions: vec![],
        },
        Route::DedicatedDirectHttps,
    )
    .unwrap();
    let url = "https://notify.example/v1/invoices";
    let mut diagnostics = Diagnostics::new(Labels {
        clients: ["billing".into()].into(),
        ..Labels::default()
    })
    .unwrap();
    let execution = diagnostics.execute(
        &guard,
        Request {
            client: "billing",
            method: "POST",
            raw_url: url,
            adapter_url: url,
            call_site: None,
            unix_seconds: 1_800_000_000,
        },
        |_| Answer::Complete {
            a: vec!["10.1.2.3".parse().unwrap()],
            aaaa: vec![],
        },
        || Some(1_800_000_000),
        |_| -> Result<(), ReasonCode> { unreachable!("unapproved internal address") },
        |report| serde_json::to_writer_pretty(std::io::stdout().lock(), report),
    );
    assert_eq!(execution.result, Err(ReasonCode::AddressForbidden));
    assert_eq!(execution.audit, Ok(()));
}

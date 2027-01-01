# outbound-policy-core

Evaluate an outbound HTTP request against a local policy. A rule can match the
client, origin, method, path and resolved IP addresses. Compile the policy once
and reuse it for multiple observations. Requires Rust 1.88 or later.

## Evaluate a request

This policy allows the billing client to send a POST to one endpoint.
The same request with GET has no matching rule and is denied.

```rust
use outbound_policy_core::{ConfigError, Policy, RequestObservation, Resolution, Verdict};

fn main() -> Result<(), ConfigError> {
    let policy = Policy::parse_schema(r#"{
        "schema_version": 1,
        "policy_version": "billing-01",
        "mode": "enforce",
        "rules": [{
            "id": "invoice",
            "effect": "allow",
            "client": "billing",
            "origin": "https://notify.example",
            "methods": ["POST"],
            "path": "/v1/invoices"
        }]
    }"#)?.compile()?;

    for (method, expected) in [("POST", Verdict::Allow), ("GET", Verdict::Deny)] {
        let decision = policy.evaluate(&RequestObservation {
            client: "billing",
            method,
            raw_url: "https://notify.example/v1/invoices",
            resolution: Resolution::NotRun,
        });
        assert_eq!(decision.verdict, expected);
    }
    Ok(())
}
```

## Interpret the decision

An explicit deny takes precedence over a matching allow. Treat `Pending` and
`Invalid` as unresolved. If a rule needs IP addresses, the caller supplies the
resolution result. The core performs no DNS lookup and sends no traffic.

An `Allow` verdict describes the supplied observation. It does not verify the
socket peer or authorize redirects. Enforce connection checks in the transport
layer. Keep raw request URLs and policy contents out of diagnostic logs.

[Policy specification](https://github.com/AkitoTsukahara/outbound-policy/blob/main/SPEC.md)
· [Threat model](https://github.com/AkitoTsukahara/outbound-policy/blob/main/THREAT_MODEL.md)
· [MIT license](https://github.com/AkitoTsukahara/outbound-policy/blob/main/LICENSE)

# outbound-policy

[![CI](https://github.com/AkitoTsukahara/outbound-policy/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/AkitoTsukahara/outbound-policy/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/license-MIT-186452)](LICENSE)

Define which HTTP destinations each server-side client can use. Rules match a client ID, origin and method, with optional path and IP constraints. Use the offline evaluator to review requests, or route supported traffic through the dedicated Rust HTTPS client to enforce a policy.

**[Documentation (installation, quickstart, configuration and usage)](https://akitotsukahara.github.io/outbound-policy/docs/)** · [Interactive demo](https://akitotsukahara.github.io/outbound-policy/?lang=en#playground) · [Rust](docs/rust.md) · [CLI](docs/cli.md) · [日本語](README.md)

Download the [0.1.0 source and Apple Silicon test kit](https://github.com/AkitoTsukahara/outbound-policy/releases/tag/v0.1.0) from GitHub Releases. The IDE plugin is pending release on JetBrains Marketplace. The examples below use reserved hostnames and run without sending HTTP requests.

## Add the Rust library

For a new project, run `cargo new --bin outbound-demo` and `cd outbound-demo`. The [quickstart](https://akitotsukahara.github.io/outbound-policy/docs/quickstart/) walks through complete Rust and Node.js examples without cloning this repository.

Add the [core crate](https://crates.io/crates/outbound-policy-core) to your app’s Cargo.toml. Copy [billing-enforce.json](examples/billing-enforce.json) next to Cargo.toml, put the Rust code below in src/main.rs and run `cargo run`.

```toml
[dependencies]
outbound-policy-core = "0.1.0"
```

```rust
use outbound_policy_core::{ConfigError, Policy, RequestObservation, Resolution};

fn main() -> Result<(), ConfigError> {
    let policy =
        Policy::parse_schema(include_str!("../billing-enforce.json"))?.compile()?;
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
```

Explicit denies take precedence. Missing matches are denied. Treat `Pending` and `Invalid` as unresolved. To block ordinary violations, use the dedicated HTTPS client in `enforce` mode. In `discovery` and `report_only`, requests that violate the policy may still be sent if the connection guard accepts them.

## Try a billing notification

Use this alternative route to try the source repository sample.

Install stable Rust and Git. Run the example from a fresh checkout.

```sh
git clone https://github.com/AkitoTsukahara/outbound-policy.git
cd outbound-policy
cargo run --locked -p outbound-policy-core --example billing
```

The [example policy](examples/billing-enforce.json) allows the billing client to POST to the invoice endpoint. The [input file](fixtures/observations.jsonl) contains two requests to the same URL.

| Method | Decision | Reason |
| --- | --- | --- |
| POST | Allow | Matches the invoice-notification rule |
| GET | Deny | No matching rule |

The [Rust example](crates/core/examples/billing.rs) evaluates both requests locally. Change the allowed method in examples/billing-enforce.json and run the evaluation again to see how the decisions change. Omitting a path constraint allows all paths on that origin.

## Other integrations

- **Node.js 22 or later** — Run `npm install @akito_tsukahara/outbound-policy@0.1.0` and try the [Node.js examples](packages/core/README.md). The offline evaluator returns a decision without opening a connection.
- **JSON webhooks** — The [Node.js and PHP adapters](docs/integrations.md) launch a separate native sender. Use trusted absolute paths to the executable, profile and policy. A delivery status of `delivery_unknown` means the recipient may have received the request. Check before retrying.
- **IntelliJ IDEA 2026.3** — Build the [plugin](docs/intellij.md) and CLI from the same commit. In Settings → Tools → Outbound Policy, select the trusted local CLI, run **Check CLI**, then apply. Mark Java files with a client ID to review request candidates. Treat UNKNOWN as unresolved. The plugin does not enforce runtime policy.

## Deployment limits

Only requests routed through the dedicated client are controlled. Other HTTP libraries, sockets and processes are unaffected. An offline allow decision alone does not verify DNS, the connected peer or TLS.

The native sender uses direct HTTPS over HTTP/1.1 and requires a trusted recursive DNS resolver. It does not follow redirects or retry automatically. Environments that require a proxy are unsupported. Review the [threat model](THREAT_MODEL.md) and [connection requirements](docs/development/connection-guard.md) before deploying.

[CLI reference](docs/cli.md) · [Security reporting](SECURITY.md) · [MIT license](LICENSE)

## Privacy, security and support

[Privacy and data handling](PRIVACY.md) · [Security reporting](SECURITY.md) · [Support](SUPPORT.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md)

# outbound-policy

[日本語](README.md)

Define which HTTP destinations each server-side client can use. Rules match a client ID, origin and method, with optional path and IP constraints. Use the offline evaluator to review requests, or route supported traffic through the dedicated Rust HTTPS client to enforce a policy.

**0.1.0 is a source preview.** The npm package, Rust crates and IntelliJ plugin have not been published. The examples below use reserved hostnames and run without sending HTTP requests.

## Try a billing notification

Install stable Rust and run these commands from the repository root.

```sh
cargo build --locked -p outbound-policy-cli
./target/debug/outbound-policy validate examples/billing-enforce.json
./target/debug/outbound-policy --json evaluate examples/billing-enforce.json fixtures/observations.jsonl
```

The [example policy](examples/billing-enforce.json) allows the billing client to POST to the invoice endpoint. The [input file](fixtures/observations.jsonl) contains two requests to the same URL.

| Method | Decision | Reason |
| --- | --- | --- |
| POST | Allow | Matches the invoice-notification rule |
| GET | Deny | No matching rule |

The last command exits with code 1 because the second request was denied. Inspect the [expected JSON](fixtures/billing-decisions.json). Change the allowed method in a copy of the policy and run the evaluation again to see how the decisions change. Omitting a path constraint allows all paths on that origin.

## Use the policy in your application

- **Node.js 22 or later** — Follow the [source build steps](docs/integrations.md) and the [Node.js examples](packages/core/README.md). The offline evaluator returns a decision without opening a connection.
- **JSON webhooks** — The [Node.js and PHP adapters](docs/integrations.md) launch a separate native sender. Use trusted absolute paths to the executable, profile and policy. A delivery status of `delivery_unknown` means the recipient may have received the request. Check before retrying.
- **IntelliJ IDEA 2026.1** — Build the [plugin](docs/intellij.md) and CLI from the same commit. In Settings → Tools → Outbound Policy, select the trusted local CLI, run **Check CLI**, then apply. Mark Java files with a client ID to review request candidates. Treat UNKNOWN as unresolved. The plugin does not enforce runtime policy.

## Deployment limits

Only requests routed through the dedicated client are controlled. Other HTTP libraries, sockets and processes are unaffected. An offline allow decision alone does not verify DNS, the connected peer or TLS.

The native sender uses direct HTTPS over HTTP/1.1 and requires a trusted recursive DNS resolver. It does not follow redirects or retry automatically. Environments that require a proxy are unsupported. Review the [threat model](THREAT_MODEL.md) and [connection requirements](docs/development/connection-guard.md) before deploying.

[CLI reference](docs/cli.md) · [Report a vulnerability privately](SECURITY.md) · [MIT license](LICENSE)

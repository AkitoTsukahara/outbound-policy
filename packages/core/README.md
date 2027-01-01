# @akito_tsukahara/outbound-policy

Evaluate HTTP destinations locally from Node.js 22+ using the Rust policy core compiled to WebAssembly. Use ESM, CommonJS (`const { Policy } = require('@akito_tsukahara/outbound-policy')`) or TypeScript with NodeNext resolution. The package reads its bundled Wasm file on import. It has no installation scripts or runtime npm dependencies.

```js
import { Policy } from '@akito_tsukahara/outbound-policy';

const policy = new Policy(JSON.stringify({
  schema_version: 1, policy_version: 'billing-01', mode: 'enforce',
  rules: [{ id: 'notify', effect: 'allow', client: 'billing',
    origin: 'https://notify.example', methods: ['POST'], path: '/v1/invoices' }]
}));
try {
  const decision = policy.evaluate({
    client: 'billing', method: 'POST', raw_url: 'https://notify.example/v1/invoices'
  });
  console.log(decision.verdict, decision.reason, decision.rule_ids);
} finally {
  policy.close();
}
```

Pass the original JSON text to preserve duplicate-field validation. Invalid configurations throw `config_invalid`. Pass the original absolute URL as a string. For IP rules, omit `resolution` for an unresolved request, use `'incomplete'` after a failed lookup, or provide `{complete: ['192.0.2.1']}` with all terminal addresses. Never treat `pending` or `invalid` as permission.

This is an offline policy decision. The evaluator performs no DNS lookup, intercepts no requests, and cannot guarantee the actual peer or redirect target of a subsequent fetch. See the [project](https://github.com/AkitoTsukahara/outbound-policy) for guarded HTTPS and installation from source.

## Optional fixed-destination webhook

The optional `@akito_tsukahara/outbound-policy/webhook` entry point exports `postJson({binary, profile, policy}, value)`. Calling it explicitly runs a separately installed Rust executable to send JSON to a fixed HTTPS destination. Use only administrator-controlled absolute paths. See the [adapter guide](https://github.com/AkitoTsukahara/outbound-policy/blob/main/docs/integrations.md) for limits and delivery semantics.

Build `outbound-policy-webhook` from the same [repository revision](https://github.com/AkitoTsukahara/outbound-policy/blob/main/docs/integrations.md) as the package with `cargo build --locked --release -p outbound-policy-webhook`. Before sending, run `target/release/outbound-policy-webhook --version` and verify both `version` and `core` match the installed npm version, with `protocol_version` equal to 1. Only enforced policies are supported by this adapter. An HTTP response can indicate failure, so check both `error` and `status`. Never automatically retry an unknown delivery.

## License

MIT. See [dist/LICENSE](./dist/LICENSE), NOTICES.txt and the bundled third-party notices in dist/.

# Outbound Policy for IntelliJ IDEA

[日本語](intellij.md)

Review HTTP destinations before changing an allowlist. The plugin evaluates local inputs and does not intercept or send requests. The initial preview targets IntelliJ IDEA 2026.3 on x86-64 macOS and Linux. Apple Silicon and Windows remain unverified.

## Connect the CLI

The plugin requires the separate Rust CLI. The npm library and the Rust core crate do not install it. Use a trusted checkout of the **same revision** as the plugin. For a source build, build both components from that checkout. You need stable Rust and a JDK 21 for the plugin build.

From the repository root, build and install the CLI into a user-controlled directory outside the project. Choose a fresh directory if you already have a working copy.

```sh
cargo build --release --locked -p outbound-policy-cli
bin="$HOME/.local/lib/outbound-policy/0.1.0"
mkdir -p "$bin"
install -m 755 target/release/outbound-policy "$bin/outbound-policy"
"$bin/outbound-policy" --json --version
printf '%s\n' "$bin/outbound-policy"
```

1. Check that both `version` and `core` are `0.1.0`. A version match alone does not authenticate the executable.
2. For a local preview, run `cd integrations/intellij && ./gradlew runIde` from the repository root. In the launched IDE, open **Settings → Tools → Outbound Policy**, select the printed absolute path and click **Check CLI**. Save the setting only if the result is **Matched CLI and core 0.1.0**. This path applies across projects.
3. Run **Tools → Outbound Policy: Check Local Evaluator**. The bundled example allows POST and denies GET. **UNKNOWN** means the check did not establish a result. Check the executable path, permissions and version. If the OS blocks the executable, stop and consult the administrator.

Keep the previous plugin and CLI together for rollback. Disable the plugin if you have no known working pair.

## Try it in a trusted sample project

- With JSON support enabled, copy [billing.json](../examples/billing.json) to `outbound-policy.json`. Try basic completion inside a quoted value or duplicate a rule ID to see a diagnostic.
- With Java support enabled, put the [Java example](intellij.md#java-の送信候補を調べる) beside that policy. The first-line `// outbound-policy-client: billing` opts the file in. A destination taken from a variable stays unknown.
- Open **Tools → Outbound Policy: Review Local Reports…** to compare saved inputs. Only complete, comparable, non-overlapping periods can distinguish new violations from continuing ones. Suggestions require human review. The plugin does not apply them.

## Privacy and support

In trusted projects the plugin sends policy text, URL literals (possibly including sensitive query parameters) and selected report inputs to the configured local CLI over standard input. It does not independently store these inputs or results or forward them to an external service. Review your IDE's history, save and sync settings separately.

Untrusted projects have no policy or Java inspections or report review. Fixed completion suggestions and the bundled self-check do not send project data to the CLI.

[MIT license](../LICENSE) · [Support](https://github.com/AkitoTsukahara/outbound-policy/issues) · [Security reporting](../SECURITY.md). Keep real URLs, policies and reports out of issue submissions.

[Privacy and data handling](../PRIVACY.md) · [Support policy](../SUPPORT.md)

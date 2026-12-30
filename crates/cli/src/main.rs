//! Offline only. Never echo source lines, command arguments, or OS error messages.
#![forbid(unsafe_code)]
mod ide;
use outbound_policy_core::{
    CompiledPolicy, Decision, Mode, Policy, ReasonCode, Verdict,
    offline::Observation,
    report::{Action, Outcome, Report},
};
use outbound_policy_inventory::{Collector, Inventory, Window};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    process::ExitCode,
};

const HELP: &str = "outbound-policy [--json] COMMAND
  --version
  validate POLICY
  evaluate POLICY OBSERVATIONS.jsonl
  audit POLICY SCOPE EVENTS.jsonl
  inventory POLICY SCOPE EVENTS.jsonl
  draft POLICY SCOPE EVENTS.jsonl
  diff OLD_POLICY OLD_SCOPE OLD_EVENTS NEW_POLICY NEW_SCOPE NEW_EVENTS
Use - once to read from stdin. No network requests.
Exit codes: 0 success, 1 violation, 2 invalid input, 3 I/O failure, 4 indeterminate.";

#[derive(Debug)]
enum Error {
    Input(&'static str),
    Io,
}
impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Io
    }
}
fn source(name: &str) -> Result<Box<dyn BufRead>, Error> {
    if name == "-" {
        Ok(Box::new(io::stdin().lock()))
    } else {
        Ok(Box::new(BufReader::new(File::open(name)?)))
    }
}
fn policy(path: &str) -> Result<CompiledPolicy, Error> {
    let mut text = String::new();
    source(path)?.read_to_string(&mut text)?;
    Policy::parse_schema(&text)
        .and_then(Policy::compile)
        .map_err(|_| Error::Input("config_invalid"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    window: Window,
    approved_origins: BTreeSet<String>,
}

fn load(config: &str, scope: &str, events: &str) -> Result<(Inventory, Audit), Error> {
    let input: Scope =
        serde_json::from_reader(source(scope)?).map_err(|_| Error::Input("scope_invalid"))?;
    let p = policy(config)?;
    let mut collector = Collector::new(&p, input.window, input.approved_origins)
        .map_err(|_| Error::Input("scope_invalid"))?;
    let mut audit = Audit::default();
    for line in source(events)?.lines() {
        let line = line?;
        let event: Report<'_, Decision> =
            serde_json::from_str(&line).map_err(|_| Error::Input("event_invalid"))?;
        collector
            .record(&event)
            .map_err(|_| Error::Input("event_invalid_or_mismatched"))?;
        audit.record(&event);
    }
    if audit.recorded == 0 {
        return Err(Error::Input("events_empty"));
    }
    let inventory = collector.finish();
    audit.incomplete = inventory.incomplete();
    Ok((inventory, audit))
}

fn render(
    out: &mut impl Write,
    value: &impl Serialize,
    text: impl FnOnce() -> String,
    json: bool,
) -> Result<(), Error> {
    if json {
        serde_json::to_writer(&mut *out, value).map_err(|_| Error::Io)?;
        writeln!(out)?;
    } else {
        writeln!(out, "{}", text().trim_end())?;
    }
    Ok(())
}

fn run(args: &[&str], json: bool, out: &mut impl Write) -> Result<u8, Error> {
    if args.iter().filter(|a| **a == "-").count() > 1 {
        return Err(Error::Input("multiple_stdin"));
    }
    match args {
        ["--version"] => {
            let version = env!("CARGO_PKG_VERSION");
            let core = outbound_policy_core::VERSION;
            render(
                out,
                &json!({"version":version, "core":core}),
                || format!("outbound-policy {version} (core {core})"),
                json,
            )?;
            Ok(0)
        }
        ["ide"] if json => ide::respond(out),
        ["--help"] | ["-h"] => {
            writeln!(out, "{HELP}")?;
            Ok(0)
        }
        ["validate", config] => {
            let p = policy(config)?;
            render(
                out,
                &json!({"valid":true,"policy_version":p.policy().version()}),
                || format!("valid {}", p.policy().version()),
                json,
            )?;
            Ok(0)
        }
        ["evaluate", config, input] => {
            let p = policy(config)?;
            let mut results = vec![];
            let mut code = 0;
            for line in source(input)?.lines() {
                let observation: Observation = serde_json::from_str(&line?)
                    .map_err(|_| Error::Input("observation_invalid"))?;
                let d = observation.evaluate(&p);
                code = code.max(match d.verdict {
                    Verdict::Allow => 0,
                    Verdict::Deny => 1,
                    Verdict::Pending | Verdict::Invalid => 4,
                });
                results.push(d);
            }
            if results.is_empty() {
                return Err(Error::Input("observations_empty"));
            }
            render(
                out,
                &results,
                || {
                    results
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            format!("{} {:?} {:?} {:?}", i + 1, r.verdict, r.reason, r.rule_ids)
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                },
                json,
            )?;
            Ok(code)
        }
        ["audit" | "inventory" | "draft", config, scope, events] => {
            let (inventory, audit) = load(config, scope, events)?;
            let mut code = if audit.incomplete { 4 } else { 0 };
            match args[0] {
                "audit" => {
                    if audit.uncertain > 0 || audit.connection_failures > 0 {
                        code = 4;
                    }
                    if code == 0 && (audit.denied > 0 || audit.blocked > 0) {
                        code = 1;
                    }
                    render(
                        out,
                        &audit,
                        || {
                            format!(
                                "recorded={} denied={} blocked={} connection_failures={} uncertain={} incomplete={}",
                                audit.recorded,
                                audit.denied,
                                audit.blocked,
                                audit.connection_failures,
                                audit.uncertain,
                                audit.incomplete
                            )
                        },
                        json,
                    )?;
                }
                "draft" => {
                    if inventory.mode() != Mode::Discovery {
                        return Err(Error::Input("discovery_required"));
                    }
                    let drafts = inventory.drafts();
                    render(
                        out,
                        &json!({"drafts":drafts,"incomplete":audit.incomplete,"policy_version":inventory.policy_version()}),
                        || {
                            let mut text = format!("Review only / incomplete={}", audit.incomplete);
                            for draft in drafts {
                                text.push_str(&format!(
                                    "\n未承認・パス要確認 {} {} {:?} 関連ルール={:?}",
                                    draft.client,
                                    draft.origin,
                                    draft.methods,
                                    draft.related_rule_ids
                                ));
                            }
                            text
                        },
                        json,
                    )?;
                }
                _ => render(out, &inventory, || inventory.to_string(), json)?,
            }
            Ok(code)
        }
        ["diff", a, b, c, d, e, f] => {
            let (old, old_audit) = load(a, b, c)?;
            let (new, new_audit) = load(d, e, f)?;
            let comparison = old.compare(&new);
            render(out, &comparison, || comparison.to_string(), json)?;
            Ok(
                if comparison.difference.is_none() || old_audit.incomplete || new_audit.incomplete {
                    4
                } else {
                    0
                },
            )
        }
        _ => Err(Error::Input("usage_error")),
    }
}

#[derive(Default, Serialize)]
struct Audit {
    recorded: u64,
    denied: u64,
    blocked: u64,
    connection_failures: u64,
    uncertain: u64,
    incomplete: bool,
}
impl Audit {
    fn record(&mut self, event: &Report<'_, Decision>) {
        self.recorded += 1;
        self.denied += u64::from(event.policy_decision.verdict == Verdict::Deny);
        if event.outcome == Outcome::Failed(ReasonCode::ConnectionFailed) {
            self.connection_failures += 1;
        } else {
            self.blocked += u64::from(event.action == Action::Block);
        }
        self.uncertain += u64::from(
            matches!(
                event.policy_decision.verdict,
                Verdict::Invalid | Verdict::Pending
            ) || matches!(event.outcome, Outcome::DeliveryUnknown),
        );
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<_> = args
        .iter()
        .filter(|a| *a != "--json")
        .map(|s| s.to_str().unwrap_or(""))
        .collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    match run(&args, json, &mut out).and_then(|code| {
        out.flush()?;
        Ok(code)
    }) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            let (code, reason) = match err {
                Error::Io => (3, "io_failed"),
                Error::Input(s) => (2, s),
            };
            if json {
                eprintln!("{}", json!({"error":reason}));
            } else {
                eprintln!("{reason} (outbound-policy --help)");
            }
            ExitCode::from(code)
        }
    }
}

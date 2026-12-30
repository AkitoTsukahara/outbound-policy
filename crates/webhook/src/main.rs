//! Explicit one-shot JSON POST to an administrator-defined destination only.
#![forbid(unsafe_code)]
use outbound_policy_core::{
    Mode, Policy,
    ReasonCode::{self, *},
};
use outbound_policy_guard::{
    Organization, Route,
    diagnostics::{Diagnostics, Labels},
};
use outbound_policy_https::{Client, Config, HeaderValue, Method, Request};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

const PROTOCOL_VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    client: String,
    url: String,
    direct: bool,
    resolver: SocketAddr,
    environment: String,
    protected_hosts: Vec<String>,
    protected: Vec<ipnet::IpNet>,
    internal: Vec<ipnet::IpNet>,
    alias_key_file: Option<PathBuf>,
}

async fn send() -> Result<Value, ReasonCode> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [command, profile, config] = args.as_slice() else {
        return Err(InvalidRequest);
    };
    if command != "post-json" {
        return Err(InvalidRequest);
    }
    let profile: Profile =
        serde_json::from_slice(&std::fs::read(profile).map_err(|_| ConfigInvalid)?)
            .map_err(|_| ConfigInvalid)?;
    let config = std::fs::read_to_string(config).map_err(|_| ConfigInvalid)?;
    let policy = Policy::parse_schema(&config)
        .and_then(Policy::compile)
        .map_err(|_| ConfigInvalid)?;
    if !profile.direct || policy.policy().mode() != Mode::Enforce {
        return Err(ConfigInvalid);
    }
    let org = Organization {
        environment: profile.environment,
        internal: profile.internal,
        protected: profile.protected,
        protected_hosts: profile.protected_hosts,
        exceptions: vec![],
    };
    let client = Client::new(
        &profile.client,
        policy,
        org,
        Config {
            route: Route::DedicatedDirectHttps,
            resolver: profile.resolver,
            timeout: Duration::from_secs(10),
            additional_roots_der: vec![],
        },
    )?;
    let labels = Labels {
        clients: [profile.client].into(),
        ..Labels::default()
    };
    let diagnostics = match profile.alias_key_file {
        Some(path) => {
            if !path.is_absolute() || !path.is_file() {
                return Err(ConfigInvalid);
            }
            let mut file = std::fs::File::open(path).map_err(|_| ConfigInvalid)?;
            let mut key = [0; 32];
            file.read_exact(&mut key).map_err(|_| ConfigInvalid)?;
            if file.read(&mut [0]).map_err(|_| ConfigInvalid)? != 0 {
                return Err(ConfigInvalid);
            }
            Diagnostics::with_alias_key(labels, key)?
        }
        None => Diagnostics::new(labels)?,
    };
    let mut body = Vec::new();
    const LIMIT: u64 = 1024 * 1024;
    io::stdin()
        .take(LIMIT + 1)
        .read_to_end(&mut body)
        .map_err(|_| InvalidRequest)?;
    if body.len() as u64 > LIMIT || serde_json::from_slice::<Value>(&body).is_err() {
        return Err(InvalidRequest);
    }
    let mut req = Request::new(Method::Post, &profile.url);
    req.content_type = Some(HeaderValue::from_static("application/json"));
    req.body = body.into();
    let scope = diagnostics.alias_scope().map(str::to_owned);
    let mut event = Value::Null;
    let execution = client
        .send(req, &diagnostics, |report| {
            // A process-local sequence number cannot identify a one-shot sender.
            if scope.is_none() {
                let mut masked = report.clone();
                masked.destination = outbound_policy_core::report::Destination::Unknown;
                event = serde_json::to_value(masked)?;
            } else {
                event = serde_json::to_value(report)?;
            }
            Ok::<_, serde_json::Error>(())
        })
        .await;
    // No redirect target, response payload, request data, or lower-level errors.
    Ok(
        json!({"status":execution.result.as_ref().ok().map(|r|r.status.as_u16()),
        "error":execution.result.err(),"audit_error":execution.audit.err(),"alias_scope":scope,"event":event}),
    )
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if std::env::args_os().skip(1).eq(["--version"]) {
        let info = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "core": outbound_policy_core::VERSION,
            "protocol_version": PROTOCOL_VERSION,
        });
        return if serde_json::to_writer(io::stdout().lock(), &info).is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(3)
        };
    }
    let mut reply = send()
        .await
        .unwrap_or_else(|reason| json!({"status":null,"error":reason}));
    reply["protocol_version"] = json!(PROTOCOL_VERSION);
    if serde_json::to_writer(io::stdout().lock(), &reply).is_err() {
        return ExitCode::from(3);
    }
    if reply["error"].is_null() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

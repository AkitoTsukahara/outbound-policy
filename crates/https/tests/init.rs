use outbound_policy_core::{
    Policy,
    ReasonCode::{self, *},
};
use outbound_policy_guard::{Organization, Route};
use outbound_policy_https::{Client, Config};
use std::{process::Command, time::Duration};

fn init(config: Config) -> Result<Client, ReasonCode> {
    let policy = Policy::parse_schema(include_str!("../../../examples/billing.json"))
        .unwrap()
        .compile()
        .unwrap();
    let org = Organization {
        environment: "test".into(),
        internal: vec![],
        protected: vec![],
        protected_hosts: vec![],
        exceptions: vec![],
    };
    Client::new("billing", policy, org, config)
}

fn direct() -> Config {
    Config {
        route: Route::DedicatedDirectHttps,
        resolver: "127.0.0.1:53".parse().unwrap(),
        timeout: Duration::from_secs(1),
        additional_roots_der: vec![],
    }
}

#[test]
fn initialization_fails_closed() {
    // Use child processes to avoid changing proxy settings for concurrent tests.
    match std::env::var("OUTBOUND_INIT_CASE").as_deref() {
        Ok("proxy") => assert_eq!(init(direct()).err(), Some(TransportUnsupported)),
        Ok("direct") => {
            assert!(init(direct()).is_ok());
            assert_eq!(
                init(Config {
                    route: Route::Unsupported,
                    ..direct()
                })
                .err(),
                Some(TransportUnsupported)
            );
            assert_eq!(
                init(Config {
                    additional_roots_der: vec![vec![0]],
                    ..direct()
                })
                .err(),
                Some(ConfigInvalid)
            );
            assert_eq!(
                init(Config {
                    resolver: "0.0.0.0:0".parse().unwrap(),
                    ..direct()
                })
                .err(),
                Some(ConfigInvalid)
            );
        }
        _ => {
            for var in ["", "HTTPS_PROXY", "http_proxy", "All_Proxy"] {
                let mut child = Command::new(std::env::current_exe().unwrap());
                child.arg("--exact").arg("initialization_fails_closed");
                for (name, _) in std::env::vars_os() {
                    if name.to_string_lossy().to_lowercase().ends_with("_proxy") {
                        child.env_remove(name);
                    }
                }
                if var.is_empty() {
                    child.env("OUTBOUND_INIT_CASE", "direct");
                } else {
                    child
                        .env("OUTBOUND_INIT_CASE", "proxy")
                        .env(var, "http://proxy.example");
                }
                assert!(child.status().unwrap().success());
            }
        }
    }
}

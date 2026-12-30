use outbound_policy_core::{CompiledPolicy, Policy};
use outbound_policy_guard::*;

pub fn policy(mode: &str, origin: &str) -> CompiledPolicy {
    Policy::parse_schema(&format!(r#"{{
        "schema_version":1,"policy_version":"test","mode":"{mode}",
        "rules":[{{"id":"one","client":"app","effect":"allow","origin":"{origin}","methods":["GET"]}}]
    }}"#)).unwrap().compile().unwrap()
}

pub fn org(origin: &str) -> Organization {
    Organization {
        environment: "test".into(),
        protected_hosts: vec!["blocked.example".into()],
        protected: vec!["10.1.1.1/32".parse().unwrap()],
        internal: vec![],
        exceptions: vec![Exception {
            id: "service".into(),
            environment: "test".into(),
            client: "app".into(),
            origin: origin.into(),
            networks: vec!["10.1.1.0/24".parse().unwrap(), "fd01::/64".parse().unwrap()],
            owner: "owner".into(),
            approver: "admin".into(),
            purpose: "fixture".into(),
            expires_unix: 10,
        }],
    }
}

pub fn answers(ips: &[&str]) -> Answer {
    let mut a = vec![];
    let mut aaaa = vec![];
    for ip in ips {
        match ip.parse().unwrap() {
            std::net::IpAddr::V4(v) => a.push(v),
            std::net::IpAddr::V6(v) => aaaa.push(v),
        }
    }
    Answer::Complete { a, aaaa }
}

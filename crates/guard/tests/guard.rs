mod common;
use common::*;
use outbound_policy_core::ReasonCode::{self, *};
use outbound_policy_guard::*;

const ORIGIN: &str = "https://api.example";
const DIRECT: Route = Route::DedicatedDirectHttps;
const MODES: [&str; 3] = ["discovery", "report_only", "enforce"];

fn plan<'a>(g: &'a Guard, ips: &[&str], time: Option<u64>) -> Result<Plan<'a>, ReasonCode> {
    g.plan(
        "app",
        "GET",
        ORIGIN,
        ORIGIN,
        |name| {
            assert_eq!(name, "api.example.");
            answers(ips)
        },
        || time,
    )
}

#[test]
fn g01_g02_g03_check_both_families_before_connect() {
    for mode in MODES {
        let g = Guard::new(policy(mode, ORIGIN), org(ORIGIN), DIRECT).unwrap();
        for ips in [&["8.0.0.1"][..], &["2400::1"], &["8.0.0.1", "2400::1"]] {
            let p = plan(&g, ips, None).unwrap();
            assert_eq!(p.peer().ip().to_string(), ips[0]);
            assert_eq!(p.peer().port(), 443);
        }
        for ips in [
            ["8.0.0.1", "10.1.1.2"],
            ["10.1.1.2", "8.0.0.1"],
            ["8.0.0.1", "::ffff:127.0.0.1"],
            ["10.1.1.2", "10.1.1.1"],
            ["10.1.1.2", "10.1.2.1"],
        ] {
            assert_eq!(plan(&g, &ips, Some(1)).err(), Some(AddressForbidden));
        }
        assert_eq!(plan(&g, &[], None).err(), Some(DnsIncomplete));
        assert_eq!(
            g.plan(
                "app",
                "GET",
                ORIGIN,
                ORIGIN,
                |_| Answer::Incomplete,
                || None
            )
            .err(),
            Some(DnsIncomplete)
        );
    }
}

#[test]
fn g05_literals_and_early_denials_never_resolve() {
    for (origin, expected) in [
        ("https://[::1]", Some(AddressForbidden)),
        ("https://[::ffff:169.254.169.254]", Some(AddressForbidden)),
        ("https://8.0.0.1:8443", None),
        ("https://blocked.example", Some(AddressForbidden)),
        ("https://metadata.google.internal", Some(AddressForbidden)),
    ] {
        let g = Guard::new(policy("enforce", origin), org(ORIGIN), DIRECT).unwrap();
        let p = g.plan("app", "GET", origin, origin, |_| panic!(), || None);
        if let Ok(plan) = &p {
            assert_eq!(plan.peer().port(), 8443);
        }
        assert_eq!(p.err(), expected);
        assert_eq!(
            g.plan("other", "GET", origin, origin, |_| panic!(), || None)
                .err(),
            Some(NoMatch)
        );
    }
}

#[test]
fn g06_g07_two_independent_authorizations_in_every_mode() {
    for mode in MODES {
        let make = |o| Guard::new(policy(mode, ORIGIN), o, DIRECT).unwrap();
        let g = make(org(ORIGIN));
        let ips = ["10.1.1.2", "fd01::1"];
        assert_eq!(
            plan(&g, &ips, Some(9)).unwrap().exception_id(),
            Some("service")
        );
        for t in [Some(10), Some(11), None] {
            assert_eq!(plan(&g, &ips, t).err(), Some(ExceptionExpired));
        }
        for change in 0..5 {
            let mut o = org(ORIGIN);
            match change {
                0 => o.exceptions.clear(),
                1 => o.environment = "prod".into(),
                2 => o.exceptions[0].origin = "https://api.example:8443".into(),
                3 => o.exceptions[0].client = "other".into(),
                _ => o.exceptions[0].networks.pop().map(|_| ()).unwrap(),
            }
            assert_eq!(plan(&make(o), &ips, Some(9)).err(), Some(AddressForbidden));
        }
        let missing =
            Guard::new(policy(mode, "https://other.example"), org(ORIGIN), DIRECT).unwrap();
        assert!(plan(&missing, &ips, Some(9)).is_err());
    }
}

#[test]
fn g08_g10_g11_check_route_peer_live_configuration_and_expiry() {
    let make = || Guard::new(policy("enforce", ORIGIN), org(ORIGIN), DIRECT).unwrap();
    assert_eq!(
        Guard::new(policy("enforce", ORIGIN), org(ORIGIN), Route::Unsupported).err(),
        Some(TransportUnsupported)
    );
    let g = make();
    let start = || plan(&g, &["10.1.1.2"], Some(9)).unwrap();
    let peer = start().peer();
    assert_eq!(
        start().connected("10.1.1.2:80".parse().unwrap()).err(),
        Some(PeerMismatch)
    );
    let connected = || start().connected(peer).unwrap();
    assert_eq!(
        connected().before_send(&make(), Some(9)),
        Err(PolicyChanged)
    );
    assert_eq!(connected().before_send(&g, Some(10)), Err(ExceptionExpired));
    assert_eq!(connected().before_send(&g, None), Err(ExceptionExpired));
    assert_eq!(connected().before_send(&g, Some(9)), Ok(()));
}

#[test]
fn invalid_or_overbroad_admin_settings_fail_closed() {
    for change in 0..4 {
        let mut o = org(ORIGIN);
        let e = &mut o.exceptions[0];
        match change {
            0 => e.approver = e.owner.clone(),
            1 => e.networks = vec!["0.0.0.0/0".parse().unwrap()],
            2 => e.purpose.clear(),
            _ => e.origin = "http://api.example".into(),
        }
        assert_eq!(
            Guard::new(policy("enforce", ORIGIN), o, DIRECT).err(),
            Some(ConfigInvalid)
        );
    }
}

#[test]
fn organization_ranges_require_an_explicit_internal_boundary() {
    let mut o = org(ORIGIN);
    let net = "8.0.0.0/24".parse().unwrap();
    o.exceptions[0].networks = vec![net];
    assert_eq!(
        Guard::new(policy("enforce", ORIGIN), o, DIRECT).err(),
        Some(ConfigInvalid)
    );
    let mut o = org(ORIGIN);
    o.internal.push(net);
    o.exceptions[0].networks = vec![net];
    let g = Guard::new(policy("enforce", ORIGIN), o, DIRECT).unwrap();
    assert_eq!(
        plan(&g, &["8.0.0.1"], Some(9)).unwrap().exception_id(),
        Some("service")
    );
    assert_eq!(
        plan(&g, &["8.0.0.1", "8.1.0.1"], Some(9)).err(),
        Some(AddressForbidden)
    );
}

#[test]
fn enforce_only_resolves_when_allow_is_possible() {
    use serde_json::json;
    let deny = json!({"client":"app","methods":["GET"],"origin":ORIGIN,"id":"deny","effect":"deny","ips":["8.0.0.1/32"]});
    let allow =
        json!({"client":"app","methods":["GET"],"origin":ORIGIN,"id":"allow","effect":"allow"});
    let mut ip_allow = allow.clone();
    ip_allow["ips"] = json!(["8.0.0.1/32"]);
    for (rules, calls, error) in [
        (json!([deny]), 0, Some(NoMatch)),
        (json!([ip_allow]), 1, None),
        (json!([allow, deny]), 1, Some(ExplicitDeny)),
    ] {
        let config =
            json!({"schema_version":1,"policy_version":"p","mode":"enforce","rules":rules});
        let policy = outbound_policy_core::Policy::parse_schema(&config.to_string())
            .unwrap()
            .compile()
            .unwrap();
        let g = Guard::new(policy, org(ORIGIN), DIRECT).unwrap();
        let mut count = 0;
        let result = g.plan(
            "app",
            "GET",
            ORIGIN,
            ORIGIN,
            |_| {
                count += 1;
                answers(&["8.0.0.1"])
            },
            || Some(9),
        );
        assert_eq!((count, result.err()), (calls, error));
    }
}

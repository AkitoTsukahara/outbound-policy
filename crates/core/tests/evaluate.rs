use outbound_policy_core::{ReasonCode::*, *};
use serde_json::{Value, json};

fn rule(id: &str) -> Value {
    json!({"id":id,"client":"test","effect":"allow","origin":"https://api.example.com","methods":["GET"]})
}

fn compile(rules: Value) -> Result<CompiledPolicy, ConfigError> {
    Policy::parse_schema(
        &json!({"schema_version":1,"policy_version":"test","mode":"enforce","rules":rules})
            .to_string(),
    )?
    .compile()
}

fn request(raw_url: &str) -> RequestObservation<'_> {
    RequestObservation {
        raw_url,
        method: "GET",
        client: "test",
        resolution: Resolution::NotRun,
    }
}

const URL: &str = "https://api.example.com/v1";

#[test]
fn u01_to_u05_url_cases() {
    let mut rules = vec![rule("api")];
    for (id, origin) in [
        ("idn", "https://xn--bcher-kva.example"),
        ("v6", "https://[2001:db8::1]"),
        ("plain", "http://plain.example"),
    ] {
        let mut r = rule(id);
        r["origin"] = json!(origin);
        rules.push(r);
    }
    let policy = compile(json!(rules)).unwrap();
    let cases: Vec<(String, String)> =
        serde_json::from_str(include_str!("../../../fixtures/urls.json")).unwrap();
    for (index, (url, reason)) in cases.iter().enumerate() {
        let result = policy.evaluate(&request(url));
        assert_eq!(json!(result.reason), json!(reason), "URL case {index}");
    }
}

#[test]
fn p01_exact_constraints_and_parser_agreement() {
    let mut r = rule("api");
    r["path"] = json!("/v1");
    let p = compile(json!([r])).unwrap();
    let mut req = request(URL);
    assert_eq!(
        p.evaluate_with_url(&req, "HTTPS://API.EXAMPLE.COM:443/v1")
            .reason,
        ExplicitAllow
    );
    assert_eq!(
        p.evaluate_with_url(&req, "https://other.example/v1").reason,
        ParserMismatch
    );
    assert_eq!(
        p.evaluate(&request(&format!("{URL}?key=value"))).verdict,
        Verdict::Allow
    );
    assert_eq!(p.evaluate(&request(&format!("{URL}/"))).reason, NoMatch);
    req.client = "other";
    assert_eq!(p.evaluate(&req).reason, NoMatch);
    req.client = "test";
    for method in ["HEAD", "get", "POST"] {
        req.method = method;
        assert_eq!(p.evaluate(&req).reason, NoMatch);
    }
    req.method = "BAD METHOD";
    assert_eq!(p.evaluate(&req).reason, InvalidRequest);
}

#[test]
fn p02_explicit_denies_are_sorted_independently_of_rule_order() {
    let mut rules = vec![rule("z"), rule("a"), rule("allow")];
    for r in &mut rules[..2] {
        r["effect"] = json!("deny");
    }
    let result = compile(json!(rules)).unwrap().evaluate(&request(URL));
    assert_eq!(result.reason, ExplicitDeny);
    assert_eq!(json!(result.rule_ids), json!(["a", "z"]));
    rules.reverse();
    assert_eq!(
        compile(json!(rules)).unwrap().evaluate(&request(URL)),
        result
    );
}

#[test]
fn p03_default_deny_and_invalid_constraints() {
    assert_eq!(
        compile(json!([])).unwrap().evaluate(&request(URL)).reason,
        NoMatch
    );
    for (key, value) in [
        ("origin", json!("https://api.example.com/path")),
        ("origin", json!("https://host?query")),
        ("origin", json!("https://127.1")),
        ("methods", json!(["G ET"])),
        ("path", json!("/%2e/")),
        ("ips", json!(["192.0.2.1/24"])),
        ("ips", json!(["192.0.2.0/33"])),
        ("ips", json!(["invalid"])),
    ] {
        let mut r = rule("bad");
        r[key] = value;
        assert_eq!(
            compile(json!([rule("ok"), r])).err(),
            Some(ConfigError::InvalidRule { index: 1 })
        );
    }
}

#[test]
fn p04_one_allow_must_cover_all_candidates_and_one_deny_is_enough() {
    let mut a = rule("v4");
    a["ips"] = json!(["192.0.2.0/24"]);
    let mut b = rule("v6");
    b["ips"] = json!(["2001:db8::/32"]);
    let p = compile(json!([a, b])).unwrap();
    let mut req = request(URL);
    assert_eq!(p.evaluate(&req).reason, NeedsResolution);
    for resolution in [Resolution::Incomplete, Resolution::Complete(&[])] {
        req.resolution = resolution;
        assert_eq!(p.evaluate(&req).reason, DnsIncomplete);
    }
    let ips = ["192.0.2.2".parse().unwrap(), "2001:db8::1".parse().unwrap()];
    req.resolution = Resolution::Complete(&ips[..1]);
    assert_eq!(p.evaluate(&req).reason, ExplicitAllow);
    req.resolution = Resolution::Complete(&ips);
    assert_eq!(p.evaluate(&req).reason, NoMatch);
    a["ips"] = json!(["192.0.2.2", "2001:db8::/32"]);
    assert_eq!(
        compile(json!([a])).unwrap().evaluate(&req).reason,
        ExplicitAllow
    );
    b["effect"] = json!("deny");
    let p = compile(json!([rule("any"), b])).unwrap();
    assert_eq!(p.evaluate(&request(URL)).verdict, Verdict::Pending);
    assert_eq!(p.evaluate(&req).reason, ExplicitDeny);
}

#[test]
fn literal_does_not_require_dns_or_accept_replacement() {
    for origin in ["https://192.0.2.1", "https://[::ffff:192.0.2.1]"] {
        let mut r = rule("literal");
        r["origin"] = json!(origin);
        r["ips"] = json!(["192.0.2.1"]);
        let p = compile(json!([r])).unwrap();
        let mut req = request(origin);
        assert_eq!(p.evaluate(&req).reason, ExplicitAllow);
        let other = ["192.0.2.2".parse().unwrap()];
        req.resolution = Resolution::Complete(&other);
        assert_eq!(p.evaluate(&req).reason, ParserMismatch);
    }
}

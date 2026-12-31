//! Reproducible, bounded mutation fuzzing of local JSON and URL inputs.
use outbound_policy_core::{Policy, RequestObservation, Resolution, Verdict};
use std::collections::BTreeSet;

struct Stream(u64);
impl Stream {
    fn pick(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 as usize) % limit
    }

    fn mutate(&mut self, value: &str) -> String {
        let mut bytes = value.as_bytes().to_vec();
        for _ in 0..=self.pick(7) {
            let index = self.pick(bytes.len() + 1);
            let byte = self.pick(256) as u8;
            match self.pick(4) {
                0 if index < bytes.len() => {
                    bytes.remove(index);
                }
                1 if index < bytes.len() => bytes[index] ^= byte,
                2 => bytes.truncate(index),
                _ => bytes.insert(index, byte),
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[test]
fn seeded_policy_and_target_mutations() {
    const CONFIG: &str = include_str!("../../../fixtures/url-policy.json");
    let seeds: Vec<(String, String)> =
        serde_json::from_str(include_str!("../../../fixtures/urls.json")).unwrap();
    let base = Policy::parse_schema(CONFIG).unwrap().compile().unwrap();
    let mut rng = Stream(0x51ab_7239_a02c_1d85);
    let rounds = std::env::var("MUTATION_ROUNDS").map_or(4096, |s| s.parse::<usize>().unwrap());
    let mut accepted = 0;
    for i in 0..rounds {
        let raw = rng.mutate(&seeds[i % seeds.len()].0);
        let request = RequestObservation {
            client: "test",
            method: "GET",
            raw_url: &raw,
            resolution: Resolution::NotRun,
        };
        let source = rng.mutate(CONFIG);
        let compiled = Policy::parse_schema(&source).and_then(Policy::compile);
        accepted += usize::from(compiled.is_ok());
        let policy = compiled.as_ref().unwrap_or(&base);
        let d = policy.evaluate(&request);
        assert_eq!(d, policy.evaluate_with_url(&request, &raw), "case {i}");
        let known = policy
            .policy()
            .rules()
            .iter()
            .map(|r| r.id.as_str())
            .collect::<BTreeSet<_>>();
        assert!(d.rule_ids.iter().all(|id| known.contains(id.as_str())));
        if d.verdict == Verdict::Allow {
            assert!(!d.rule_ids.is_empty());
            assert_eq!(
                policy.evaluate_with_url(&request, "").verdict,
                Verdict::Invalid
            );
        }
    }
    assert!(accepted > 0 && accepted < rounds);
    println!("cases={rounds} compiled_mutations={accepted}");
}

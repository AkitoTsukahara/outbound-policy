//! Wall-clock samples for one small, fixed offline workload. No network.
use outbound_policy_core::{Policy, offline::Observation};
use std::{hint::black_box, time::Instant};

fn measure<T>(label: &str, n: u32, mut run: impl FnMut() -> T) {
    for _ in 0..100 {
        black_box(run());
    }
    let mut samples = [0u128; 21];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..n {
            black_box(run());
        }
        *sample = start.elapsed().as_nanos() / u128::from(n);
    }
    samples.sort();
    println!(
        "{label}: median={} p95={} ns/op (21 x {n})",
        samples[10], samples[19]
    );
}

fn main() {
    let source = include_str!("../../../examples/billing.json");
    let compile = || {
        Policy::parse_schema(black_box(source))
            .unwrap()
            .compile()
            .unwrap()
    };
    let policy = compile();
    let input: Observation = serde_json::from_str(
        include_str!("../../../fixtures/observations.jsonl")
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    measure("parse+compile", 1000, compile);
    measure("evaluate", 10000, || {
        black_box(&input).evaluate(black_box(&policy))
    });
}

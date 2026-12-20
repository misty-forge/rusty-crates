//! Compares matcher construction and matching on shared wildcard syntax.

use std::{hint::black_box, time::Instant};

use globset::Glob;
use wildmatch::WildMatch;
use wildtext::Pattern;

type Inputs = [(&'static str, bool); 4];

const SCENARIOS: [(&str, &str, Inputs); 3] = [
    (
        "Short ASCII",
        "log-?.txt",
        [
            ("log-a.txt", true),
            ("log-ab.txt", false),
            ("log-7.txt", true),
            ("log-c.csv", false),
        ],
    ),
    (
        "Multiple stars",
        "*prod*worker*error*",
        [
            ("cluster-prod-02 service=worker level=error retry=3", true),
            ("cluster-prod-02 service=worker level=info retry=3", false),
            ("cluster-dev-01 service=worker level=error retry=3", false),
            (
                "cluster-prod-11 service=worker-pool level=error code=42",
                true,
            ),
        ],
    ),
    (
        "UTF-8 literals",
        "*東京*警告*",
        [
            ("地域=東京 状態=警告 継続中", true),
            ("地域=東京 状態=正常 継続中", false),
            ("地域=大阪 状態=警告 継続中", false),
            ("地域=東京 状態=重大警告", true),
        ],
    ),
];

fn median_ns(mut batch: impl FnMut(), operations_per_batch: u32) -> f64 {
    batch();
    let mut samples = [0.0; 9];
    for sample in &mut samples {
        let start = Instant::now();
        batch();
        *sample = start.elapsed().as_secs_f64() * 1e9 / f64::from(operations_per_batch);
    }
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn measure<T>(
    scenario: &str,
    library: &str,
    pattern: &str,
    inputs: &[(&str, bool)],
    compile: impl Fn(&str) -> T,
    matches: impl Fn(&T, &str) -> bool,
) {
    let matcher = compile(pattern);
    for &(input, expected) in inputs {
        assert_eq!(matches(&matcher, input), expected, "{library}: {input}");
    }

    let compile_ns = median_ns(
        || {
            for _ in 0..10_000 {
                black_box(compile(black_box(pattern)));
            }
        },
        10_000,
    );
    let match_ns = median_ns(
        || {
            for _ in 0..100_000 {
                for &(input, _) in inputs {
                    black_box(matches(black_box(&matcher), black_box(input)));
                }
            }
        },
        400_000,
    );
    println!("| {scenario} | {library} | {compile_ns:.1} | {match_ns:.1} |");
}

fn main() {
    println!("| Scenario | Crate | Build (ns) | Match (ns) |");
    println!("| --- | --- | ---: | ---: |");
    for (scenario, pattern, inputs) in SCENARIOS {
        measure(
            scenario,
            "wildtext",
            pattern,
            &inputs,
            |pattern| Pattern::new(pattern),
            Pattern::matches,
        );
        measure(
            scenario,
            "glob",
            pattern,
            &inputs,
            |pattern| glob::Pattern::new(pattern).expect("valid glob benchmark pattern"),
            glob::Pattern::matches,
        );
        measure(
            scenario,
            "globset",
            pattern,
            &inputs,
            |pattern| {
                Glob::new(pattern)
                    .expect("valid globset benchmark pattern")
                    .compile_matcher()
            },
            |matcher, input| matcher.is_match(input),
        );
        measure(
            scenario,
            "wildmatch",
            pattern,
            &inputs,
            WildMatch::new,
            WildMatch::matches,
        );
    }
}

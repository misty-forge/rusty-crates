//! Compares matcher construction and matching on shared wildcard syntax.

mod common;

use std::hint::black_box;

use common::median_call_ns;

use globset::Glob;
use wildmatch::WildMatch;
use wildtext::Pattern;

struct Scenario {
    name: &'static str,
    pattern: String,
    inputs: Vec<(String, bool)>,
}

impl Scenario {
    fn new(name: &'static str, pattern: impl Into<String>, inputs: [(String, bool); 4]) -> Self {
        Self {
            name,
            pattern: pattern.into(),
            inputs: inputs.into(),
        }
    }
}

fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new(
            "Short ASCII",
            "log-?.txt",
            [
                ("log-a.txt".into(), true),
                ("log-ab.txt".into(), false),
                ("log-7.txt".into(), true),
                ("log-c.csv".into(), false),
            ],
        ),
        Scenario::new(
            "Trailing star",
            "_*",
            [
                ("_pid".into(), true),
                ("logger".into(), false),
                ("_SYSTEMD_UNIT".into(), true),
                ("request-id".into(), false),
            ],
        ),
        Scenario::new(
            "Multiple stars",
            "*prod*worker*error*",
            [
                (
                    "cluster-prod-02 service=worker level=error retry=3".into(),
                    true,
                ),
                (
                    "cluster-prod-02 service=worker level=info retry=3".into(),
                    false,
                ),
                (
                    "cluster-dev-01 service=worker level=error retry=3".into(),
                    false,
                ),
                (
                    "cluster-prod-11 service=worker-pool level=error code=42".into(),
                    true,
                ),
            ],
        ),
        Scenario::new(
            "UTF-8 literals",
            "*東京*警告*",
            [
                ("地域=東京 状態=警告 継続中".into(), true),
                ("地域=東京 状態=正常 継続中".into(), false),
                ("地域=大阪 状態=警告 継続中".into(), false),
                ("地域=東京 状態=重大警告".into(), true),
            ],
        ),
        repeated_literal("Repeated ASCII literal", 'a', 1_000, 80_000),
        repeated_literal("Repeated UTF-8 literal", 'é', 100, 100_000),
    ]
}

/// A star, a literal repeating one character and `?b`, against long runs of that character.
fn repeated_literal(name: &'static str, ch: char, literal_len: usize, text_len: usize) -> Scenario {
    let run = |len: usize| ch.to_string().repeat(len);
    Scenario::new(
        name,
        format!("*{}?b", run(literal_len)),
        [
            (run(text_len), false),
            (format!("{}xb", run(text_len)), true),
            (format!("{}xc", run(text_len)), false),
            (format!("{}-b", run(text_len / 2)), true),
        ],
    )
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
        assert_eq!(
            matches(&matcher, input),
            expected,
            "{scenario}, {library}: {input:.40}"
        );
    }

    let compile_ns = median_call_ns(|| {
        black_box(compile(black_box(pattern)));
    });
    // Each call cycles through every input, so the time per match is a share of it.
    let calls_per_match = f64::from(u32::try_from(inputs.len()).expect("few inputs"));
    let match_ns = median_call_ns(|| {
        for &(input, _) in inputs {
            black_box(matches(black_box(&matcher), black_box(input)));
        }
    }) / calls_per_match;
    println!("| {scenario} | {library} | {compile_ns:.1} | {match_ns:.1} |");
}

fn main() {
    println!("| Scenario | Crate | Build (ns) | Match (ns) |");
    println!("| --- | --- | ---: | ---: |");
    for scenario in scenarios() {
        let inputs: Vec<(&str, bool)> = scenario
            .inputs
            .iter()
            .map(|(input, expected)| (input.as_str(), *expected))
            .collect();
        let (scenario, pattern) = (scenario.name, scenario.pattern.as_str());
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

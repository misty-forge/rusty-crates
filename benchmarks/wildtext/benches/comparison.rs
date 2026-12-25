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
    matching: [String; 2],
    other: [String; 2],
}

impl Scenario {
    fn new(
        name: &'static str,
        pattern: impl Into<String>,
        matching: [impl Into<String>; 2],
        other: [impl Into<String>; 2],
    ) -> Self {
        Self {
            name,
            pattern: pattern.into(),
            matching: matching.map(Into::into),
            other: other.map(Into::into),
        }
    }
}

/// The median times of one library in a scenario, in nanoseconds.
struct Timing {
    library: &'static str,
    build: f64,
    matching: f64,
    other: f64,
}

fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario::new(
            "Short ASCII",
            "log-?.txt",
            ["log-a.txt", "log-7.txt"],
            ["log-ab.txt", "log-c.csv"],
        ),
        Scenario::new(
            "Trailing star",
            "_*",
            ["_pid", "_SYSTEMD_UNIT"],
            ["logger", "request-id"],
        ),
        Scenario::new(
            "Multiple stars",
            "*prod*worker*error*",
            [
                "cluster-prod-02 service=worker level=error retry=3",
                "cluster-prod-11 service=worker-pool level=error code=42",
            ],
            [
                "cluster-prod-02 service=worker level=info retry=3",
                "cluster-dev-01 service=worker level=error retry=3",
            ],
        ),
        Scenario::new(
            "UTF-8 literals",
            "*東京*警告*",
            ["地域=東京 状態=警告 継続中", "地域=東京 状態=重大警告"],
            ["地域=東京 状態=正常 継続中", "地域=大阪 状態=警告 継続中"],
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
            format!("{}xb", run(text_len)),
            format!("{}-b", run(text_len / 2)),
        ],
        [run(text_len), format!("{}xc", run(text_len))],
    )
}

fn measure<T>(
    scenario: &Scenario,
    library: &'static str,
    compile: impl Fn(&str) -> T,
    matches: impl Fn(&T, &str) -> bool,
) -> Timing {
    let pattern = scenario.pattern.as_str();
    let matcher = compile(pattern);
    let match_ns = |texts: &[String; 2], expected: bool| {
        for text in texts {
            assert_eq!(
                matches(&matcher, text),
                expected,
                "{}, {library}: {text:.40}",
                scenario.name
            );
        }
        // Each call goes through both texts, so the time per match is half of it.
        median_call_ns(|| {
            for text in texts {
                black_box(matches(black_box(&matcher), black_box(text)));
            }
        }) / 2.0
    };

    Timing {
        library,
        build: median_call_ns(|| {
            black_box(compile(black_box(pattern)));
        }),
        matching: match_ns(&scenario.matching, true),
        other: match_ns(&scenario.other, false),
    }
}

fn measure_all(scenario: &Scenario) -> [Timing; 4] {
    [
        measure(
            scenario,
            "wildtext",
            |pattern| Pattern::new(pattern),
            Pattern::matches,
        ),
        measure(
            scenario,
            "glob",
            |pattern| glob::Pattern::new(pattern).expect("valid glob benchmark pattern"),
            glob::Pattern::matches,
        ),
        measure(
            scenario,
            "globset",
            |pattern| {
                Glob::new(pattern)
                    .expect("valid globset benchmark pattern")
                    .compile_matcher()
            },
            |matcher, input| matcher.is_match(input),
        ),
        measure(scenario, "wildmatch", WildMatch::new, WildMatch::matches),
    ]
}

/// Formats one time of each library, with the shortest in bold.
/// Times that look the same when rounded share the first place.
fn cells(timings: &[Timing; 4], time: impl Fn(&Timing) -> f64) -> [String; 4] {
    let best = timings.iter().map(&time).fold(f64::INFINITY, f64::min);
    let best = format!("{best:.1}");
    timings.each_ref().map(|timing| {
        let cell = format!("{:.1}", time(timing));
        if cell == best {
            format!("**{cell}**")
        } else {
            cell
        }
    })
}

fn main() {
    let results: Vec<_> = scenarios()
        .iter()
        .map(|scenario| (scenario.name, measure_all(scenario)))
        .collect();

    println!("Texts that match:\n");
    println!("| Scenario | Crate | Build (ns) | Match (ns) |");
    println!("| --- | --- | ---: | ---: |");
    for (scenario, timings) in &results {
        let build = cells(timings, |timing| timing.build);
        let matching = cells(timings, |timing| timing.matching);
        for ((timing, build), matching) in timings.iter().zip(build).zip(matching) {
            println!("| {scenario} | {} | {build} | {matching} |", timing.library);
        }
    }

    println!("\nTexts that don't match:\n");
    println!("| Scenario | Crate | Match (ns) |");
    println!("| --- | --- | ---: |");
    for (scenario, timings) in &results {
        let other = cells(timings, |timing| timing.other);
        for (timing, other) in timings.iter().zip(other) {
            println!("| {scenario} | {} | {other} |", timing.library);
        }
    }
}

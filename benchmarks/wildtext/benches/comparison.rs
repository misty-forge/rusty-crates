//! Compares matcher construction and matching on shared wildcard syntax.

mod common;

use std::hint::black_box;

use common::{Benchmark, Timing, end_report, measure_interleaved};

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

/// The times of one library in a scenario.
struct LibraryTimings {
    library: &'static str,
    build: Timing,
    matching: Timing,
    other: Timing,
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

/// The benchmarks of one library in a scenario.
struct LibraryBenchmarks<'a> {
    library: &'static str,
    /// Building the pattern, then matching the texts that match and those that don't.
    benchmarks: [Benchmark<'a>; 3],
}

fn library_benchmarks<'a, T: 'a>(
    scenario: &'a Scenario,
    library: &'static str,
    compile: impl Fn(&str) -> T + 'a,
    matches: impl Fn(&T, &str) -> bool + Copy + 'a,
) -> LibraryBenchmarks<'a> {
    let pattern = scenario.pattern.as_str();
    let match_benchmark = |texts: &'a [String; 2], expected: bool| {
        let matcher = compile(pattern);
        for text in texts {
            assert_eq!(
                matches(&matcher, text),
                expected,
                "{}, {library}: {text:.40}",
                scenario.name
            );
        }
        // Each call goes through both texts.
        Benchmark::new(2.0, move || {
            for text in texts {
                black_box(matches(black_box(&matcher), black_box(text)));
            }
        })
    };
    let matching = match_benchmark(&scenario.matching, true);
    let other = match_benchmark(&scenario.other, false);
    let build = Benchmark::new(1.0, move || {
        black_box(compile(black_box(pattern)));
    });

    LibraryBenchmarks {
        library,
        benchmarks: [build, matching, other],
    }
}

fn scenario_benchmarks(scenario: &Scenario) -> [LibraryBenchmarks<'_>; 4] {
    [
        library_benchmarks(
            scenario,
            "wildtext",
            |pattern| Pattern::new(pattern),
            Pattern::matches,
        ),
        library_benchmarks(
            scenario,
            "glob",
            |pattern| glob::Pattern::new(pattern).expect("valid glob benchmark pattern"),
            glob::Pattern::matches,
        ),
        library_benchmarks(
            scenario,
            "globset",
            |pattern| {
                Glob::new(pattern)
                    .expect("valid globset benchmark pattern")
                    .compile_matcher()
            },
            |matcher, input| matcher.is_match(input),
        ),
        library_benchmarks(scenario, "wildmatch", WildMatch::new, WildMatch::matches),
    ]
}

/// Measures all scenarios together and returns the timings of the libraries in each.
fn measure(scenarios: &[Scenario]) -> Vec<[LibraryTimings; 4]> {
    let mut benchmarks = Vec::new();
    let libraries: Vec<_> = scenarios
        .iter()
        .map(|scenario| {
            scenario_benchmarks(scenario).map(|library| {
                benchmarks.extend(library.benchmarks);
                library.library
            })
        })
        .collect();

    let mut timings = measure_interleaved(benchmarks).into_iter();
    let mut next = || timings.next().expect("a timing for each benchmark");
    libraries
        .into_iter()
        .map(|libraries| {
            libraries.map(|library| LibraryTimings {
                library,
                build: next(),
                matching: next(),
                other: next(),
            })
        })
        .collect()
}

/// Checks if the ranges between the quartiles overlap, so that the noise may
/// explain the difference.
fn overlap(a: &Timing, b: &Timing) -> bool {
    a.lower <= b.upper && b.lower <= a.upper
}

/// Formats the name of a library, with the measured crate underlined to stand out.
fn label(library: &str) -> String {
    if library == "wildtext" {
        format!("<ins>{library}</ins>")
    } else {
        library.to_owned()
    }
}

/// Formats one time of each library, with the shortest in bold and underlined.
/// So are the times that the noise doesn't tell from the shortest.
fn cells(timings: &[LibraryTimings; 4], timing: impl Fn(&LibraryTimings) -> Timing) -> [String; 4] {
    let timings = timings.each_ref().map(timing);
    let best = timings
        .iter()
        .min_by(|a, b| a.median.total_cmp(&b.median))
        .expect("four libraries");
    timings.each_ref().map(|timing| {
        let (median, spread) = (timing.median, timing.spread());
        if overlap(timing, best) {
            format!("**<ins>{median:.1}</ins>** {spread}")
        } else {
            format!("{median:.1} {spread}")
        }
    })
}

fn main() {
    let scenarios = scenarios();
    let timings = measure(&scenarios);

    println!("Texts that match:\n");
    println!("| Scenario | Crate | Build (ns) | Match (ns) |");
    println!("| --- | --- | ---: | ---: |");
    for (Scenario { name, .. }, timings) in scenarios.iter().zip(&timings) {
        let build = cells(timings, |timings| timings.build);
        let matching = cells(timings, |timings| timings.matching);
        for ((timings, build), matching) in timings.iter().zip(build).zip(matching) {
            println!(
                "| {name} | {} | {build} | {matching} |",
                label(timings.library)
            );
        }
    }

    println!("\nTexts that don't match:\n");
    println!("| Scenario | Crate | Match (ns) |");
    println!("| --- | --- | ---: |");
    for (Scenario { name, .. }, timings) in scenarios.iter().zip(&timings) {
        let other = cells(timings, |timings| timings.other);
        for (timings, other) in timings.iter().zip(other) {
            println!("| {name} | {} | {other} |", label(timings.library));
        }
    }
    end_report();
}

//! Compares matcher construction and matching on shared wildcard syntax.

mod common;
mod long_text_cases;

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
    let mut scenarios = vec![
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
    ];
    scenarios.extend(
        long_text_cases::CASES
            .iter()
            .map(|case| Scenario::new(case.name, case.pattern, case.matching, case.other)),
    );
    scenarios.extend([
        repeated_literal("Repeated ASCII literal", 'a', 1_000, 80_000),
        repeated_literal("Repeated UTF-8 literal", 'é', 100, 100_000),
    ]);
    scenarios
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

/// Formats the name and version of a library, with the measured crate underlined to stand out.
/// Its results belong to the next release, so its version is marked to be resolved there.
fn label(library: &str) -> String {
    let version = locked_version(library);
    if library == "wildtext" {
        let next = next_patch(version);
        format!("<ins>{library} <!-- version:next -->{next}<!-- /version --></ins>")
    } else {
        format!("{library} {version}")
    }
}

/// Returns the version of a package in the workspace lockfile.
fn locked_version(package: &str) -> &'static str {
    let mut lines = include_str!("../../../Cargo.lock").lines();
    let name = format!("name = \"{package}\"");
    lines
        .find(|line| *line == name)
        .and_then(|_| {
            lines
                .next()?
                .strip_prefix("version = \"")?
                .strip_suffix('"')
        })
        .expect("a locked version of each library")
}

/// Returns the version after a patch release, which is provisional until release-plz chooses the next one.
fn next_patch(version: &str) -> String {
    let (minor, patch) = version.rsplit_once('.').expect("a version with a patch");
    let patch: u64 = patch.parse().expect("a numeric patch version");
    format!("{minor}.{}", patch + 1)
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

/// Prints a row for each scenario with the times that the libraries take for an operation.
fn print_rows(
    operation: &str,
    scenarios: &[Scenario],
    timings: &[[LibraryTimings; 4]],
    timing: impl Fn(&LibraryTimings) -> Timing,
) {
    for (Scenario { name, .. }, timings) in scenarios.iter().zip(timings) {
        let cells = cells(timings, &timing).join(" | ");
        println!("| {operation}: {name} | {cells} |");
    }
}

fn main() {
    let scenarios = scenarios();
    let timings = measure(&scenarios);

    let libraries = timings[0].each_ref().map(|timings| label(timings.library));
    println!("Times in nanoseconds:\n");
    println!("| Scenario | {} |", libraries.join(" | "));
    println!("| --- |{}", " ---: |".repeat(libraries.len()));
    print_rows("Match", &scenarios, &timings, |timings| timings.matching);
    print_rows("Reject", &scenarios, &timings, |timings| timings.other);
    print_rows("Build", &scenarios, &timings, |timings| timings.build);
    end_report();
}

//! Runs cases of `Pattern::new` and `Pattern::matches` a fixed number of times for the performance gate,
//! which counts the instructions of each, see `.github/scripts/perf-gate.py`.
//!
//! With `--list`, prints the names of the cases, one per line. With the name of a case,
//! runs only that one. Without either, as in `cargo bench`, runs all cases.

mod long_text_cases;
mod repeated_literal_cases;
mod short_text_cases;

use std::{env, hint::black_box, process::ExitCode};

use wildtext::Pattern;

/// The number of times that a case goes through its short texts,
/// so that starting the process takes a negligible part of the instructions.
const SHORT_TEXT_ROUNDS: u32 = 100_000;

/// The number of times that a case goes through its texts such as log messages.
const LONG_TEXT_ROUNDS: u32 = 20_000;

/// The number of times that a case matches its text of a repeated character.
const REPEATED_LITERAL_ROUNDS: u32 = 100_000;

/// The number of times that a case builds a simple pattern.
const SIMPLE_BUILD_ROUNDS: u32 = 100_000;

/// The number of times that a case builds a longer pattern.
const LONGER_BUILD_ROUNDS: u32 = 20_000;

enum Operation {
    Build,
    Match { texts: Vec<String>, expected: bool },
}

impl Operation {
    /// Returns the name that starts the names of the cases, as in the comparison in the README of the crate.
    fn name(&self) -> &'static str {
        match self {
            Self::Build => "Build",
            Self::Match { expected: true, .. } => "Match",
            Self::Match {
                expected: false, ..
            } => "Reject",
        }
    }

    /// Returns the position of the operation in the report.
    fn rank(&self) -> u8 {
        match self {
            Self::Match { expected: true, .. } => 0,
            Self::Match {
                expected: false, ..
            } => 1,
            Self::Build => 2,
        }
    }
}

struct Case {
    name: String,
    pattern: String,
    operation: Operation,
    rounds: u32,
}

impl Case {
    fn new(scenario: &str, pattern: &str, operation: Operation, rounds: u32) -> Self {
        Self {
            name: format!("{}: {scenario}", operation.name()),
            pattern: pattern.to_owned(),
            operation,
            rounds,
        }
    }

    fn build(scenario: &str, pattern: &str, rounds: u32) -> Self {
        Self::new(scenario, pattern, Operation::Build, rounds)
    }

    fn matching(
        scenario: &str,
        pattern: &str,
        texts: &[&str],
        expected: bool,
        rounds: u32,
    ) -> Self {
        let texts = texts.iter().copied().map(str::to_owned).collect();
        Self::new(
            scenario,
            pattern,
            Operation::Match { texts, expected },
            rounds,
        )
    }

    fn run(&self) {
        let pattern = Pattern::new(&self.pattern);
        match &self.operation {
            Operation::Build => {
                assert_eq!(pattern.to_string(), self.pattern, "{}", self.name);
                for _ in 0..self.rounds {
                    black_box(Pattern::new(black_box(&self.pattern)));
                }
            }
            Operation::Match { texts, expected } => {
                for text in texts {
                    assert_eq!(pattern.matches(text), *expected, "{}", self.name);
                }
                for _ in 0..self.rounds {
                    for text in texts {
                        black_box(black_box(&pattern).matches(black_box(text)));
                    }
                }
            }
        }
    }
}

/// Returns the cases grouped by operation, in the order that the report shows the groups.
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for case in short_text_cases::CASES {
        let scenario = format!("{} `{}`", case.name, case.pattern);
        cases.push(Case::build(&scenario, case.pattern, SIMPLE_BUILD_ROUNDS));
        for (texts, expected) in case.groups() {
            cases.push(Case::matching(
                &scenario,
                case.pattern,
                texts,
                expected,
                SHORT_TEXT_ROUNDS,
            ));
        }
    }
    for case in long_text_cases::CASES {
        cases.push(Case::build(case.name, case.pattern, LONGER_BUILD_ROUNDS));
        for (texts, expected) in [(&case.matching, true), (&case.other, false)] {
            cases.push(Case::matching(
                case.name,
                case.pattern,
                texts,
                expected,
                LONG_TEXT_ROUNDS,
            ));
        }
    }
    for case in repeated_literal_cases::CASES {
        cases.push(Case::matching(
            &format!("Repeated literal, {}", case.name()),
            &case.pattern(),
            &[&case.text()],
            false,
            REPEATED_LITERAL_ROUNDS,
        ));
    }
    // The cases above only reject. One size is enough here, as they show how the time grows.
    let repeated = repeated_literal_cases::TYPICAL;
    cases.push(Case::matching(
        &format!("Repeated literal, {}", repeated.name()),
        &repeated.pattern(),
        &[&format!("{}xb", repeated.text())],
        true,
        REPEATED_LITERAL_ROUNDS,
    ));
    cases.push(Case::build(
        &format!(
            "Repeated literal, {}",
            repeated_literal_cases::compact(repeated.literal_len)
        ),
        &repeated.pattern(),
        LONGER_BUILD_ROUNDS,
    ));
    cases.sort_by_key(|case| case.operation.rank());
    cases
}

fn main() -> ExitCode {
    let cases = cases();
    // Cargo passes `--bench` to every benchmark.
    match env::args().skip(1).find(|arg| arg != "--bench").as_deref() {
        None => cases.iter().for_each(Case::run),
        Some("--list") => cases.iter().for_each(|case| println!("{}", case.name)),
        Some(name) => {
            let Some(case) = cases.iter().find(|case| case.name == name) else {
                eprintln!("unknown case: {name}");
                return ExitCode::FAILURE;
            };
            case.run();
        }
    }
    ExitCode::SUCCESS
}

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
}

struct Case {
    name: String,
    pattern: String,
    operation: Operation,
    rounds: u32,
}

impl Case {
    fn new(scenario: &str, pattern: String, operation: Operation, rounds: u32) -> Self {
        Self {
            name: format!("{}: {scenario}", operation.name()),
            pattern,
            operation,
            rounds,
        }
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
    let (mut matches, mut rejects, mut builds) = (Vec::new(), Vec::new(), Vec::new());
    for case in short_text_cases::CASES {
        let scenario = format!("{} `{}`", case.name, case.pattern);
        builds.push(Case::new(
            &scenario,
            case.pattern.to_owned(),
            Operation::Build,
            SIMPLE_BUILD_ROUNDS,
        ));
        for (texts, expected) in case.groups() {
            let cases = if expected { &mut matches } else { &mut rejects };
            cases.push(Case::new(
                &scenario,
                case.pattern.to_owned(),
                Operation::Match {
                    texts: texts.iter().copied().map(str::to_owned).collect(),
                    expected,
                },
                SHORT_TEXT_ROUNDS,
            ));
        }
    }
    for case in long_text_cases::CASES {
        for (cases, texts, expected) in [
            (&mut matches, case.matching, true),
            (&mut rejects, case.other, false),
        ] {
            cases.push(Case::new(
                case.name,
                case.pattern.to_owned(),
                Operation::Match {
                    texts: texts.map(str::to_owned).to_vec(),
                    expected,
                },
                LONG_TEXT_ROUNDS,
            ));
        }
        builds.push(Case::new(
            case.name,
            case.pattern.to_owned(),
            Operation::Build,
            LONGER_BUILD_ROUNDS,
        ));
    }
    for case in repeated_literal_cases::CASES {
        rejects.push(Case::new(
            &format!("Repeated literal, {}", case.name()),
            case.pattern(),
            Operation::Match {
                texts: vec![case.text()],
                expected: false,
            },
            REPEATED_LITERAL_ROUNDS,
        ));
    }
    // The cases above only reject. Building doesn't depend on the text.
    let repeated = repeated_literal_cases::Case::new(80_000, 1_000);
    matches.push(Case::new(
        &format!("Repeated literal, {}", repeated.name()),
        repeated.pattern(),
        Operation::Match {
            texts: vec![format!("{}xb", repeated.text())],
            expected: true,
        },
        REPEATED_LITERAL_ROUNDS,
    ));
    builds.push(Case::new(
        &format!(
            "Repeated literal, {}",
            repeated_literal_cases::compact(repeated.literal_len)
        ),
        repeated.pattern(),
        Operation::Build,
        LONGER_BUILD_ROUNDS,
    ));
    [matches, rejects, builds].into_iter().flatten().collect()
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

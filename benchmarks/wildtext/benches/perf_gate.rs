//! Runs cases of `Pattern::new` and `Pattern::matches` a fixed number of times for the performance gate,
//! which counts the instructions of each, see `.github/scripts/perf-gate.py`.
//!
//! With `--list`, prints the names of the cases, one per line. With the name of a case,
//! runs only that one. Without either, as in `cargo bench`, runs all cases.

mod repeated_literal_cases;
mod short_text_cases;

use std::{env, hint::black_box, process::ExitCode};

use wildtext::Pattern;

/// The number of times that a case goes through its short texts,
/// so that starting the process takes a negligible part of the instructions.
const SHORT_TEXT_ROUNDS: u32 = 100_000;

/// The number of times that a case matches its long text.
const REPEATED_LITERAL_ROUNDS: u32 = 100_000;

/// The number of times that a case builds a simple pattern.
const SIMPLE_BUILD_ROUNDS: u32 = 100_000;

/// The number of times that a case builds a longer pattern.
const LONGER_BUILD_ROUNDS: u32 = 20_000;

enum Operation {
    Build,
    Match { texts: Vec<String>, expected: bool },
}

struct Case {
    name: String,
    pattern: String,
    operation: Operation,
    rounds: u32,
}

impl Case {
    fn build(name: &str, pattern: String, rounds: u32) -> Self {
        Self {
            name: format!("Build {name}"),
            pattern,
            operation: Operation::Build,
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

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for case in short_text_cases::CASES {
        cases.push(Case::build(
            &format!("{} `{}`", case.name, case.pattern),
            case.pattern.to_owned(),
            SIMPLE_BUILD_ROUNDS,
        ));
        for (texts, expected) in case.groups() {
            let outcome = if expected { "matching" } else { "other" };
            cases.push(Case {
                name: format!("{} `{}`, {outcome} texts", case.name, case.pattern),
                pattern: case.pattern.to_owned(),
                operation: Operation::Match {
                    texts: texts.iter().copied().map(str::to_owned).collect(),
                    expected,
                },
                rounds: SHORT_TEXT_ROUNDS,
            });
        }
    }
    for case in repeated_literal_cases::CASES {
        cases.push(Case {
            name: format!("Repeated literal, {}", case.name()),
            pattern: case.pattern(),
            operation: Operation::Match {
                texts: vec![case.text()],
                expected: false,
            },
            rounds: REPEATED_LITERAL_ROUNDS,
        });
    }
    for (name, pattern) in [
        ("multiple stars", "*prod*worker*error*".to_owned()),
        ("UTF-8 literals", "*東京*警告*".to_owned()),
        ("long literal", repeated_literal_cases::CASES[0].pattern()),
    ] {
        cases.push(Case::build(name, pattern, LONGER_BUILD_ROUNDS));
    }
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

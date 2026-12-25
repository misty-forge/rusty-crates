//! Runs cases of `Pattern::matches` a fixed number of times for the performance gate,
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
const REPEATED_LITERAL_ROUNDS: u32 = 2_000;

struct Case {
    name: String,
    pattern: String,
    texts: Vec<String>,
    expected: bool,
    rounds: u32,
}

impl Case {
    fn run(&self) {
        let pattern = Pattern::new(&self.pattern);
        for text in &self.texts {
            assert_eq!(pattern.matches(text), self.expected, "{}", self.name);
        }
        for _ in 0..self.rounds {
            for text in &self.texts {
                black_box(black_box(&pattern).matches(black_box(text)));
            }
        }
    }
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for case in short_text_cases::CASES {
        for (texts, expected, outcome) in [
            (case.matching, true, "matching"),
            (case.other, false, "other"),
        ] {
            if !texts.is_empty() {
                cases.push(Case {
                    name: format!("{} `{}`, {outcome} texts", case.name, case.pattern),
                    pattern: case.pattern.to_owned(),
                    texts: texts.iter().copied().map(str::to_owned).collect(),
                    expected,
                    rounds: SHORT_TEXT_ROUNDS,
                });
            }
        }
    }
    for case in repeated_literal_cases::CASES {
        cases.push(Case {
            name: format!("Repeated literal, {}", case.name()),
            pattern: case.pattern(),
            texts: vec![case.text()],
            expected: false,
            rounds: REPEATED_LITERAL_ROUNDS,
        });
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

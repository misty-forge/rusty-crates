//! Measures `Pattern::matches` on simple patterns against short texts,
//! as in a program that checks field names or file names.
//!
//! Each row reports one match, including the loop around it, and covers either
//! texts that match or texts that don't. Differences of a few percent show more
//! reliably in the instructions than in times of a few nanoseconds.

mod common;
mod instructions;
mod short_text_cases;

use std::hint::black_box;

use common::{Benchmark, end_report, measure_interleaved};
use instructions::median_call_instructions;
use short_text_cases::{CASES, Case};
use wildtext::Pattern;

/// The number of times that one measured call goes through the texts,
/// so that the cost of the measurement itself disappears.
const ROUNDS: u32 = 100_000;

/// A pattern with texts that have the same outcome.
struct Group {
    case: &'static Case,
    pattern: Pattern,
    texts: &'static [&'static str],
    expected: bool,
}

impl Group {
    /// Matches all texts [`ROUNDS`] times.
    fn run(&self) {
        for _ in 0..ROUNDS {
            for text in self.texts {
                black_box(black_box(&self.pattern).matches(black_box(text)));
            }
        }
    }

    fn matches_per_run(&self) -> f64 {
        f64::from(ROUNDS) * f64::from(u32::try_from(self.texts.len()).expect("few texts"))
    }
}

/// Returns the groups of all cases after checking the result of each match.
fn groups() -> Vec<Group> {
    let mut groups = Vec::new();
    for case in CASES {
        for (texts, expected) in case.groups() {
            let pattern = Pattern::new(case.pattern);
            for text in texts {
                assert_eq!(pattern.matches(text), expected, "{}: {text}", case.pattern);
            }
            groups.push(Group {
                case,
                pattern,
                texts,
                expected,
            });
        }
    }
    groups
}

fn main() {
    if let Err(error) = median_call_instructions(|| ()) {
        eprintln!("Instructions can't be counted here: {error}");
    }
    let groups = groups();
    let benchmarks = groups
        .iter()
        .map(|group| Benchmark::new(group.matches_per_run(), || group.run()))
        .collect();
    let timings = measure_interleaved(benchmarks);

    println!("| Case | Pattern | Texts match | Instructions | Match (ns) |");
    println!("| --- | --- | --- | ---: | ---: |");
    for (group, timing) in groups.iter().zip(timings) {
        let instructions = median_call_instructions(|| group.run()).map_or_else(
            |_| "n/a".to_owned(),
            |count| format!("{:.1}", count / group.matches_per_run()),
        );
        println!(
            "| {} | `{}` | {} | {instructions} | {:.2} {} |",
            group.case.name,
            group.case.pattern,
            if group.expected { "yes" } else { "no" },
            timing.median,
            timing.spread()
        );
    }
    end_report();
}

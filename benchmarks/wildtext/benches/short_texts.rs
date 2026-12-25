//! Measures `Pattern::matches` on simple patterns against short texts,
//! as in a program that checks field names or file names.
//!
//! Each row reports one match, including the loop around it, and covers either
//! texts that match or texts that don't. Differences of a few percent show more
//! reliably in the instructions than in times of a few nanoseconds.

mod common;
mod instructions;

use std::hint::black_box;

use common::median_call_ns;
use instructions::median_call_instructions;
use wildtext::Pattern;

/// The number of times that one measured call goes through the texts,
/// so that the cost of the measurement itself disappears.
const ROUNDS: u32 = 1_000;

/// The number of measured calls in each batch that counts instructions.
const CALLS_PER_BATCH: u32 = 100;

struct Case {
    name: &'static str,
    pattern: &'static str,
    matching: &'static [&'static str],
    other: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case {
        name: "Literal",
        pattern: "logger",
        matching: &["logger"],
        other: &["level", "logged", "message", "request-id"],
    },
    Case {
        name: "Trailing star",
        pattern: "_*",
        matching: &["_pid", "_SYSTEMD_UNIT", "_HOSTNAME", "_transport"],
        other: &["logger", "request-id", "level", "message"],
    },
    Case {
        name: "Trailing star",
        pattern: "log*",
        matching: &["logger", "log.file.path", "log-id", "logs"],
        other: &["level", "request-id", "_pid", "message"],
    },
    Case {
        name: "Leading star",
        pattern: "*id",
        matching: &["request-id", "_pid", "trace.id", "user_id"],
        other: &["logger", "_SYSTEMD_UNIT", "level", "identity"],
    },
    Case {
        name: "Middle star",
        pattern: "log*id",
        matching: &["log-id", "logger.id", "log.stream.id", "logid"],
        other: &["logger", "request-id", "level", "log.file.path"],
    },
    Case {
        name: "Question mark",
        pattern: "k?s.*",
        matching: &["k8s.pod", "k8s.namespace", "k3s.node", "k8s.pod.name"],
        other: &["logger", "kind", "k8s_pod", "request-id"],
    },
    Case {
        name: "Star alone",
        pattern: "*",
        matching: &["logger", "request-id", "_pid", "_SYSTEMD_UNIT"],
        other: &[],
    },
];

/// Measures a pattern against texts with the same outcome and prints a row.
fn measure(case: &Case, texts: &[&str], expected: bool) {
    let pattern = Pattern::new(case.pattern);
    for text in texts {
        assert_eq!(pattern.matches(text), expected, "{}: {text}", case.pattern);
    }

    let run = || {
        for _ in 0..ROUNDS {
            for text in texts {
                black_box(black_box(&pattern).matches(black_box(text)));
            }
        }
    };
    let matches_per_call =
        f64::from(ROUNDS) * f64::from(u32::try_from(texts.len()).expect("few texts"));
    let instructions = median_call_instructions(run, CALLS_PER_BATCH).map_or_else(
        |_| "n/a".to_owned(),
        |count| format!("{:.1}", count / matches_per_call),
    );
    let nanos = median_call_ns(run) / matches_per_call;
    println!(
        "| {} | `{}` | {} | {instructions} | {nanos:.2} |",
        case.name,
        case.pattern,
        if expected { "yes" } else { "no" },
    );
}

fn main() {
    if let Err(error) = median_call_instructions(|| (), 1_000) {
        eprintln!("Instructions can't be counted here: {error}");
    }
    println!("| Case | Pattern | Texts match | Instructions | Match (ns) |");
    println!("| --- | --- | --- | ---: | ---: |");
    for case in CASES {
        for (texts, expected) in [(case.other, false), (case.matching, true)] {
            if !texts.is_empty() {
                measure(case, texts, expected);
            }
        }
    }
}

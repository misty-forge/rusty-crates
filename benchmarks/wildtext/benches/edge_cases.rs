//! Measures `Pattern::matches` on the edge cases of matching the text after the last star.
//!
//! Each row reports the median time of one match and that time per byte of text,
//! so that rows with the same pattern and growing text show whether the time is linear.

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use wildtext::Pattern;

struct Case {
    group: &'static str,
    name: String,
    pattern: String,
    text: String,
    expected: bool,
}

impl Case {
    fn new(
        group: &'static str,
        name: impl Into<String>,
        pattern: impl Into<String>,
        text: impl Into<String>,
        expected: bool,
    ) -> Self {
        Self {
            group,
            name: name.into(),
            pattern: pattern.into(),
            text: text.into(),
            expected,
        }
    }
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();

    // The case from issue #58: `*`, a run of `a`s and `?b` against a longer run of `a`s.
    for (text_len, literal_len) in [
        (20_000, 1_000),
        (40_000, 1_000),
        (80_000, 1_000),
        (80_000, 250),
        (80_000, 500),
        (80_000, 2_000),
    ] {
        cases.push(Case::new(
            "Repeated literal after the last star",
            format!("text {text_len}, literal {literal_len}"),
            format!("*{}?b", "a".repeat(literal_len)),
            "a".repeat(text_len),
            false,
        ));
    }

    // Overlapping occurrences of the literal after the last star, as in 0.1.1.
    cases.push(Case::new("Overlapping", "*aa / baaa", "*aa", "baaa", true));
    for text_len in [1_000, 10_000, 100_000] {
        cases.push(Case::new(
            "Overlapping",
            format!("*aa / b + {text_len} a"),
            "*aa",
            format!("b{}", "a".repeat(text_len)),
            true,
        ));
    }

    // `?` and multi-byte characters after the last star.
    for text_len in [1_000, 10_000, 100_000] {
        cases.push(Case::new(
            "UTF-8 after the last star",
            format!("*?é? / {text_len} é + 🦀"),
            "*?é?",
            format!("{}🦀", "é".repeat(text_len)),
            true,
        ));
        cases.push(Case::new(
            "UTF-8 after the last star",
            format!("*{{100 é}}?b / {text_len} é"),
            format!("*{}?b", "é".repeat(100)),
            "é".repeat(text_len),
            false,
        ));
        cases.push(Case::new(
            "UTF-8 after the last star",
            format!("*{{100 ?}} / {text_len} 🦀"),
            format!("*{}", "?".repeat(100)),
            "🦀".repeat(text_len),
            true,
        ));
    }

    // The text after the last star is longer than what the head leaves.
    for len in [100, 1_000, 10_000] {
        let run = "a".repeat(len);
        cases.push(Case::new(
            "Tail longer than the rest",
            format!("{{{len} a}}*{{{len} a}} / {} a", 2 * len - 1),
            format!("{run}*{run}"),
            "a".repeat(2 * len - 1),
            false,
        ));
    }

    // No star.
    for len in [100, 10_000] {
        cases.push(Case::new(
            "No star",
            format!("{{{len} a}}?b / {len} a + xb"),
            format!("{}?b", "a".repeat(len)),
            format!("{}xb", "a".repeat(len)),
            true,
        ));
    }

    // A trailing star.
    for len in [100, 10_000] {
        cases.push(Case::new(
            "Trailing star",
            format!("{{{len} a}}?* / {} a", 2 * len),
            format!("{}?*", "a".repeat(len)),
            "a".repeat(2 * len),
            true,
        ));
    }

    // Several stars: only the last one used to retry.
    for text_len in [20_000, 80_000] {
        cases.push(Case::new(
            "Several stars",
            format!("*x*{{1000 a}}?b / x + {text_len} a"),
            format!("*x*{}?b", "a".repeat(1_000)),
            format!("x{}", "a".repeat(text_len)),
            false,
        ));
        cases.push(Case::new(
            "Several stars",
            format!("*{{50 a*}}{{1000 a}}?b / {text_len} a"),
            format!("{}*{}?b", "*a".repeat(50), "a".repeat(1_000)),
            "a".repeat(text_len),
            false,
        ));
    }

    cases
}

/// Returns the median time of one call, using batches of at least about a millisecond.
fn median(mut f: impl FnMut()) -> Duration {
    let start = Instant::now();
    f();
    let once = start.elapsed().max(Duration::from_nanos(1));
    let per_batch = u32::try_from(Duration::from_millis(1).as_nanos() / once.as_nanos())
        .unwrap_or(u32::MAX)
        .max(1);

    let mut samples = [Duration::ZERO; 9];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..per_batch {
            f();
        }
        *sample = start.elapsed() / per_batch;
    }
    samples.sort();
    samples[samples.len() / 2]
}

fn main() {
    println!("| Case | Group | Text (bytes) | Match (µs) | Per byte (ns) |");
    println!("| --- | --- | ---: | ---: | ---: |");
    for case in cases() {
        let pattern = Pattern::new(&case.pattern);
        assert_eq!(
            pattern.matches(&case.text),
            case.expected,
            "{}: {}",
            case.group,
            case.name
        );

        let time = median(|| {
            black_box(black_box(&pattern).matches(black_box(&case.text)));
        });
        let micros = time.as_secs_f64() * 1e6;
        #[expect(
            clippy::cast_precision_loss,
            reason = "benchmark text lengths are far below 2^52"
        )]
        let per_byte = time.as_secs_f64() * 1e9 / case.text.len() as f64;
        println!(
            "| {} | {} | {} | {micros:.3} | {per_byte:.3} |",
            case.name,
            case.group,
            case.text.len()
        );
    }
}

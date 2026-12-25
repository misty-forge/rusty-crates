//! Lists the changed Rust lines that the workspace tests don't cover.

mod diff;
mod lcov;

use std::{collections::BTreeMap, env, error::Error, fs, ops::RangeInclusive, path::Path};

use crate::command::CommandExt;

use super::coverage;
use diff::ChangedLines;
use lcov::Report;

/// Generates the coverage report and prints the uncovered lines changed since the merge base with `base`.
pub(crate) fn run(base: &str) -> Result<(), Box<dyn Error>> {
    // Read the changes first to reject an unknown base before the slow coverage run.
    let changed = diff::changed_lines(base)?;
    if changed.is_empty() {
        println!("No Rust lines changed since the merge base with {base}.");
        return Ok(());
    }
    // A compiler cache can replace the workspace path in the report. An empty value disables a configured wrapper.
    coverage::new().env("RUSTC_WRAPPER", "").run()?;
    let report = fs::read_to_string(coverage::REPORT)
        .map_err(|error| format!("could not read {}: {error}", coverage::REPORT))?;
    let root = env::current_dir()?.canonicalize()?;
    let report = lcov::parse(&report, |path| {
        // A source that no longer exists can't be a changed file.
        let path = Path::new(path).canonicalize().ok()?;
        Some(path.strip_prefix(&root).ok()?.to_path_buf())
    })?;
    print!("{}", summary(&changed, &report, base));
    Ok(())
}

fn summary(changed: &ChangedLines, report: &Report, base: &str) -> String {
    let mut uncovered = String::new();
    let mut unmeasured = String::new();
    for (path, ranges) in changed {
        let Some(hits) = report.get(Path::new(path)) else {
            unmeasured.push_str(&format!("{path}\n"));
            continue;
        };
        for range in uncovered_ranges(ranges, hits) {
            let (start, end) = range.into_inner();
            uncovered.push_str(&format!("{path}:{start}"));
            if start != end {
                uncovered.push_str(&format!(" - {path}:{end}"));
            }
            uncovered.push('\n');
        }
    }
    let mut summary = if !uncovered.is_empty() {
        format!("Uncovered lines changed since the merge base with {base}:\n{uncovered}")
    } else if unmeasured.is_empty() {
        format!("Every line changed since the merge base with {base} is covered.\n")
    } else {
        format!("Every measured line changed since the merge base with {base} is covered.\n")
    };
    if !unmeasured.is_empty() {
        summary.push_str(&format!(
            "\nChanged files missing from the coverage report:\n{unmeasured}"
        ));
    }
    summary
}

/// Returns the changed lines without hits, joining the adjacent ones.
fn uncovered_ranges(
    changed: &[RangeInclusive<u32>],
    hits: &BTreeMap<u32, u64>,
) -> Vec<RangeInclusive<u32>> {
    let mut ranges: Vec<RangeInclusive<u32>> = Vec::new();
    for (&line, _) in hits
        .iter()
        .filter(|&(line, &count)| count == 0 && changed.iter().any(|range| range.contains(line)))
    {
        match ranges.last_mut() {
            Some(last) if *last.end() + 1 == line => *last = *last.start()..=line,
            _ => ranges.push(line..=line),
        }
    }
    ranges
}

#[cfg(test)]
#[expect(
    clippy::single_range_in_vec_init,
    reason = "a file can have a single changed range"
)]
mod tests {
    use super::*;

    fn changed(files: &[(&str, &[RangeInclusive<u32>])]) -> ChangedLines {
        files
            .iter()
            .map(|(path, ranges)| ((*path).to_owned(), ranges.to_vec()))
            .collect()
    }

    fn report(path: &str, hits: &[(u32, u64)]) -> Report {
        Report::from([(path.into(), hits.iter().copied().collect())])
    }

    #[test]
    fn lists_only_changed_lines_without_hits() {
        let changed = changed(&[("src/a.rs", &[2..=5, 9..=9])]);
        let report = report(
            "src/a.rs",
            &[(1, 0), (2, 1), (3, 0), (4, 0), (5, 0), (6, 0), (9, 0)],
        );
        assert_eq!(
            summary(&changed, &report, "main"),
            "Uncovered lines changed since the merge base with main:\nsrc/a.rs:3 - src/a.rs:5\nsrc/a.rs:9\n"
        );
    }

    #[test]
    fn says_when_every_changed_line_is_covered() {
        let changed = changed(&[("src/a.rs", &[1..=2])]);
        let report = report("src/a.rs", &[(1, 3), (4, 0)]);
        assert_eq!(
            summary(&changed, &report, "main"),
            "Every line changed since the merge base with main is covered.\n"
        );
    }

    #[test]
    fn names_changed_files_missing_from_the_report() {
        let changed = changed(&[("src/a.rs", &[1..=1]), ("src/b.rs", &[1..=1])]);
        let report = report("src/a.rs", &[(1, 1)]);
        assert_eq!(
            summary(&changed, &report, "main"),
            "Every measured line changed since the merge base with main is covered.\n\nChanged files missing from the coverage report:\nsrc/b.rs\n"
        );
    }
}

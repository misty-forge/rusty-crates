//! Lists the changed Rust lines that the workspace tests don't cover.

mod diff;
mod lcov;

use std::{
    collections::BTreeMap, env, error::Error, fs, ops::RangeInclusive, path::Path, process::Command,
};

use crate::command::CommandExt;

use super::coverage;
use diff::ChangedLines;
use lcov::Report;

/// Generates the coverage report and prints the uncovered lines changed since the merge base with `base`.
pub(crate) fn run(base: &str) -> Result<(), Box<dyn Error>> {
    print!("{}", analyze(base, || diff::changed_lines(base), measure)?);
    Ok(())
}

fn analyze(
    base: &str,
    changed_lines: impl Fn() -> Result<ChangedLines, Box<dyn Error>>,
    measure: impl FnOnce() -> Result<Report, Box<dyn Error>>,
) -> Result<String, Box<dyn Error>> {
    // Read the changes first to reject an unknown base before the slow coverage run.
    let changed = changed_lines()?;
    if changed.is_empty() {
        return Ok(format!(
            "No Rust lines changed since the merge base with {base}.\n"
        ));
    }
    let report = measure()?;
    // An edit during the run can shift lines, so the report wouldn't match the changes.
    if changed_lines()? != changed {
        return Err("Rust files changed during the coverage run, so run the recipe again".into());
    }
    Ok(summary(&changed, &report, base))
}

fn measure() -> Result<Report, Box<dyn Error>> {
    coverage_command().run()?;
    let report = fs::read_to_string(coverage::REPORT)
        .map_err(|error| format!("could not read {}: {error}", coverage::REPORT))?;
    let root = env::current_dir()?.canonicalize()?;
    lcov::parse(&report, |path| {
        // A source that no longer exists can't be a changed file.
        let path = Path::new(path).canonicalize().ok()?;
        Some(path.strip_prefix(&root).ok()?.to_path_buf())
    })
}

fn coverage_command() -> Command {
    let mut command = coverage::new();
    // A compiler cache can replace the workspace path in the report. An empty value disables a configured wrapper.
    command.env("RUSTC_WRAPPER", "");
    // The report has no records for code behind disabled features.
    command.arg("--all-features");
    command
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
    } else {
        // The report has no records for lines without code or for other platforms' code.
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
mod tests;

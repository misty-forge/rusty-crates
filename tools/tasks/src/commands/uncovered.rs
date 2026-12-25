//! Lists the changed Rust lines that the workspace tests don't cover.

mod diff;
mod lcov;
mod scratch;

use std::{
    collections::BTreeMap, env, error::Error, fs, ops::RangeInclusive, path::Path,
    process::Command, time::SystemTime,
};

use crate::command::CommandExt;

use super::coverage;
use diff::ChangedLines;
use lcov::Report;
use scratch::ScratchDir;

/// Generates the coverage report and prints the uncovered lines changed since the merge base with `base`.
/// Prints nothing if there are none.
pub(crate) fn run(base: &str) -> Result<(), Box<dyn Error>> {
    let started = SystemTime::now();
    // Read the changes first to reject an unknown base before the slow coverage run.
    let changed = diff::changed_lines(base)?;
    if changed.is_empty() {
        return Ok(());
    }
    let report = measure()?;
    // The report may not match files edited during the run, so don't show any results.
    if diff::modified_since(started)? {
        return Err("files changed during the coverage run, so run the recipe again".into());
    }
    print!("{}", uncovered_lines(&changed, &report));
    Ok(())
}

fn measure() -> Result<Report, Box<dyn Error>> {
    let scratch = ScratchDir::new()?;
    let report = scratch.path().join("lcov.info");
    coverage_command(scratch.path(), &report).run_silently()?;
    let report = fs::read_to_string(&report)
        .map_err(|error| format!("could not read {}: {error}", report.display()))?;
    let root = env::current_dir()?.canonicalize()?;
    lcov::parse(&report, |path| {
        // A source that no longer exists can't be a changed file.
        let path = Path::new(path).canonicalize().ok()?;
        Some(path.strip_prefix(&root).ok()?.to_path_buf())
    })
}

fn coverage_command(target_dir: &Path, report: &Path) -> Command {
    let mut command = coverage::new(report);
    // Runs that share a directory delete each other's data when they overlap. That can leave an incomplete
    // report, which looks like full coverage here.
    command.env("CARGO_LLVM_COV_TARGET_DIR", target_dir);
    // A compiler cache can replace the workspace path in the report. An empty value disables a configured wrapper.
    command.env("RUSTC_WRAPPER", "");
    // The report has no records for code behind disabled features.
    command.arg("--all-features");
    command
}

/// Lists the changed lines without hits as `path:line` links, one range per line.
/// Files that the report leaves out, such as tests, have no hits to check.
fn uncovered_lines(changed: &ChangedLines, report: &Report) -> String {
    let mut uncovered = String::new();
    for (path, ranges) in changed {
        let Some(hits) = report.get(Path::new(path)) else {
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
    uncovered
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

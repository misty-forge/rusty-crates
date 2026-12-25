//! Finds the Rust lines that the working tree changes.

use std::{
    collections::BTreeMap, error::Error, fs, ops::RangeInclusive, process::Command,
    time::SystemTime,
};

use super::coverage;

/// Changed line ranges by slash-separated path from the repository root.
pub(super) type ChangedLines = BTreeMap<String, Vec<RangeInclusive<u32>>>;

/// Returns the lines that differ from the merge base of `base` and `HEAD`, including untracked files.
/// Leaves out the packages that the coverage report excludes.
pub(super) fn changed_lines(base: &str) -> Result<ChangedLines, Box<dyn Error>> {
    let diff = git(&diff_args(base))?;
    let mut changed = parse(&diff)?;
    let mut untracked_args = vec!["ls-files", "--others", "--exclude-standard", "-z", "--"];
    untracked_args.extend(coverage::SOURCES);
    let untracked = git(&untracked_args)?;
    for path in untracked.split_terminator('\0') {
        changed
            .entry(path.to_owned())
            .or_default()
            .push(1..=u32::MAX);
    }
    Ok(changed)
}

/// Tells whether any file in the working tree, except the ignored ones, was modified after `time`.
pub(super) fn modified_since(time: SystemTime) -> Result<bool, Box<dyn Error>> {
    let files = git(&[
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    ])?;
    Ok(files
        .split_terminator('\0')
        .filter_map(|path| fs::metadata(path).and_then(|file| file.modified()).ok())
        .any(|modified| modified > time))
}

fn diff_args(base: &str) -> Vec<&str> {
    // The options override user configuration that would change the format.
    let mut args = vec![
        "-c",
        "core.quotePath=false",
        "diff",
        "--merge-base",
        "--unified=0",
        "--inter-hunk-context=0",
        "--find-renames",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--text",
        "--no-relative",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        base,
        "--",
    ];
    args.extend(coverage::SOURCES);
    args
}

fn git(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let mut command = Command::new("git");
    command.args(args);
    let output = command
        .output()
        .map_err(|error| format!("could not run {command:?}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{command:?} failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    // Source lines may have any encoding, and only their count matters.
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Parses a unified diff without context lines.
fn parse(diff: &str) -> Result<ChangedLines, Box<dyn Error>> {
    let mut changed = ChangedLines::new();
    let mut path = None;
    let mut lines = diff.lines();
    while let Some(line) = lines.next() {
        if let Some(target) = line.strip_prefix("+++ ") {
            path = target_path(target)?;
        } else if line.starts_with("@@ ") {
            let (removed, added) =
                parse_hunk(line).ok_or_else(|| format!("unexpected hunk header {line:?}"))?;
            if let (Some(path), true) = (&path, added.1 > 0) {
                changed
                    .entry(String::clone(path))
                    .or_default()
                    .push(added.0..=added.0 + (added.1 - 1));
            }
            // Skip the hunk's body, where a source line can look like a header.
            let mut body = removed.1 + added.1;
            while body > 0 {
                let line = lines.next().ok_or("unexpected end of the diff")?;
                if !line.starts_with('\\') {
                    body -= 1;
                }
            }
        }
    }
    Ok(changed)
}

/// Returns the path of a changed file, or `None` for a deleted one.
fn target_path(target: &str) -> Result<Option<String>, Box<dyn Error>> {
    // Git ends a path that has spaces with a tab.
    let target = target.strip_suffix('\t').unwrap_or(target);
    if target == "/dev/null" {
        return Ok(None);
    }
    let path = target
        .strip_prefix("b/")
        .ok_or_else(|| format!("unsupported path {target} in the diff"))?;
    Ok(Some(path.to_owned()))
}

/// Returns the start and length of the removed and added ranges.
fn parse_hunk(header: &str) -> Option<((u32, u32), (u32, u32))> {
    let mut parts = header.strip_prefix("@@ ")?.split(' ');
    let removed = parse_range(parts.next()?.strip_prefix('-')?)?;
    let added = parse_range(parts.next()?.strip_prefix('+')?)?;
    Some((removed, added))
}

fn parse_range(range: &str) -> Option<(u32, u32)> {
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}

#[cfg(test)]
mod tests;

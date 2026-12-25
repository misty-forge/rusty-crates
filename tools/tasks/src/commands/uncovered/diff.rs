//! Finds the Rust lines that the working tree changes.

use std::{collections::BTreeMap, error::Error, ops::RangeInclusive, process::Command};

/// Changed line ranges by slash-separated path from the repository root.
pub(super) type ChangedLines = BTreeMap<String, Vec<RangeInclusive<u32>>>;

/// Returns the lines that differ from the merge base of `base` and `HEAD`, including untracked files.
pub(super) fn changed_lines(base: &str) -> Result<ChangedLines, Box<dyn Error>> {
    // The options override user configuration that would change the format.
    let diff = git(&[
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
        "--no-relative",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        base,
        "--",
        "*.rs",
    ])?;
    let mut changed = parse(&diff)?;
    let untracked = git(&[
        "ls-files",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        "*.rs",
    ])?;
    for path in untracked.split_terminator('\0') {
        changed
            .entry(path.to_owned())
            .or_default()
            .push(1..=u32::MAX);
    }
    Ok(changed)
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
#[expect(
    clippy::single_range_in_vec_init,
    reason = "a file can have a single changed range"
)]
mod tests {
    use super::*;

    #[test]
    fn collects_added_ranges_by_file() {
        let diff = "\
--- a/src/a.rs
+++ b/src/a.rs
@@ -1 +1,2 @@ fn a() {
-old
+new
+new
@@ -7,2 +8,0 @@
-old
-old
@@ -20,0 +20 @@
+new
\\ No newline at end of file
--- /dev/null
+++ b/src/with space.rs\t
@@ -0,0 +1,3 @@
+new
+new
+new
--- a/src/deleted.rs
+++ /dev/null
@@ -1 +0,0 @@
-old
";
        assert_eq!(
            parse(diff).unwrap(),
            ChangedLines::from([
                ("src/a.rs".to_owned(), vec![1..=2, 20..=20]),
                ("src/with space.rs".to_owned(), vec![1..=3]),
            ])
        );
    }

    #[test]
    fn ignores_source_lines_that_look_like_headers() {
        let diff = "\
+++ b/src/a.rs
@@ -1 +1 @@
--- a/src/b.rs
+++ b/src/b.rs
@@ -5,0 +6 @@
+new
";
        assert_eq!(
            parse(diff).unwrap(),
            ChangedLines::from([("src/a.rs".to_owned(), vec![1..=1, 6..=6])])
        );
    }

    #[test]
    fn rejects_unsupported_input() {
        for diff in [
            "+++ \"b/src/\\\"a.rs\"\n",
            "+++ b/src/a.rs\n@@ -1 @@\n",
            "+++ b/src/a.rs\n@@ -1 +1 @@\n-old\n",
        ] {
            assert!(parse(diff).is_err(), "{diff}");
        }
    }
}

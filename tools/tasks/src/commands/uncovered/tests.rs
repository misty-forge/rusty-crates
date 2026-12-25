#![expect(
    clippy::single_range_in_vec_init,
    reason = "a file can have a single changed range"
)]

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
fn says_when_every_measured_line_is_covered() {
    let changed = changed(&[("src/a.rs", &[1..=2])]);
    let report = report("src/a.rs", &[(1, 3), (4, 0)]);
    assert_eq!(
        summary(&changed, &report, "main"),
        "Every measured line changed since the merge base with main is covered.\n"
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

#[test]
fn measures_code_behind_optional_features() {
    assert!(
        coverage_command()
            .get_args()
            .any(|arg| arg == "--all-features")
    );
}

#[test]
fn rejects_changes_made_during_the_coverage_run() {
    let edited = std::cell::Cell::new(false);
    let result = analyze(
        "main",
        || {
            let line = if edited.get() { 7 } else { 1 };
            Ok(changed(&[("src/a.rs", &[line..=line])]))
        },
        || {
            edited.set(true);
            Ok(report("src/a.rs", &[(1, 1), (7, 0)]))
        },
    );
    assert!(result.is_err(), "{result:?}");
}

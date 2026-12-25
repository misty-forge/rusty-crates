#![expect(
    clippy::single_range_in_vec_init,
    reason = "a file can have a single changed range"
)]

use std::{
    cell::Cell,
    time::{Duration, SystemTime},
};

use super::{diff::Source, *};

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

/// Changed range, modification time and contents of the only source.
type State = (RangeInclusive<u32>, u64, &'static str);

/// Analyzes a run that starts with one state of the source and ends with another.
fn analyze_edit(before: &State, after: &State) -> Result<String, Box<dyn Error>> {
    let measured = Cell::new(false);
    analyze(
        "main",
        || {
            let (range, modified, contents) = if measured.get() { after } else { before };
            Ok(Changes {
                lines: changed(&[("src/a.rs", std::slice::from_ref(range))]),
                sources: vec![Some(Source {
                    modified: SystemTime::UNIX_EPOCH + Duration::from_secs(*modified),
                    contents: contents.as_bytes().to_vec(),
                })],
            })
        },
        || {
            measured.set(true);
            Ok(report("src/a.rs", &[(1, 1)]))
        },
    )
}

#[test]
fn rejects_edits_made_during_the_coverage_run() {
    for (name, before, after) in [
        ("moved lines", (1..=1, 1, "a"), (7..=7, 1, "a")),
        ("same lines", (1..=1, 1, "a"), (1..=1, 1, "b")),
        (
            "untracked file",
            (1..=u32::MAX, 1, "a"),
            (1..=u32::MAX, 1, "a\nb"),
        ),
        ("undone edit", (1..=1, 1, "a"), (1..=1, 2, "a")),
    ] {
        let result = analyze_edit(&before, &after);
        assert!(result.is_err(), "{name}: {result:?}");
    }
}

#[test]
fn accepts_sources_left_alone_during_the_coverage_run() {
    let state = (1..=1, 1, "a");
    assert_eq!(
        analyze_edit(&state, &state).unwrap(),
        "Every measured line changed since the merge base with main is covered.\n"
    );
}

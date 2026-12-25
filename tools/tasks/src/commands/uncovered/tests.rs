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
        uncovered_lines(&changed, &report),
        "src/a.rs:3 - src/a.rs:5\nsrc/a.rs:9\n"
    );
}

#[test]
fn lists_nothing_when_every_measured_line_is_covered() {
    let changed = changed(&[("src/a.rs", &[1..=2])]);
    let report = report("src/a.rs", &[(1, 3), (4, 0)]);
    assert_eq!(uncovered_lines(&changed, &report), "");
}

#[test]
fn skips_changed_files_missing_from_the_report() {
    let changed = changed(&[("src/a.rs", &[1..=1]), ("src/b.rs", &[1..=1])]);
    let report = report("src/a.rs", &[(1, 1)]);
    assert_eq!(uncovered_lines(&changed, &report), "");
}

#[test]
fn measures_code_behind_optional_features() {
    let command = coverage_command(Path::new("scratch"), Path::new("scratch/lcov.info"));
    assert!(command.get_args().any(|arg| arg == "--all-features"));
}

#[test]
fn keeps_the_data_of_a_run_in_its_own_directory() {
    let command = coverage_command(Path::new("scratch"), Path::new("scratch/lcov.info"));
    let target_dir = command
        .get_envs()
        .find(|(key, _)| *key == "CARGO_LLVM_COV_TARGET_DIR");
    assert_eq!(target_dir.unwrap().1.unwrap(), "scratch");
    let args: Vec<_> = command.get_args().collect();
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--output-path", "scratch/lcov.info"])
    );
}

#[test]
fn creates_a_new_directory_in_target_for_each_run() {
    let target = env::current_dir().unwrap().join("target");
    let first = ScratchDir::new().unwrap();
    let second = ScratchDir::new().unwrap();
    assert!(first.path().starts_with(&target));
    assert_ne!(first.path(), second.path());

    let path = first.path().to_owned();
    assert!(path.is_dir());
    drop(first);
    assert!(!path.exists());
}

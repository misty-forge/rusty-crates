#![expect(
    clippy::single_range_in_vec_init,
    reason = "a file can have a single changed range"
)]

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

#[test]
fn accepts_files_replaced_by_symlinks() {
    let diff = "\
--- a/src/a.rs
+++ /dev/null
@@ -1 +0,0 @@
-old
--- /dev/null
+++ b/src/a.rs
@@ -0,0 +1 @@
+b.rs
\\ No newline at end of file
";
    assert_eq!(
        parse(diff).unwrap(),
        ChangedLines::from([("src/a.rs".to_owned(), vec![1..=1])])
    );
}

#[test]
fn asks_git_to_compare_binary_looking_sources() {
    assert!(diff_args("main").contains(&"--text"));
}

#[test]
fn notices_files_modified_after_the_start() {
    let now = SystemTime::now();
    let day = std::time::Duration::from_secs(24 * 60 * 60);
    assert!(modified_since(SystemTime::UNIX_EPOCH).unwrap());
    assert!(!modified_since(now + day).unwrap());
}

#[test]
fn leaves_out_benchmarks_and_contributor_tools() {
    let args = diff_args("main");
    let separator = args.iter().position(|&arg| arg == "--").unwrap();
    assert_eq!(
        args[separator + 1..],
        ["*.rs", ":(exclude)benchmarks/", ":(exclude)tools/"]
    );
}

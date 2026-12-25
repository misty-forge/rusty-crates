use super::*;

fn resolve(path: &str) -> Option<PathBuf> {
    path.strip_prefix("/repo/").map(PathBuf::from)
}

#[test]
fn collects_hits_by_source() {
    let report = "\
SF:/repo/a.rs
FN:1,a
DA:1,2
DA:2,0,checksum
end_of_record
SF:/other/b.rs
DA:1,0
end_of_record
SF:/repo/a.rs
DA:1,0
DA:2,1
DA:3,0
end_of_record
";
    assert_eq!(
        parse(report, resolve).unwrap(),
        Report::from([("a.rs".into(), BTreeMap::from([(1, 2), (2, 1), (3, 0)]))])
    );
}

#[test]
fn rejects_malformed_line_records() {
    assert!(parse("SF:/repo/a.rs\nDA:1\n", resolve).is_err());
}

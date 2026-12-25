//! Reads line coverage from an LCOV report.

use std::{collections::BTreeMap, error::Error, path::PathBuf};

/// Hit counts of the measured lines by source path.
pub(super) type Report = BTreeMap<PathBuf, BTreeMap<u32, u64>>;

/// Parses a report, naming each source with `resolve` and skipping those it returns `None` for.
pub(super) fn parse(
    report: &str,
    resolve: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Report, Box<dyn Error>> {
    let mut files = Report::new();
    let mut source = None;
    for line in report.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            source = resolve(path);
            if let Some(source) = &source {
                files.entry(source.clone()).or_default();
            }
        } else if let Some(record) = line.strip_prefix("DA:") {
            let (line, count) =
                parse_line(record).ok_or_else(|| format!("unexpected LCOV record {line:?}"))?;
            if let Some(hits) = source.as_ref().and_then(|source| files.get_mut(source)) {
                let hits = hits.entry(line).or_default();
                *hits = count.max(*hits);
            }
        }
    }
    Ok(files)
}

fn parse_line(record: &str) -> Option<(u32, u64)> {
    // A checksum can follow the hit count.
    let mut fields = record.split(',');
    Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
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
}

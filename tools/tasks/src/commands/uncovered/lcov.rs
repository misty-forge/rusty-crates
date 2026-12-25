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
    let mut hits: Option<&mut BTreeMap<u32, u64>> = None;
    for line in report.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            hits = resolve(path).map(|source| files.entry(source).or_default());
        } else if let Some(record) = line.strip_prefix("DA:") {
            let (line, count) =
                parse_line(record).ok_or_else(|| format!("unexpected LCOV record {line:?}"))?;
            if let Some(hits) = &mut hits {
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
mod tests;

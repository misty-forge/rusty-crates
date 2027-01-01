//! Parsing and replacement of version markers.

use std::ops::Range;

use semver::Version;

const CURRENT: &str = "<!-- version:current -->";
const NEXT: &str = "<!-- version:next -->";
const CLOSE: &str = "<!-- /version -->";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Follows every release.
    Current,
    /// Becomes the version of the next release.
    Next,
}

/// A version between an opening and a closing marker.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) kind: Kind,
    pub(crate) version: Version,
    /// The line of the opening marker, counted from 1.
    pub(crate) line: usize,
    /// The position of the span in the text, including its markers.
    range: Range<usize>,
}

/// Finds the version spans of a text. Fails if a comment looks like a version marker but doesn't form a valid span.
pub(crate) fn parse(text: &str) -> Result<Vec<Span>, String> {
    let mut spans = Vec::new();
    let mut open: Option<(Kind, Range<usize>)> = None;
    let mut position = 0;
    while let Some(offset) = text[position..].find("<!--") {
        let start = position + offset;
        let end = text[start..]
            .find("-->")
            .map_or(text.len(), |length| start + length + "-->".len());
        position = end;
        let comment = &text[start..end];
        let line = line_at(text, start);
        let kind = match comment {
            CURRENT => Kind::Current,
            NEXT => Kind::Next,
            CLOSE => {
                let (kind, marker) = open
                    .take()
                    .ok_or_else(|| format!("line {line}: {CLOSE} has no opening marker"))?;
                let value = &text[marker.end..start];
                let line = line_at(text, marker.start);
                let version = Version::parse(value)
                    .map_err(|error| format!("line {line}: invalid version {value:?}: {error}"))?;
                spans.push(Span {
                    kind,
                    version,
                    line,
                    range: marker.start..end,
                });
                continue;
            }
            _ if resembles_marker(comment) => {
                return Err(format!("line {line}: malformed version marker {comment:?}"));
            }
            _ => continue,
        };
        if open.replace((kind, start..end)).is_some() {
            return Err(format!(
                "line {line}: {comment} is inside another version span"
            ));
        }
    }
    if let Some((_, marker)) = open {
        let line = line_at(text, marker.start);
        return Err(format!("line {line}: version marker has no {CLOSE}"));
    }
    Ok(spans)
}

/// Sets every span to the version. Keeps the markers of the current version and removes those of the next one.
pub(crate) fn resolve(text: &str, version: &Version) -> Result<String, String> {
    let mut resolved = String::with_capacity(text.len());
    let mut position = 0;
    for Span { kind, range, .. } in parse(text)? {
        resolved.push_str(&text[position..range.start]);
        resolved.push_str(&match kind {
            Kind::Current => format!("{CURRENT}{version}{CLOSE}"),
            Kind::Next => version.to_string(),
        });
        position = range.end;
    }
    resolved.push_str(&text[position..]);
    Ok(resolved)
}

/// Whether a comment is probably a misspelled marker, such as one with different spacing or letter case.
fn resembles_marker(comment: &str) -> bool {
    let content: String = comment
        .trim_start_matches("<!--")
        .chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    content.starts_with("version:") || content.starts_with("/version")
}

fn line_at(text: &str, position: usize) -> usize {
    text[..position].matches('\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn resolves_each_kind_of_marker() {
        let text = "é 0.1.3\n<!-- version:current -->0.1.3<!-- /version -->, <!-- note -->\n\
                    <ins>a <!-- version:next -->0.1.4<!-- /version --></ins> 0.1.4\n";
        assert_eq!(
            resolve(text, &version("0.2.0")).unwrap(),
            "é 0.1.3\n<!-- version:current -->0.2.0<!-- /version -->, <!-- note -->\n\
             <ins>a 0.2.0</ins> 0.1.4\n"
        );
    }

    #[test]
    fn resolving_again_changes_nothing() {
        let text = "<!-- version:current -->1.0.0<!-- /version --> <!-- version:next -->1.0.1<!-- /version -->";
        let once = resolve(text, &version("1.1.0")).unwrap();
        assert_eq!(resolve(&once, &version("1.1.0")).unwrap(), once);
    }

    #[test]
    fn reports_the_line_and_version_of_spans() {
        let spans = parse("\n\n<!-- version:next -->1.2.3-rc.1<!-- /version -->").unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].kind, Kind::Next);
        assert_eq!(spans[0].line, 3);
        assert_eq!(spans[0].version, version("1.2.3-rc.1"));
    }

    #[test]
    fn rejects_malformed_markers() {
        for (text, expected) in [
            ("<!-- version:next -->0.1.4", "has no <!-- /version -->"),
            ("0.1.4<!-- /version -->", "has no opening marker"),
            (
                "<!-- version:next --><!-- version:current -->0.1.4<!-- /version --><!-- /version -->",
                "inside another version span",
            ),
            (
                "<!-- version:next -->unreleased<!-- /version -->",
                "invalid version \"unreleased\"",
            ),
            (
                "<!-- version:next --> 0.1.4 <!-- /version -->",
                "invalid version",
            ),
            (
                "<!-- version:latest -->0.1.4<!-- /version -->",
                "malformed version marker",
            ),
            (
                "<!--version:next-->0.1.4<!-- /version -->",
                "malformed version marker",
            ),
            (
                "<!-- Version: next -->0.1.4<!-- /version -->",
                "malformed version marker",
            ),
            (
                "<!-- version:next 0.1.4<!-- /version -->",
                "malformed version marker",
            ),
            ("<!-- version:next", "malformed version marker"),
            (
                "<!-- version:next -->0.1.4<!-- / version -->",
                "malformed version marker",
            ),
        ] {
            let error = parse(&format!("\n{text}")).unwrap_err();
            assert!(error.contains(expected), "{text}: {error}");
            assert!(error.starts_with("line 2: "), "{text}: {error}");
        }
    }

    #[test]
    fn ignores_other_comments() {
        assert_eq!(
            parse("<!-- versions of the crate --> <!-- unterminated"),
            Ok(Vec::new())
        );
    }
}

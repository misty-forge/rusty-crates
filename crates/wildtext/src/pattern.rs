use std::fmt;
use std::mem::take;

use memchr::memmem;

use crate::utf8::utf8_char_width;

/// A wildcard pattern for matching text strings.
///
/// Patterns are created from strings containing wildcard characters:
/// - `*` matches zero or more characters
/// - `?` matches exactly one UTF-8 character
/// - `\` escapes the next character (or is literal if at end of pattern)
///
/// # Examples
///
/// ```
/// use wildtext::Pattern;
///
/// let pattern = Pattern::new("*.txt");
/// assert!(pattern.matches("readme.txt"));
/// assert!(!pattern.matches("readme.md"));
///
/// let pattern = Pattern::new("test?.log");
/// assert!(pattern.matches("test1.log"));
/// assert!(!pattern.matches("test.log"));
/// ```
///
/// - Patterns can be displayed back to strings with proper escaping via the `Display` trait
#[derive(Debug, PartialEq, Clone, Default)]
pub struct Pattern {
    segments: Vec<Segment>,
    /// The index of the last segment with a star, if any.
    last_star: Option<usize>,
    /// The number of characters that the segments after the last star match,
    /// including the text of the last star's own segment.
    tail_width: usize,
}

impl Pattern {
    /// Creates a new pattern from a string.
    ///
    /// This function is infallible; all input strings are valid patterns.
    /// A trailing backslash without a following character is treated as a literal backslash.
    ///
    /// # Examples
    ///
    /// ```
    /// use wildtext::Pattern;
    ///
    /// let pattern = Pattern::new("hello*");
    /// assert!(pattern.matches("hello world"));
    ///
    /// // Escaped wildcards
    /// let pattern = Pattern::new(r"file\*.txt");
    /// assert!(pattern.matches("file*.txt"));
    /// assert!(!pattern.matches("file123.txt"));
    ///
    /// // Trailing backslash is literal
    /// let pattern = Pattern::new(r"path\");
    /// assert!(pattern.matches(r"path\"));
    /// ```
    pub fn new(raw: impl AsRef<str>) -> Self {
        Compiler::new().compile(raw.as_ref())
    }

    #[inline]
    /// Tests whether the pattern matches the given text.
    ///
    /// Returns `true` if the entire text matches the pattern, `false` otherwise.
    ///
    /// # Examples
    ///
    /// ```
    /// use wildtext::Pattern;
    ///
    /// let pattern = Pattern::new("*.rs");
    /// assert!(pattern.matches("main.rs"));
    /// assert!(pattern.matches("lib.rs"));
    /// assert!(!pattern.matches("main.txt"));
    ///
    /// // UTF-8 character matching
    /// let pattern = Pattern::new("??");
    /// assert!(pattern.matches("ab"));
    /// assert!(pattern.matches("🦀🎉"));
    /// assert!(!pattern.matches("a"));
    ///
    /// // Complex patterns with backtracking
    /// let pattern = Pattern::new("*test*");
    /// assert!(pattern.matches("this is a test case"));
    /// assert!(pattern.matches("test"));
    /// assert!(!pattern.matches("no match here"));
    /// ```
    pub fn matches(&self, text: &str) -> bool {
        // Most texts are decided before the first star, so that part stays inline.
        let mut segments = self.segments.as_slice();
        let mut text = text;
        while let Some((segment, rest)) = segments.split_first() {
            let Some(skipped) = skip_chars(text, segment.wild.min) else {
                return false;
            };
            if segment.wild.many {
                // Only the last segment can have no text, so the star matches all the rest.
                return segment.text.is_empty() || self.match_from_star(segments, text);
            }
            let Some(suffix) = strip_text(skipped, &segment.text) else {
                return false;
            };
            text = suffix;
            segments = rest;
        }
        text.is_empty()
    }

    /// Matches the segments from the first star to the end against the whole text.
    fn match_from_star(&self, segments: &[Segment], text: &str) -> bool {
        let first_star = self.segments.len() - segments.len();
        let last_star = self.last_star.unwrap_or(first_star);
        let head = &self.segments[first_star..last_star];
        let star = &self.segments[last_star];
        let tail = &self.segments[last_star + 1..];

        // An earlier star can only move the start of the last star farther right,
        // so the leftmost match of the head leaves the most text for the tail.
        let Some(text) = match_head(head, text).and_then(|text| skip_chars(text, star.wild.min))
        else {
            return false;
        };

        // Nothing follows the last star, so it matches the rest of the text.
        if self.tail_width == 0 {
            return true;
        }

        // The text after the last star contains no stars, so it matches a fixed number
        // of characters and can only match at the end of the text.
        let Some(start) = last_chars_start(text, self.tail_width) else {
            return false;
        };
        text[start..]
            .strip_prefix(star.text.as_str())
            .and_then(|text| match_fixed(tail, text))
            == Some("")
    }
}

/// Matches segments that may contain stars, choosing the leftmost match for each star
/// and retrying only the most recent one, and returns the text after the match.
fn match_head<'text>(segments: &[Segment], mut text: &'text str) -> Option<&'text str> {
    let mut segments = segments;
    let mut retry: Option<StarMatch<'_, '_>> = None;

    loop {
        while let Some((segment, rest)) = segments.split_first() {
            text = skip_chars(text, segment.wild.min)?;

            if segment.wild.many {
                // An earlier star can only move this search farther right.
                // Once this star is reached, only its own retries matter.
                let mut star = StarMatch {
                    needle: &segment.text,
                    rest,
                    remaining: text,
                };
                text = star.next_suffix()?;
                retry = Some(star);
            } else if let Some(suffix) = text.strip_prefix(segment.text.as_str()) {
                text = suffix;
            } else {
                break;
            }
            segments = rest;
        }

        if segments.is_empty() {
            return Some(text);
        }
        let star = retry.as_mut()?;
        text = star.next_suffix()?;
        segments = star.rest;
    }
}

/// Matches segments without stars at the start of the text and returns the text after them.
fn match_fixed<'text>(segments: &[Segment], mut text: &'text str) -> Option<&'text str> {
    for segment in segments {
        text = strip_text(skip_chars(text, segment.wild.min)?, &segment.text)?;
    }
    Some(text)
}

/// Returns the text after the literal at its start.
#[inline]
fn strip_text<'text>(text: &'text str, literal: &str) -> Option<&'text str> {
    // Nothing to compare, so skip the call to `memcmp`.
    if literal.is_empty() {
        return Some(text);
    }
    text.strip_prefix(literal)
}

/// Skips `count` characters at the start of the text.
#[inline]
fn skip_chars(mut text: &str, count: usize) -> Option<&str> {
    for _ in 0..count {
        let &b = text.as_bytes().first()?;
        text = &text[utf8_char_width(b)..];
    }
    Some(text)
}

/// Returns the byte offset of the last `count` characters of the text.
fn last_chars_start(text: &str, count: usize) -> Option<usize> {
    match count.checked_sub(1) {
        None => Some(text.len()),
        Some(n) => text.char_indices().nth_back(n).map(|(i, _)| i),
    }
}

struct StarMatch<'pattern, 'text> {
    needle: &'pattern str,
    rest: &'pattern [Segment],
    remaining: &'text str,
}

impl<'text> StarMatch<'_, 'text> {
    fn next_suffix(&mut self) -> Option<&'text str> {
        let start = memmem::find(self.remaining.as_bytes(), self.needle.as_bytes())?;
        let matched = &self.remaining[start..];
        // The next occurrence can start inside this one.
        self.remaining = &matched[utf8_char_width(matched.as_bytes()[0])..];
        Some(&matched[self.needle.len()..])
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for segment in &self.segments {
            for _ in 0..segment.wild.min {
                write!(f, "?")?;
            }

            if segment.wild.many {
                write!(f, "*")?;
            }

            for ch in segment.text.chars() {
                match ch {
                    '*' | '?' | '\\' => write!(f, "\\{}", ch)?,
                    _ => write!(f, "{}", ch)?,
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Clone, Default)]
struct Segment {
    wild: WildSpec,
    text: String,
}

#[derive(Debug, PartialEq, Clone, Copy, Default)]
struct WildSpec {
    many: bool,
    min: usize,
}

#[derive(Default)]
struct Compiler {
    segments: Vec<Segment>,
    next: Segment,
}

impl Compiler {
    fn new() -> Self {
        Self::default()
    }

    fn flush(&mut self) {
        if !self.next.text.is_empty() {
            self.segments.push(take(&mut self.next));
        }
    }

    fn compile(mut self, raw: &str) -> Pattern {
        let mut chars = raw.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '*' => {
                    self.flush();
                    self.next.wild.many = true;
                }
                '?' => {
                    self.flush();
                    self.next.wild.min += 1;
                }
                '\\' => {
                    if let Some(escaped) = chars.next() {
                        self.next.text.push(escaped);
                    } else {
                        self.next.text.push('\\');
                    }
                }
                _ => {
                    self.next.text.push(ch);
                }
            }
        }

        self.flush();

        if self.next.wild.many || self.next.wild.min > 0 || self.segments.is_empty() {
            self.segments.push(self.next);
        }

        let last_star = self.segments.iter().rposition(|segment| segment.wild.many);
        let tail_width = last_star.map_or(0, |index| {
            self.segments[index].text.chars().count()
                + self.segments[index + 1..]
                    .iter()
                    .map(|segment| segment.wild.min + segment.text.chars().count())
                    .sum::<usize>()
        });

        Pattern {
            segments: self.segments,
            last_star,
            tail_width,
        }
    }
}

#[cfg(test)]
mod tests;

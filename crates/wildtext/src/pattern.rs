use std::fmt;
use std::ops::Range;

use memchr::{arch::all::is_equal, memmem};

use crate::utf8::{is_utf8_continuation, utf8_char_width};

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
    /// The text of all segments, one after another, without escapes.
    literals: String,
    /// The length of the literal before the first wildcard, which comes first in `literals`.
    prefix_len: usize,
    /// The first wildcard and everything after it.
    segments: Vec<Segment>,
    /// The index of the last segment with a star, if any.
    last_star: Option<usize>,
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
        Compiler::compile(raw.as_ref())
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
        let text = text.as_bytes();
        // Most texts are decided by the prefix, so comparing a short one stays inline.
        // A long one is compared elsewhere, since having a call to `memcmp` here
        // would make all matches save registers.
        match self.prefix_len {
            0 => self.match_segments(text),
            1..=SHORT_LITERAL => {
                // Most texts that don't match differ in the first byte already.
                let (Some((first, prefix)), Some((byte, text))) =
                    (self.prefix().split_first(), text.split_first())
                else {
                    return false;
                };
                byte == first
                    && strip_literal(text, prefix).is_some_and(|text| self.match_segments(text))
            }
            _ => self.match_long_prefix(text),
        }
    }

    /// Matches a pattern whose prefix is a long literal.
    #[inline(never)]
    fn match_long_prefix(&self, text: &[u8]) -> bool {
        strip_literal(text, self.prefix()).is_some_and(|text| self.match_segments(text))
    }

    /// Matches everything after the prefix against the whole text.
    #[inline]
    fn match_segments(&self, text: &[u8]) -> bool {
        match self.segments.as_slice() {
            [] => text.is_empty(),
            [first, ..] if first.wild == WildSpec::STAR => {
                first.literal.is_empty() || self.match_from_star(&self.segments, text)
            }
            segments => self.match_from_question::<false>(segments, text),
        }
    }

    /// Matches the segments up to the end of the pattern against the whole text.
    ///
    /// Without `LONG`, leaves the rest to the other variant when it comes to a long literal,
    /// for the same reason as with the prefix.
    #[inline(never)]
    fn match_from_question<const LONG: bool>(
        &self,
        mut segments: &[Segment],
        mut text: &[u8],
    ) -> bool {
        while let Some((segment, rest)) = segments.split_first() {
            let Some(skipped) = skip_chars(text, segment.wild.min) else {
                return false;
            };
            if segment.wild.many {
                // Only the last segment can have no text, so the star matches all the rest.
                return segment.literal.is_empty() || self.match_from_star(segments, text);
            }
            let literal = self.literal(segment);
            // Switching to the long path repeats the UTF-8 skip, so comparing a few
            // more bytes inline pays off here than at the prefix.
            const INLINE_LIMIT: usize = 32;
            if !LONG && literal.len() > INLINE_LIMIT {
                return self.match_from_question::<true>(segments, text);
            }
            let Some((start, suffix)) = skipped.split_at_checked(literal.len()) else {
                return false;
            };
            let matches = if LONG {
                equal(start, literal)
            } else {
                is_equal(start, literal)
            };
            if !matches {
                return false;
            }
            text = suffix;
            segments = rest;
        }
        text.is_empty()
    }

    /// Returns the text before the first wildcard.
    #[inline]
    fn prefix(&self) -> &[u8] {
        &self.literals.as_bytes()[..self.prefix_len]
    }

    /// Returns the text that the segment matches after its wildcards.
    #[inline]
    fn literal(&self, segment: &Segment) -> &[u8] {
        &self.literals.as_bytes()[segment.literal.clone()]
    }

    /// Matches the segments from the first star to the end against the whole text.
    #[inline(never)]
    fn match_from_star(&self, segments: &[Segment], text: &[u8]) -> bool {
        let first_star = self.segments.len() - segments.len();
        let last_star = self.last_star.unwrap_or(first_star);
        let head = &self.segments[first_star..last_star];
        let star = &self.segments[last_star];
        let tail = &self.segments[last_star + 1..];

        // An earlier star can only move the start of the last star farther right,
        // so the leftmost match of the head leaves the most text for the tail.
        let Some(text) = self
            .match_head(head, text)
            .and_then(|text| skip_chars(text, star.wild.min))
        else {
            return false;
        };

        // The text after the last star contains no stars, so it can only match at the end.
        self.match_end(tail, text)
            .and_then(|text| strip_literal_end(text, self.literal(star)))
            .is_some()
    }

    /// Matches segments that may contain stars, choosing the leftmost match for each star
    /// and retrying only the most recent one, and returns the text after the match.
    fn match_head<'pattern, 'text>(
        &'pattern self,
        mut segments: &'pattern [Segment],
        mut text: &'text [u8],
    ) -> Option<&'text [u8]> {
        let mut retry: Option<StarMatch<'_, '_>> = None;

        loop {
            while let Some((segment, rest)) = segments.split_first() {
                text = skip_chars(text, segment.wild.min)?;

                if segment.wild.many {
                    // An earlier star can only move this search farther right.
                    // Once this star is reached, only its own retries matter.
                    let mut star = StarMatch {
                        needle: self.literal(segment),
                        rest,
                        remaining: text,
                    };
                    text = star.next_suffix()?;
                    retry = Some(star);
                } else if let Some(suffix) = strip_literal(text, self.literal(segment)) {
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

    /// Matches segments without stars at the end of the text and returns the text before them.
    fn match_end<'text>(&self, segments: &[Segment], mut text: &'text [u8]) -> Option<&'text [u8]> {
        for segment in segments.iter().rev() {
            text = strip_literal_end(text, self.literal(segment))?;
            text = skip_last_chars(text, segment.wild.min)?;
        }
        Some(text)
    }
}

// The functions below take UTF-8 text as bytes. They only ever split it between characters,
// which slicing a `str` would check again each time.

/// The length of the longest literal that is compared without calling `memcmp`.
const SHORT_LITERAL: usize = 16;

/// Returns the text after the literal at its start.
#[inline]
fn strip_literal<'text>(text: &'text [u8], literal: &[u8]) -> Option<&'text [u8]> {
    let (start, rest) = text.split_at_checked(literal.len())?;
    equal(start, literal).then_some(rest)
}

/// Returns the text before the literal at its end.
#[inline]
fn strip_literal_end<'text>(text: &'text [u8], literal: &[u8]) -> Option<&'text [u8]> {
    let (rest, end) = text.split_at_checked(text.len().checked_sub(literal.len())?)?;
    equal(end, literal).then_some(rest)
}

/// Compares two slices of the same length, without calling `memcmp` if they are short.
///
/// Most literals are short, and the call takes longer than comparing them.
#[inline]
fn equal(a: &[u8], b: &[u8]) -> bool {
    if b.len() <= SHORT_LITERAL {
        is_equal(a, b)
    } else {
        a == b
    }
}

/// Skips `count` characters at the start of the text.
#[inline]
fn skip_chars(mut text: &[u8], count: usize) -> Option<&[u8]> {
    for _ in 0..count {
        let &b = text.first()?;
        text = &text[utf8_char_width(b)..];
    }
    Some(text)
}

/// Skips `count` characters at the end of the text.
fn skip_last_chars(mut text: &[u8], count: usize) -> Option<&[u8]> {
    for _ in 0..count {
        let start = text.iter().rposition(|&b| !is_utf8_continuation(b))?;
        text = &text[..start];
    }
    Some(text)
}

struct StarMatch<'pattern, 'text> {
    needle: &'pattern [u8],
    rest: &'pattern [Segment],
    remaining: &'text [u8],
}

impl<'text> StarMatch<'_, 'text> {
    fn next_suffix(&mut self) -> Option<&'text [u8]> {
        let start = memmem::find(self.remaining, self.needle)?;
        let matched = &self.remaining[start..];
        // The next occurrence can start inside this one.
        self.remaining = &matched[utf8_char_width(matched[0])..];
        Some(&matched[self.needle.len()..])
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_literal(f, &self.literals[..self.prefix_len])?;
        for segment in &self.segments {
            for _ in 0..segment.wild.min {
                write!(f, "?")?;
            }

            if segment.wild.many {
                write!(f, "*")?;
            }

            write_literal(f, &self.literals[segment.literal.clone()])?;
        }
        Ok(())
    }
}

fn write_literal(f: &mut fmt::Formatter<'_>, literal: &str) -> fmt::Result {
    for ch in literal.chars() {
        match ch {
            '*' | '?' | '\\' => write!(f, "\\{}", ch)?,
            _ => write!(f, "{}", ch)?,
        }
    }
    Ok(())
}

/// Wildcards followed by a literal, which only the last segment can lack.
#[derive(Debug, PartialEq, Clone, Default)]
struct Segment {
    wild: WildSpec,
    /// The position of the literal in [`Pattern::literals`].
    literal: Range<usize>,
}

#[derive(Debug, PartialEq, Clone, Copy, Default)]
struct WildSpec {
    many: bool,
    min: usize,
}

impl WildSpec {
    /// A star without question marks.
    const STAR: Self = Self { many: true, min: 0 };
}

struct Compiler {
    literals: String,
    prefix_len: usize,
    segments: Vec<Segment>,
    /// The wildcards of the segment being read.
    wild: WildSpec,
    /// The start of the literal of the segment being read.
    start: usize,
}

impl Compiler {
    fn compile(raw: &str) -> Pattern {
        // A single literal byte followed by a star needs exactly one segment.
        // The final ASCII star guarantees that the first byte is a whole character.
        if matches!(raw.as_bytes(), [first, b'*'] if !matches!(first, b'*' | b'?' | b'\\')) {
            return Pattern {
                literals: raw[..1].to_owned(),
                prefix_len: 1,
                segments: vec![Segment {
                    wild: WildSpec::STAR,
                    literal: 1..1,
                }],
                last_star: Some(0),
            };
        }
        let mut compiler = Self {
            literals: String::new(),
            prefix_len: 0,
            segments: Vec::new(),
            wild: WildSpec::default(),
            start: 0,
        };
        compiler.read(raw);
        compiler.finish()
    }

    fn read(&mut self, raw: &str) {
        let bytes = raw.as_bytes();
        // The start of the text that isn't in `literals` yet.
        let mut pending = 0;
        let mut index = 0;
        while let Some(&byte) = bytes.get(index) {
            if !matches!(byte, b'*' | b'?' | b'\\') {
                index += 1;
                continue;
            }
            self.append(&raw[pending..index], raw.len());
            pending = index + 1;
            match byte {
                b'*' => {
                    self.flush();
                    self.wild.many = true;
                }
                b'?' => {
                    self.flush();
                    self.wild.min += 1;
                }
                _ if pending == bytes.len() => pending = index,
                _ => index += 1,
            }
            index += 1;
        }
        self.append(&raw[pending..], raw.len());
    }

    /// Adds text to the current literal. All literals together can't be longer than the pattern,
    /// so reserving `pattern_len` bytes for the first text is enough for all of them.
    /// Without any text, as in `*`, nothing is allocated.
    fn append(&mut self, text: &str, pattern_len: usize) {
        if text.is_empty() {
            return;
        }
        if self.literals.is_empty() {
            self.literals.reserve_exact(pattern_len);
        }
        self.literals.push_str(text);
    }

    /// Completes the current segment if it has a literal.
    fn flush(&mut self) {
        if self.literals.len() > self.start {
            self.push();
        }
    }

    /// Adds the segment being read, or the prefix if no wildcard has been read yet.
    fn push(&mut self) {
        let end = self.literals.len();
        if self.wild == WildSpec::default() {
            self.prefix_len = end;
        } else {
            self.segments.push(Segment {
                wild: self.wild,
                literal: self.start..end,
            });
        }
        self.wild = WildSpec::default();
        self.start = end;
    }

    fn finish(mut self) -> Pattern {
        self.push();
        let last_star = self.segments.iter().rposition(|segment| segment.wild.many);

        Pattern {
            literals: self.literals,
            segments: self.segments,
            prefix_len: self.prefix_len,
            last_star,
        }
    }
}

#[cfg(test)]
mod tests;

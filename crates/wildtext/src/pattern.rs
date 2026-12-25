use std::fmt;
use std::ops::Range;

use memchr::{memchr3_iter, memmem};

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
    segments: Vec<Segment>,
    /// The first byte of every text that matches, if the pattern starts with a literal.
    first_byte: Option<u8>,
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
        // These checks stay inline, since they decide most texts that don't match
        // and patterns that match everything.
        if let Some(first) = self.first_byte {
            return text.first() == Some(&first)
                && self.match_from_start::<false>(&self.segments, text);
        }
        match self.segments.as_slice() {
            [first, ..] if first.wild == WildSpec::STAR => {
                first.literal.is_empty() || self.match_from_star(&self.segments, text)
            }
            segments => self.match_from_start::<false>(segments, text),
        }
    }

    /// Matches the segments up to the end of the pattern against the whole text.
    ///
    /// Without `LONG`, leaves the rest to the other variant when it comes to a long literal.
    /// Otherwise the call that compares it would make all matches save registers.
    #[inline(never)]
    fn match_from_start<const LONG: bool>(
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
            if !LONG && literal.len() > SHORT_LITERAL {
                return self.match_from_start::<true>(segments, text);
            }
            let Some(suffix) = strip_literal(skipped, literal) else {
                return false;
            };
            text = suffix;
            segments = rest;
        }
        text.is_empty()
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
            .is_some_and(|text| text.ends_with(self.literal(star)))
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
            text = text.strip_suffix(self.literal(segment))?;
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

/// Compares two slices of the same length, without calling `memcmp` if they are short.
///
/// Most literals are short, and the call takes longer than comparing them.
#[inline]
fn equal(a: &[u8], b: &[u8]) -> bool {
    match b.len() {
        0 => true,
        1 => a[0] == b[0],
        2..4 => equal_ends::<2>(a, b),
        4..8 => equal_ends::<4>(a, b),
        8..=SHORT_LITERAL => equal_ends::<8>(a, b),
        _ => a == b,
    }
}

/// Compares the first and the last `N` bytes, which overlap or meet
/// if the slices have at most `2 * N` bytes and so cover all of them.
#[inline]
fn equal_ends<const N: usize>(a: &[u8], b: &[u8]) -> bool {
    a.first_chunk::<N>() == b.first_chunk() && a.last_chunk::<N>() == b.last_chunk()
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
        for segment in &self.segments {
            for _ in 0..segment.wild.min {
                write!(f, "?")?;
            }

            if segment.wild.many {
                write!(f, "*")?;
            }

            for ch in self.literals[segment.literal.clone()].chars() {
                match ch {
                    '*' | '?' | '\\' => write!(f, "\\{}", ch)?,
                    _ => write!(f, "{}", ch)?,
                }
            }
        }
        Ok(())
    }
}

/// Wildcards followed by a literal, either of which can be missing.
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
    segments: Vec<Segment>,
    /// The wildcards of the segment being read.
    wild: WildSpec,
    /// The start of the literal of the segment being read.
    start: usize,
}

impl Compiler {
    fn compile(raw: &str) -> Pattern {
        let mut compiler = Self {
            literals: String::new(),
            segments: Vec::new(),
            wild: WildSpec::default(),
            start: 0,
        };
        compiler.read(raw);
        compiler.finish()
    }

    fn read(&mut self, raw: &str) {
        // The start of the text that isn't in `literals` yet.
        let mut pending = 0;
        let mut specials = memchr3_iter(b'*', b'?', b'\\', raw.as_bytes());
        while let Some(index) = specials.next() {
            self.append(&raw[pending..index], raw.len());
            pending = index + 1;
            match raw.as_bytes()[index] {
                b'*' => {
                    self.flush();
                    self.wild.many = true;
                }
                b'?' => {
                    self.flush();
                    self.wild.min += 1;
                }
                _ => match raw.as_bytes().get(pending) {
                    // The escaped character starts the next literal text,
                    // so its own special meaning has to be skipped.
                    Some(b'*' | b'?' | b'\\') => {
                        specials.next();
                    }
                    Some(_) => {}
                    // Nothing follows the backslash, so it stands for itself.
                    None => pending = index,
                },
            }
        }
        self.append(&raw[pending..], raw.len());
    }

    /// Adds text to the current literal. All literals together can't be longer than the pattern,
    /// so reserving `pattern_len` bytes for the first text is enough for all of them.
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

    fn push(&mut self) {
        let end = self.literals.len();
        self.segments.push(Segment {
            wild: self.wild,
            literal: self.start..end,
        });
        self.wild = WildSpec::default();
        self.start = end;
    }

    fn finish(mut self) -> Pattern {
        self.flush();
        if self.wild != WildSpec::default() || self.segments.is_empty() {
            self.push();
        }

        let first_byte = self
            .segments
            .first()
            .filter(|segment| segment.wild == WildSpec::default())
            .and_then(|_| self.literals.bytes().next());
        let last_star = self.segments.iter().rposition(|segment| segment.wild.many);

        Pattern {
            literals: self.literals,
            segments: self.segments,
            first_byte,
            last_star,
        }
    }
}

#[cfg(test)]
mod tests;

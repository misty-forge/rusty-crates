//! The cases from issue #58, shared by the benchmarks:
//! `*`, a run of `a`s and `?b` against a longer run of `a`s, which doesn't match.

pub(crate) struct Case {
    text_len: usize,
    pub(crate) literal_len: usize,
}

impl Case {
    const fn new(text_len: usize, literal_len: usize) -> Self {
        Self {
            text_len,
            literal_len,
        }
    }

    /// Returns the lengths of the literal and the text, such as `1k in 80k`.
    pub(crate) fn name(&self) -> String {
        format!(
            "{} in {}",
            compact(self.literal_len),
            compact(self.text_len)
        )
    }

    pub(crate) fn pattern(&self) -> String {
        format!("*{}?b", "a".repeat(self.literal_len))
    }

    pub(crate) fn text(&self) -> String {
        "a".repeat(self.text_len)
    }
}

/// Formats a length, with whole thousands as in `80k`.
pub(crate) fn compact(len: usize) -> String {
    if len.is_multiple_of(1_000) {
        format!("{}k", len / 1_000)
    } else {
        len.to_string()
    }
}

/// A long literal in a long text.
pub(crate) const TYPICAL: Case = Case::new(80_000, 1_000);

pub(crate) const CASES: &[Case] = &[
    Case::new(20_000, 1_000),
    Case::new(40_000, 1_000),
    TYPICAL,
    Case::new(80_000, 250),
    Case::new(80_000, 500),
    Case::new(80_000, 2_000),
];

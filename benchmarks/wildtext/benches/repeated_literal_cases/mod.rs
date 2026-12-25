//! The cases from issue #58, shared by the benchmarks:
//! `*`, a run of `a`s and `?b` against a longer run of `a`s, which doesn't match.

pub(crate) struct Case {
    pub(crate) text_len: usize,
    pub(crate) literal_len: usize,
}

impl Case {
    const fn new(text_len: usize, literal_len: usize) -> Self {
        Self {
            text_len,
            literal_len,
        }
    }

    pub(crate) fn name(&self) -> String {
        format!("text {}, literal {}", self.text_len, self.literal_len)
    }

    pub(crate) fn pattern(&self) -> String {
        format!("*{}?b", "a".repeat(self.literal_len))
    }

    pub(crate) fn text(&self) -> String {
        "a".repeat(self.text_len)
    }
}

pub(crate) const CASES: &[Case] = &[
    Case::new(20_000, 1_000),
    Case::new(40_000, 1_000),
    Case::new(80_000, 1_000),
    Case::new(80_000, 250),
    Case::new(80_000, 500),
    Case::new(80_000, 2_000),
];

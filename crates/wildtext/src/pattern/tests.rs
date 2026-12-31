use rstest::rstest;

use super::*;

fn pattern(s: &str) -> Pattern {
    Pattern::new(s)
}

/// Returns the wildcards and the literal of each part of the pattern, starting with the prefix, if any.
fn parts(pattern: &Pattern) -> Vec<(WildSpec, &str)> {
    let prefix = &pattern.literals[..pattern.prefix_len];
    let segments = pattern
        .segments
        .iter()
        .map(|segment| (segment.wild, &pattern.literals[segment.literal.clone()]));
    (!prefix.is_empty())
        .then_some((WildSpec::default(), prefix))
        .into_iter()
        .chain(segments)
        .collect()
}

fn matches(pattern: &str, text: &str) -> bool {
    Pattern::new(pattern).matches(text)
}

#[test]
fn test_pattern_parsing_literal() {
    let p = pattern("hello");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "hello");
}

#[test]
fn test_pattern_parsing_single_asterisk() {
    let p = pattern("*");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].0, WildSpec { many: true, min: 0 });
    assert_eq!(p[0].1, "");
}

#[test]
fn test_pattern_parsing_multiple_asterisks() {
    let p = pattern("***");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].0, WildSpec { many: true, min: 0 });
    assert_eq!(p[0].1, "");
}

#[test]
fn test_pattern_parsing_single_question() {
    let p = pattern("?");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 1
        }
    );
    assert_eq!(p[0].1, "");
}

#[test]
fn test_pattern_parsing_multiple_questions() {
    let p = pattern("???");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 3
        }
    );
    assert_eq!(p[0].1, "");
}

#[test]
fn test_pattern_parsing_mixed_wildcards() {
    let p = pattern("?*?");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].0, WildSpec { many: true, min: 2 });
    assert_eq!(p[0].1, "");
}

#[test]
fn test_pattern_parsing_text_with_asterisk() {
    let p = pattern("foo*bar");
    let p = parts(&p);
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo");
    assert_eq!(p[1].0, WildSpec { many: true, min: 0 });
    assert_eq!(p[1].1, "bar");
}

#[test]
fn test_pattern_parsing_text_with_question() {
    let p = pattern("foo?bar");
    let p = parts(&p);
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo");
    assert_eq!(
        p[1].0,
        WildSpec {
            many: false,
            min: 1
        }
    );
    assert_eq!(p[1].1, "bar");
}

#[test]
fn test_pattern_parsing_escaped_asterisk() {
    let p = pattern(r"foo\*bar");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo*bar");
}

#[test]
fn test_pattern_parsing_escaped_question() {
    let p = pattern(r"foo\?bar");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo?bar");
}

#[test]
fn test_pattern_parsing_escaped_backslash() {
    let p = pattern(r"foo\\bar");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, r"foo\bar");
}

#[test]
fn test_pattern_parsing_trailing_backslash() {
    let p = pattern(r"foo\");
    let p = parts(&p);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, r"foo\");
}

#[test]
fn test_pattern_parsing_trailing_backslash_after_wildcard() {
    let p = pattern(r"foo*\");
    let p = parts(&p);
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo");
    assert_eq!(p[1].0, WildSpec { many: true, min: 0 });
    assert_eq!(p[1].1, r"\");
}

#[test]
fn test_trailing_backslash_matches() {
    assert!(matches(r"foo\", r"foo\"));
    assert!(matches(r"*\", r"test\"));
    assert!(matches(r"\", r"\"));
    assert!(!matches(r"foo\", "foo"));
    assert!(!matches(r"\", ""));
}

#[test]
fn test_pattern_parsing_complex() {
    let p = pattern(r"foo*bar??baz\*qux");
    let p = parts(&p);
    assert_eq!(p.len(), 3);
    assert_eq!(
        p[0].0,
        WildSpec {
            many: false,
            min: 0
        }
    );
    assert_eq!(p[0].1, "foo");
    assert_eq!(p[1].0, WildSpec { many: true, min: 0 });
    assert_eq!(p[1].1, "bar");
    assert_eq!(
        p[2].0,
        WildSpec {
            many: false,
            min: 2
        }
    );
    assert_eq!(p[2].1, "baz*qux");
}

#[rstest]
#[case("hello", "hello", true)]
#[case("hello", "world", false)]
#[case("hello", "hell", false)]
#[case("hello", "helloo", false)]
fn test_exact_match(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("*", "")]
#[case("*", "anything")]
#[case("*", "multiple words")]
fn test_asterisk_match_any(#[case] pattern: &str, #[case] text: &str) {
    assert!(matches(pattern, text));
}

#[rstest]
#[case("*world", "world", true)]
#[case("*world", "hello world", true)]
#[case("*world", "xxxworld", true)]
#[case("*world", "world!", false)]
#[case("*world", "wor", false)]
fn test_asterisk_prefix(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("hello*", "hello", true)]
#[case("hello*", "hello world", true)]
#[case("hello*", "helloxxx", true)]
#[case("hello*", "hell", false)]
#[case("hello*", "xhello", false)]
fn test_asterisk_suffix(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("foo*bar", "foobar", true)]
#[case("foo*bar", "fooxbar", true)]
#[case("foo*bar", "fooxxxbar", true)]
#[case("foo*bar", "foo and bar", true)]
#[case("foo*bar", "foobarx", false)]
#[case("foo*bar", "xfoobar", false)]
#[case("foo*bar", "foo", false)]
#[case("foo*bar", "bar", false)]
fn test_asterisk_middle(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("*foo*bar*", "foobar", true)]
#[case("*foo*bar*", "xxxfooxbarxxx", true)]
#[case("*foo*bar*", "foo and bar", true)]
#[case("*foo*bar*", "prefix foo middle bar suffix", true)]
#[case("*foo*bar*", "foo", false)]
#[case("*foo*bar*", "bar", false)]
#[case("*foo*bar*", "barfoo", false)]
fn test_multiple_asterisks(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("?", "a", true)]
#[case("?", "x", true)]
#[case("?", "", false)]
#[case("?", "ab", false)]
fn test_question_mark_single(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("???", "abc", true)]
#[case("???", "xyz", true)]
#[case("???", "ab", false)]
#[case("???", "abcd", false)]
fn test_question_mark_multiple(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("a?c", "abc", true)]
#[case("a?c", "axc", true)]
#[case("a?c", "ac", false)]
#[case("a?c", "abbc", false)]
fn test_question_mark_with_text(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("a*b?c", "abXc", true)]
#[case("a*b?c", "aXbYc", true)]
#[case("a*b?c", "aXXXbYc", true)]
#[case("a*b?c", "abc", false)]
#[case("a*b?c", "abYYc", false)]
fn test_mixed_wildcards(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case(r"\*", "*", true)]
#[case(r"\?", "?", true)]
#[case(r"\\", r"\", true)]
#[case(r"\*", "anything", false)]
#[case(r"\?", "a", false)]
fn test_escaped_special_chars(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("", "", true)]
#[case("", "anything", false)]
fn test_empty_pattern(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("?", "a")]
#[case("?", "ä")]
#[case("?", "世")]
#[case("?", "🔥")]
#[case("???", "abc")]
#[case("???", "äöü")]
#[case("???", "世界語")]
#[case("???", "🔥💧🌊")]
fn test_utf8_question_mark(#[case] pattern: &str, #[case] text: &str) {
    assert!(matches(pattern, text));
}

#[rstest]
#[case("*世界*", "hello世界world")]
#[case("🔥*💧", "🔥test💧")]
#[case("a*ö*z", "aäöüz")]
fn test_utf8_with_asterisk(#[case] pattern: &str, #[case] text: &str) {
    assert!(matches(pattern, text));
}

#[rstest]
#[case("世界", "世界", true)]
#[case("🔥💧🌊", "🔥💧🌊", true)]
#[case("世界", "世", false)]
#[case("🔥", "💧", false)]
fn test_utf8_exact_match(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[test]
fn test_complex_patterns() {
    assert!(matches("*.txt", "file.txt"));
    assert!(matches("*.txt", "path/to/file.txt"));
    assert!(!matches("*.txt", "file.pdf"));

    assert!(matches("test_*.log", "test_debug.log"));
    assert!(matches("test_*.log", "test_error.log"));
    assert!(!matches("test_*.log", "debug.log"));

    assert!(matches("????-??-??", "2024-01-15"));
    assert!(!matches("????-??-??", "2024-1-15"));
}

#[test]
fn test_greedy_matching() {
    assert!(matches("a*a*a", "aaa"));
    assert!(matches("a*a*a", "aXaYa"));
    assert!(matches("a*a*a", "aXXXaYYYa"));
    assert!(matches("a*a", "aa"));
    assert!(matches("a*a", "aXa"));
    assert!(matches("a*a", "aXXXa"));
}

#[test]
fn test_adjacent_text_patterns() {
    assert!(matches("*foo*foo*", "foofoo"));
    assert!(matches("*foo*foo*", "xfooyfoo"));
    assert!(matches("*foo*foo*", "fooXfooYfoo"));
}

#[test]
fn test_pattern_with_only_wildcards() {
    assert!(matches("*?*", "x"));
    assert!(matches("*?*", "anything"));
    assert!(!matches("*?*", ""));

    assert!(matches("?*?", "ab"));
    assert!(matches("?*?", "aXb"));
    assert!(!matches("?*?", "a"));
}

#[test]
fn test_edge_cases() {
    assert!(matches("a", "a"));
    assert!(!matches("a", ""));
    assert!(!matches("", "a"));

    assert!(matches("*a*", "a"));
    assert!(matches("*a*", "ba"));
    assert!(matches("*a*", "ab"));
    assert!(matches("*a*", "bac"));
}

#[test]
fn test_backtracking() {
    assert!(matches("*.*.*", "a.b.c"));
    assert!(matches("*.*", "a.b"));
    assert!(matches("*a*a*a*", "aaaa"));
    assert!(matches("*a*a*a*", "XaYaZa"));
}

#[test]
fn test_backtracking_first_match_fails() {
    assert!(matches("*ab*cd", "ababcd"));
    assert!(matches("*ab*cd", "abXabcd"));
    assert!(matches("*foo*bar", "foofoofoobar"));
    assert!(matches("*foo*bar", "xfooxfooxbar"));
}

#[test]
fn test_backtracking_multiple_candidates() {
    assert!(matches("a*a*a", "aXaYaZa"));
    assert!(matches("a*a*a", "aaXaaYaa"));
    assert!(matches("x*y*z", "xAyByByCz"));
    assert!(matches("*test*end", "testXtestYtestend"));
}

#[test]
fn test_backtracking_greedy_first_fails() {
    assert!(matches("*.*", "a.b.c"));
    assert!(matches("*.c", "a.b.c"));
    assert!(matches("a*c*e", "abcde"));
    assert!(matches("*o*o", "foobar o"));
}

#[test]
fn test_backtracking_nested_patterns() {
    assert!(matches("*a*b*c*d", "XaYbZcWd"));
    assert!(matches("*a*b*c*d", "aabbccdd"));
    assert!(matches("*a*a*a*a", "aaaaa"));
    assert!(matches("*1*2*3", "X1Y1Z2W3"));
}

#[test]
fn test_backtracking_no_match_after_retries() {
    assert!(!matches("*ab*xy", "ababab"));
    assert!(!matches("*foo*baz", "foofoofoobar"));
    assert!(!matches("*a*b*c*d", "abca"));
    assert!(!matches("*test*end", "testXtestYtest"));
}

#[test]
fn test_backtracking_with_question_marks() {
    assert!(matches("*a?b", "XYZaXb"));
    assert!(matches("*a?b*c", "aXbYaZbWc"));
    assert!(matches("?*?*?", "abc"));
    assert!(matches("?*a*?", "XaYaZ"));
}

#[test]
fn test_no_match_scenarios() {
    assert!(matches("foo*bar*baz", "foobarbaz"));
    assert!(!matches("foo*bar*baz", "foobar"));
    assert!(!matches("foo*bar*baz", "barbaz"));
    assert!(!matches("a?c", "axYc"));
}

#[test]
fn test_special_chars_in_text() {
    assert!(matches("foo-bar", "foo-bar"));
    assert!(matches("foo_bar", "foo_bar"));
    assert!(matches("foo.bar", "foo.bar"));
    assert!(matches("foo@bar", "foo@bar"));
    assert!(matches("foo#bar", "foo#bar"));
}

#[test]
fn test_asterisk_between_same_text() {
    assert!(matches("a*a", "aa"));
    assert!(matches("a*a", "aba"));
    assert!(matches("a*a", "abba"));
    assert!(matches("ab*ab", "abab"));
    assert!(matches("ab*ab", "abXab"));
    assert!(matches("ab*ab", "abXYZab"));
}

#[test]
fn test_multiple_questions_with_asterisk() {
    assert!(matches("a??*b", "aXXb"));
    assert!(matches("a??*b", "aXXYb"));
    assert!(matches("a??*b", "aXXYZb"));
    assert!(!matches("a??*b", "aXb"));
    assert!(!matches("a??*b", "ab"));
}

#[test]
fn test_trailing_asterisk_after_question() {
    assert!(matches("a?*", "ab"));
    assert!(matches("a?*", "abc"));
    assert!(matches("a?*", "abcd"));
    assert!(!matches("a?*", "a"));
}

#[test]
fn test_leading_asterisk_before_question() {
    assert!(matches("*?b", "ab"));
    assert!(matches("*?b", "xab"));
    assert!(matches("*?b", "xyab"));
    assert!(!matches("*?b", "b"));
}

#[rstest]
#[case("hello", "hello")]
#[case("*", "*")]
#[case("***", "*")]
#[case("?", "?")]
#[case("???", "???")]
#[case("?*?", "??*")]
#[case("foo*bar", "foo*bar")]
#[case("foo?bar", "foo?bar")]
#[case("*hello*world*", "*hello*world*")]
#[case(r"foo\*bar", r"foo\*bar")]
#[case(r"foo\?bar", r"foo\?bar")]
#[case(r"foo\\bar", r"foo\\bar")]
#[case(r"foo\", r"foo\\")]
#[case(r"\", r"\\")]
#[case(r"*foo??bar\*baz*", r"*foo??bar\*baz*")]
fn test_display(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(pattern(input).to_string(), expected);
}

#[test]
fn test_display_roundtrip() {
    let patterns = vec![
        "hello",
        "*",
        "?",
        "foo*bar",
        "foo?bar",
        r"foo\*bar",
        r"foo\?bar",
        r"foo\\bar",
        "*foo*bar*",
        "??*",
    ];

    for p in patterns {
        let pattern = Pattern::new(p);
        let displayed = pattern.to_string();
        let reparsed = Pattern::new(&displayed);
        assert_eq!(pattern, reparsed, "Pattern '{}' failed roundtrip", p);
    }
}

#[test]
fn test_backtracking_overlapping_needles() {
    assert!(matches("*aa", "aaa"));
    assert!(matches("*aba", "ababa"));
    assert!(matches("*aa?b", "aaaXb"));
    assert!(matches("*éé", "ééé"));
    assert!(matches("*aba*aba", "abaaba"));
    assert!(matches("*aba*aba", "XabaYaba"));
    assert!(matches("*aba*aba", "abaabaaba"));
    assert!(matches("*aa*aa", "aaaa"));
    assert!(matches("*aa*aa", "XaaYaa"));
}

#[test]
fn test_many_star_segments() {
    let pattern = Pattern::new("*a".repeat(20_000));
    assert!(pattern.matches(&"a".repeat(20_000)));
}

#[test]
fn test_backtracking_partial_needle_matches() {
    assert!(matches("*abc*def", "abcabcdef"));
    assert!(matches("*abc*def", "ababcdef"));
    assert!(matches("*test*ing", "testesttesting"));
    assert!(!matches("*abc*def", "abcabc"));
    assert!(!matches("*abc*def", "defdef"));
}

#[test]
fn test_consecutive_asterisks_with_text() {
    assert!(matches("a**b", "ab"));
    assert!(matches("a**b", "aXb"));
    assert!(matches("a***b", "ab"));
    assert!(matches("***a***", "a"));
    assert!(matches("***a***", "XaY"));
}

#[test]
fn test_pattern_longer_than_text() {
    assert!(!matches("abcdef", "abc"));
    assert!(!matches("a?c", "ac"));
    assert!(!matches("???", "ab"));
    assert!(!matches("hello world", "hello"));
}

#[test]
fn test_alternating_wildcards_and_text() {
    assert!(matches("a*b?c*d", "abXcYd"));
    assert!(matches("a*b?c*d", "aXXbYcZZd"));
    assert!(matches("?*?*?*?", "abcd"));
    assert!(!matches("a*b?c*d", "abc"));
}

#[test]
fn test_utf8_backtracking() {
    assert!(matches("*世*界", "世世界"));
    assert!(matches("*世*界", "hello世test界"));
    assert!(matches("*🔥*💧", "🔥🔥💧"));
    assert!(matches("ä*ö*ü", "äXöYü"));
}

#[test]
fn test_single_char_patterns() {
    assert!(matches("a", "a"));
    assert!(matches("?", "a"));
    assert!(matches("*", "a"));
    assert!(!matches("a", "b"));
    assert!(!matches("a", ""));
}

#[test]
fn test_needle_at_boundaries() {
    assert!(matches("*end", "end"));
    assert!(matches("start*", "start"));
    assert!(matches("*middle*", "middle"));
    assert!(matches("*x*", "x"));
}

#[test]
fn test_multiple_same_needles() {
    assert!(matches("*a*a*a", "aaa"));
    assert!(matches("*a*a*a", "XaYaZa"));
    assert!(matches("*x*x*x", "xxx"));
    assert!(matches("*x*x*x", "AxBxCx"));
    assert!(!matches("*a*a*a", "aa"));
}

#[test]
fn test_empty_wildcards_between_text() {
    assert!(matches("a*b", "ab"));
    assert!(matches("a**b", "ab"));
    assert!(matches("a*?*b", "aXb"));
    assert!(!matches("a*?*b", "ab"));
}

/// A straightforward backtracking matcher used as the reference for `Pattern::matches`.
fn reference_matches(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|i| reference_matches(rest, &text[i..])),
        Some(('?', rest)) => !text.is_empty() && reference_matches(rest, &text[1..]),
        Some((&c, rest)) => text.first() == Some(&c) && reference_matches(rest, &text[1..]),
    }
}

/// Lists every string of up to `max_len` characters from the alphabet.
fn all_strings(alphabet: &[char], max_len: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..max_len {
        last = last
            .iter()
            .flat_map(|s| alphabet.iter().map(move |&c| format!("{s}{c}")))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

#[test]
fn test_matches_reference_exhaustively() {
    let texts = all_strings(&['a', 'b', 'é'], 5);
    for pattern in all_strings(&['a', 'é', '?', '*'], 5) {
        let compiled = Pattern::new(&pattern);
        let pattern_chars: Vec<char> = pattern.chars().collect();
        for text in &texts {
            let text_chars: Vec<char> = text.chars().collect();
            assert_eq!(
                compiled.matches(text),
                reference_matches(&pattern_chars, &text_chars),
                "pattern {pattern:?}, text {text:?}"
            );
        }
    }
}

#[test]
fn test_last_star_long_literal_repeated() {
    let pattern = Pattern::new(format!("*{}?b", "a".repeat(1_000)));
    assert!(!pattern.matches(&"a".repeat(80_000)));
    assert!(pattern.matches(&format!("{}xb", "a".repeat(80_000))));
    assert!(pattern.matches(&format!("{}xb", "a".repeat(1_000))));
    assert!(!pattern.matches(&format!("{}xb", "a".repeat(999))));
    assert!(!pattern.matches(&format!("{}b", "a".repeat(1_000))));
}

#[rstest]
#[case("*aa", "baaa", true)]
#[case("*aa", "baa", true)]
#[case("*aa", "ba", false)]
#[case("*aa", "aab", false)]
#[case("*aba", "ababa", true)]
#[case("*aba", "abab", false)]
#[case("*éé", "xééé", true)]
#[case("*aa?", "aaaa", true)]
fn test_last_star_overlapping(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("*?", "🦀", true)]
#[case("*??", "a🦀", true)]
#[case("*??", "🦀", false)]
#[case("*?é", "aéé", true)]
#[case("*?é", "🦀é", true)]
#[case("*?é", "é", false)]
#[case("*é?", "xé🦀", true)]
#[case("*é?", "x🦀é", false)]
#[case("*a?b?", "xa🦀b世", true)]
#[case("*a?b?", "xa🦀🦀b世", false)]
#[case("*世?界", "世世🦀界", true)]
#[case("*世?界", "世🦀🦀界", false)]
fn test_last_star_utf8_tail(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("ab*bc", "abc", false)]
#[case("ab*bc", "abbc", true)]
#[case("a*a", "a", false)]
#[case("?*??", "ab", false)]
#[case("?*??", "abc", true)]
#[case("abc*cde", "abcde", false)]
#[case("x*xyz", "xyz", false)]
#[case("🦀*🦀🦀", "🦀🦀", false)]
#[case("🦀*🦀🦀", "🦀🦀🦀", true)]
#[case("*abc", "ab", false)]
fn test_last_star_tail_longer_than_rest(
    #[case] pattern: &str,
    #[case] text: &str,
    #[case] expected: bool,
) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("?é?", "🦀é世", true)]
#[case("?é?", "🦀é", false)]
#[case("a?c?e", "abcde", true)]
#[case("a?c?e", "abcdef", false)]
fn test_no_star(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("ab*", "ab", true)]
#[case("ab*", "abc", true)]
#[case("ab*", "a", false)]
#[case("?*", "", false)]
#[case("?*", "🦀", true)]
#[case("*a*", "bab", true)]
#[case("a*?", "a", false)]
#[case("a*?", "a🦀", true)]
fn test_trailing_star(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[rstest]
#[case("*x*aa?b", "xaaaaab", true)]
#[case("*x*aa?b", "aaxab", false)]
#[case("*a*ab", "aXab", true)]
#[case("*ab?d*", "abxabcdz", true)]
#[case("*ab?d*cd", "abxabcdz", false)]
#[case("*ab?d*cd", "abxabcdzcd", true)]
#[case("a*b*c?e", "abXbcde", true)]
fn test_several_stars(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[test]
fn test_several_stars_last_long_literal_repeated() {
    let pattern = Pattern::new(format!("*x*{}?b", "a".repeat(1_000)));
    assert!(!pattern.matches(&format!("x{}", "a".repeat(80_000))));
    assert!(pattern.matches(&format!("x{}xb", "a".repeat(80_000))));
    assert!(!pattern.matches(&format!("{}xb", "a".repeat(80_000))));
}

/// Literals are compared differently depending on their length, so check that a difference
/// in any byte is found for all lengths around the limits, before and after a star.
#[test]
fn test_literal_lengths() {
    for len in 1..=40 {
        let literal = "a".repeat(len);
        for (pattern, prefix, suffix) in [
            (literal.clone(), "", ""),
            (format!("{literal}*"), "", "rest"),
            (format!("{literal}?b"), "", "éb"),
            (format!("?{literal}"), "é", ""),
            (format!("b?{literal}"), "bé", ""),
            (format!("?b?{literal}"), "ébé", ""),
            (format!("*{literal}"), "rest", ""),
            (format!("*{literal}?b"), "rest", "éb"),
            (format!("*x{literal}*"), "rest-x", "rest"),
        ] {
            let text = |literal: &str| format!("{prefix}{literal}{suffix}");
            assert!(matches(&pattern, &text(&literal)), "{pattern}");
            for index in 0..len {
                let mut other = literal.clone();
                other.replace_range(index..=index, "-");
                assert!(!matches(&pattern, &text(&other)), "{pattern}: {other}");
            }
            assert!(!matches(&pattern, &literal[1..]), "{pattern}");
        }
    }
}

#[test]
fn test_default_matches_only_empty_text() {
    assert!(Pattern::default().matches(""));
    assert!(!Pattern::default().matches("a"));
}

#[rstest]
#[case(r"\*\*\?", "**?", true)]
#[case(r"\*\*\?", "abc", false)]
#[case(r"a\\*b", r"a\xb", true)]
#[case(r"a\\*b", r"a\x", false)]
#[case(r"\é*", "été", true)]
#[case(r"\\\", r"\\", true)]
#[case(r"\\\", r"\", false)]
fn test_escapes_in_sequence(#[case] pattern: &str, #[case] text: &str, #[case] expected: bool) {
    assert_eq!(matches(pattern, text), expected);
}

#[test]
fn single_byte_prefix_before_star() {
    assert_eq!(pattern("_*"), pattern("_**"));
    assert_eq!(pattern("_*").to_string(), "_*");
    assert!(matches("?*", "🦀"));
    assert!(matches("**", ""));
    assert!(matches(r"\*", "*"));
    assert!(!matches(r"\*", "anything"));
}

#[rstest]
#[case(16)]
#[case(17)]
#[case(32)]
#[case(33)]
fn literal_after_question_mark(#[case] len: usize) {
    let literal = "a".repeat(len);
    let pattern = pattern(&format!("k?{literal}?end*"));
    assert!(pattern.matches(&format!("k🦀{literal}春end.more")));
    assert!(!pattern.matches(&format!("k🦀{}b春end", &literal[1..])));
    assert!(!pattern.matches("k🦀short"));
}

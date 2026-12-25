# wildtext

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fwildtext.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Match UTF-8 strings with wildcard patterns. `*` matches zero or more
characters and `?` matches one Unicode scalar value. A backslash escapes the
next character. A trailing backslash is literal.

```rust
use wildtext::Pattern;

let pattern = Pattern::new("report-?.txt");
assert!(pattern.matches("report-春.txt"));
assert!(!pattern.matches("report-2026.txt"));
```

## Benchmarks

Matching is measured separately for texts that match the pattern, as "Match", and
texts that don't, as "Reject". The best result in each row is in bold and
underlined, together with those that are within the noise of it.

With a simple pattern that ends in a star, `wildtext` matched a field name in
2.2 ns, 3× as fast as the next fastest matcher, and rejected one in 1.1 ns, 1.7×
as fast. On short ASCII patterns, it was about 2× as fast as `wildmatch`. With
multiple stars, it was 1.2× as fast as the next fastest matcher on texts that
match, and 1.5× as fast on texts that don't. With UTF-8 literals, `wildmatch` was
the fastest, 1.4× as fast as `wildtext` on texts that match. With a long literal
after a star that the text repeats many times, `wildtext` took from 3 to 21 ns,
while `glob` and `wildmatch` took from 5 to 66 ms.

Building a pattern was the fastest with `wildtext` or within the noise of it,
except for the short pattern that ends in a star, which `wildmatch` built in 9 ns
and `wildtext` in 23 ns.

The results of `wildmatch` on patterns with stars depend on how the compiler
translates it in a given program. In another build of this benchmark, it took up
to twice as long as shown here: 10.8 ns to match "Trailing star", 66.5 ns to match
"Multiple stars" and 73.4 ns to reject it. `wildtext` was then the fastest at
rejecting "UTF-8 literals", with 17.8 ns against 23.4 ns.

Times in nanoseconds:

| Scenario | <ins>wildtext 0.1.3</ins> | glob 0.3.4 | globset 0.4.22 | wildmatch 2.7.0 |
| --- | ---: | ---: | ---: | ---: |
| Match: Short ASCII | **<ins>3.0</ins>** | 10.6 | 15.2 | 6.2 |
| Match: Trailing star | **<ins>2.2</ins>** | 17.3 | 15.9 | 6.4 |
| Match: Multiple stars | **<ins>29.1</ins>** | 128.0 | 33.5 | 36.7 |
| Match: UTF-8 literals | 20.9 | 46.8 | 21.7 | **<ins>14.8</ins>** |
| Match: Repeated ASCII literal | **<ins>21.1</ins>** | 48,807,729.5 | 25,913.4 | 31,138,937.5 |
| Match: Repeated UTF-8 literal | **<ins>7.4</ins>** | 10,435,250.0 | 39,421.9 | 5,086,771.0 |
| Reject: Short ASCII | **<ins>2.7</ins>** | 8.3 | 11.5 | 4.7 |
| Reject: Trailing star | **<ins>1.1</ins>** | 2.7 | 13.3 | 1.9 |
| Reject: Multiple stars | **<ins>24.4</ins>** | 141.9 | 36.2 | 35.9 |
| Reject: UTF-8 literals | 17.7 | 58.8 | 23.6 | **<ins>16.0</ins>** |
| Reject: Repeated ASCII literal | **<ins>2.7</ins>** | 66,246,750.0 | 31,471.4 | 41,393,916.5 |
| Reject: Repeated UTF-8 literal | **<ins>2.7</ins>** | 13,346,625.0 | 51,649.7 | 6,992,375.0 |
| Build: Short ASCII | **<ins>27.3</ins>** | 129.7 | 4,289.7 | 53.2 |
| Build: Trailing star | 22.8 | 29.7 | 3,368.2 | **<ins>8.9</ins>** |
| Build: Multiple stars | **<ins>39.2</ins>** | 185.3 | 6,312.5 | 61.1 |
| Build: UTF-8 literals | **<ins>34.0</ins>** | 82.8 | 5,963.2 | **<ins>33.5</ins>** |
| Build: Repeated ASCII literal | **<ins>298.1</ins>** | 2,354.8 | 75,252.6 | 770.1 |
| Build: Repeated UTF-8 literal | **<ins>87.0</ins>** | 446.6 | 25,369.8 | 128.3 |

Measured on an Apple M5 Max with macOS 27.2.1 and Rust 1.100.1. Each number is
the median of 51 batches of at least about a millisecond, expressed per operation.
The batches of all cases take turns.
Matching reuses a compiled pattern and alternates between two texts. The
workloads use syntax shared by all four libraries. The repeated-literal workloads
match a star, a run of 1,000 `a` or 100 `é` and `?b` against texts of up to
80,000 `a` or 100,000 `é`.

```sh
cargo bench --locked -p wildtext-bench --bench comparison
```

Other benchmarks, which measure `wildtext` alone, are described in the
[benchmarks README](https://github.com/misty-forge/rusty-crates/blob/main/benchmarks/wildtext/README.md).

[package-img]: https://img.shields.io/crates/v/wildtext.svg
[package-url]: https://crates.io/crates/wildtext

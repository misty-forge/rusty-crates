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

With `_*`, `wildtext` matched a field name in 2.2 ns and rejected one in
1.1 ns. It built the pattern in 15 ns, compared with 9 ns for `wildmatch`.
On short ASCII patterns, `wildtext` was about twice as fast as `wildmatch`
at matching. With multiple stars, it was 1.1× as fast as the next fastest
matcher on texts that match and 1.5× as fast on texts that don't.
With UTF-8 literals, `wildmatch` was slightly faster on texts that match.
With a long literal after a star that the text repeats many times, `wildtext`
took from 3 to 21 ns, while `glob` and `wildmatch` took from 5 to 59 ms.

The results of `wildmatch` on patterns with stars vary between builds. In a
previous build it took 6.4 ns to match "Trailing star", 36.7 ns to match
"Multiple stars" and 35.9 ns to reject it.

Times in nanoseconds:

| Scenario | <ins>wildtext 0.1.4</ins> | glob 0.3.4 | globset 0.4.22 | wildmatch 2.7.0 |
| --- | ---: | ---: | ---: | ---: |
| Match: Short ASCII | **<ins>3.0</ins>** | 9.9 | 15.1 | 6.1 |
| Match: Trailing star | **<ins>2.2</ins>** | 16.9 | 15.5 | 10.8 |
| Match: Multiple stars | **<ins>28.7</ins>** | 120.1 | 32.8 | 65.9 |
| Match: UTF-8 literals | 20.7 | 44.5 | 22.1 | **<ins>19.1</ins>** |
| Match: Repeated ASCII literal | **<ins>20.5</ins>** | 44,080,375.0 | 26,845.0 | 30,284,292.0 |
| Match: Repeated UTF-8 literal | **<ins>7.7</ins>** | 9,810,041.5 | 39,067.7 | 5,045,479.0 |
| Reject: Short ASCII | **<ins>2.7</ins>** | 7.8 | 11.5 | 4.7 |
| Reject: Trailing star | **<ins>1.1</ins>** | 2.4 | 13.2 | 1.8 |
| Reject: Multiple stars | **<ins>24.2</ins>** | 130.2 | 37.4 | 72.1 |
| Reject: UTF-8 literals | **<ins>17.8</ins>** | 54.5 | 26.4 | 23.0 |
| Reject: Repeated ASCII literal | **<ins>2.7</ins>** | 59,388,437.5 | 30,785.2 | 40,187,541.5 |
| Reject: Repeated UTF-8 literal | **<ins>2.7</ins>** | 12,843,875.0 | 51,367.2 | 6,759,167.0 |
| Build: Short ASCII | **<ins>28.6</ins>** | 131.6 | 4,343.8 | 53.9 |
| Build: Trailing star | 14.9 | 30.2 | 3,428.5 | **<ins>9.2</ins>** |
| Build: Multiple stars | **<ins>40.6</ins>** | 184.5 | 6,483.4 | 62.9 |
| Build: UTF-8 literals | **<ins>34.5</ins>** | 85.0 | 6,380.7 | **<ins>33.5</ins>** |
| Build: Repeated ASCII literal | **<ins>291.9</ins>** | 2,342.2 | 78,992.2 | 763.9 |
| Build: Repeated UTF-8 literal | **<ins>87.4</ins>** | 450.0 | 32,214.8 | 141.2 |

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

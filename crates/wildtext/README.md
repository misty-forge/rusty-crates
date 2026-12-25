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

On the multiple-star workload, `wildtext` matched in 27 ns per string, 1.5× as
fast as the next fastest matcher in this run. It was close to `wildmatch` on
short ASCII patterns and UTF-8 literals. With a long literal after a star that
the text repeats many times, `wildtext` matched in under 0.4 µs, while `glob`
and `wildmatch` took from 6 to 50 ms.

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | wildtext 0.1.2 | 34.0 | 5.7 |
| Short ASCII | glob 0.3.4 | 153.5 | 9.0 |
| Short ASCII | globset 0.4.22 | 4,637.3 | 13.6 |
| Short ASCII | wildmatch 2.7.0 | 54.1 | 5.7 |
| Multiple stars | wildtext 0.1.2 | 53.0 | 27.4 |
| Multiple stars | glob 0.3.4 | 204.4 | 121.9 |
| Multiple stars | globset 0.4.22 | 6,607.8 | 41.4 |
| Multiple stars | wildmatch 2.7.0 | 64.0 | 67.2 |
| UTF-8 literals | wildtext 0.1.2 | 38.6 | 19.5 |
| UTF-8 literals | glob 0.3.4 | 80.8 | 46.9 |
| UTF-8 literals | globset 0.4.22 | 6,069.0 | 29.2 |
| UTF-8 literals | wildmatch 2.7.0 | 34.5 | 20.2 |
| Repeated ASCII literal | wildtext 0.1.2 | 1,161.2 | 376.3 |
| Repeated ASCII literal | glob 0.3.4 | 2,125.0 | 50,324,468.8 |
| Repeated ASCII literal | globset 0.4.22 | 71,907.4 | 27,147.5 |
| Repeated ASCII literal | wildmatch 2.7.0 | 719.4 | 31,965,979.2 |
| Repeated UTF-8 literal | wildtext 0.1.2 | 325.1 | 46.9 |
| Repeated UTF-8 literal | glob 0.3.4 | 428.8 | 11,631,416.5 |
| Repeated UTF-8 literal | globset 0.4.22 | 25,033.3 | 43,908.3 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 128.5 | 5,736,489.5 |

Measured on an Apple M5 Max with macOS 27.2.1 and Rust 1.100.1. Each number is
the median of nine batches of about a millisecond, expressed per operation.
Matching reuses a compiled pattern and cycles through two matches and two
misses. The workloads use syntax shared by all four libraries. The
repeated-literal workloads match a star, a run of 1,000 `a` or 100 `é` and `?b`
against texts of up to 80,000 `a` or 100,000 `é`.

```sh
cargo bench --locked -p wildtext-bench --bench comparison
```

The `edge_cases` benchmark measures `wildtext` alone on the edge cases of
matching the text after the last star:

```sh
cargo bench --locked -p wildtext-bench --bench edge_cases
```

The `short_texts` benchmark measures `wildtext` alone on simple patterns such as
`_*` and `*id` against texts of 4 to 16 bytes, such as field names. It reports
instructions as well as time on Apple silicon, and on Linux where the
performance counters are available:

```sh
cargo bench --locked -p wildtext-bench --bench short_texts
```

[package-img]: https://img.shields.io/crates/v/wildtext.svg
[package-url]: https://crates.io/crates/wildtext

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

On the multiple-star workload, `wildtext` matched in 25 ns per string, 1.4× as
fast as the next fastest matcher in this run. It was close to `wildmatch` on
short ASCII patterns, and `wildmatch` led on the UTF-8 literal workload.

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | wildtext 0.1.0 | 56.2 | 6.1 |
| Short ASCII | glob 0.3.4 | 135.3 | 8.9 |
| Short ASCII | globset 0.4.19 | 4089.2 | 14.4 |
| Short ASCII | wildmatch 2.7.0 | 53.2 | 5.3 |
| Multiple stars | wildtext 0.1.0 | 57.2 | 25.1 |
| Multiple stars | glob 0.3.4 | 183.7 | 124.4 |
| Multiple stars | globset 0.4.19 | 6066.0 | 42.3 |
| Multiple stars | wildmatch 2.7.0 | 62.4 | 34.5 |
| UTF-8 literals | wildtext 0.1.0 | 37.5 | 17.3 |
| UTF-8 literals | glob 0.3.4 | 87.5 | 49.9 |
| UTF-8 literals | globset 0.4.19 | 5764.0 | 31.0 |
| UTF-8 literals | wildmatch 2.7.0 | 38.6 | 15.8 |

Measured on an Apple M5 Max with macOS 27.2.1 and Rust 1.99.1. Each number is
the median of nine batches, expressed per operation. Matching reuses a compiled
pattern and cycles through two matches and two misses. The workloads use syntax
shared by all four libraries. Newer `globset` releases require Rust 1.88.

```sh
cargo +stable bench --locked -p wildtext-bench --bench comparison
```

[package-img]: https://img.shields.io/crates/v/wildtext.svg
[package-url]: https://crates.io/crates/wildtext

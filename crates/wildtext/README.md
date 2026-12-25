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

Matching is measured separately for texts that match the pattern and texts that
don't. The best result in each scenario is in bold.

With a simple pattern that ends in a star, `wildtext` matched a field name in
3.5 ns, 3× as fast as the next fastest matcher in this run. It rejected one in
2.9 ns, while `wildmatch` took 1.9 ns and `glob` 2.5 ns. With multiple stars, it
was 1.6× as fast as the next fastest matcher on texts that don't match, and close
to `globset` on texts that do. It was close to `wildmatch` on short ASCII
patterns. With UTF-8 literals, `wildmatch` was slightly faster on texts that
match, and `wildtext` on texts that don't. With a long literal after a star that
the text repeats many times, `wildtext` took under 0.4 µs, while `glob` and
`wildmatch` took from 6 to 57 ms.

Texts that match:

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | wildtext 0.1.3 | **49.2** | **5.0** |
| Short ASCII | glob 0.3.4 | 183.3 | 9.6 |
| Short ASCII | globset 0.4.22 | 4,882.4 | 15.0 |
| Short ASCII | wildmatch 2.7.0 | 52.7 | 6.3 |
| Trailing star | wildtext 0.1.3 | 22.8 | **3.5** |
| Trailing star | glob 0.3.4 | 28.0 | 17.0 |
| Trailing star | globset 0.4.22 | 3,686.5 | 15.8 |
| Trailing star | wildmatch 2.7.0 | **9.0** | 10.8 |
| Multiple stars | wildtext 0.1.3 | **58.0** | **29.0** |
| Multiple stars | glob 0.3.4 | 210.7 | 112.6 |
| Multiple stars | globset 0.4.22 | 6,641.8 | 32.4 |
| Multiple stars | wildmatch 2.7.0 | 63.3 | 66.0 |
| UTF-8 literals | wildtext 0.1.3 | 40.7 | 21.4 |
| UTF-8 literals | glob 0.3.4 | 90.9 | 44.5 |
| UTF-8 literals | globset 0.4.22 | 5,948.3 | 20.6 |
| UTF-8 literals | wildmatch 2.7.0 | **31.6** | **18.6** |
| Repeated ASCII literal | wildtext 0.1.3 | 1,218.6 | **388.6** |
| Repeated ASCII literal | glob 0.3.4 | 2,305.9 | 42,832,895.5 |
| Repeated ASCII literal | globset 0.4.22 | 72,375.0 | 25,495.9 |
| Repeated ASCII literal | wildmatch 2.7.0 | **770.6** | 28,774,417.0 |
| Repeated UTF-8 literal | wildtext 0.1.3 | 331.2 | **67.7** |
| Repeated UTF-8 literal | glob 0.3.4 | 435.0 | 7,869,625.0 |
| Repeated UTF-8 literal | globset 0.4.22 | 24,512.2 | 38,703.7 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | **129.6** | 5,936,417.0 |

Texts that don't match:

| Scenario | Crate | Match (ns) |
| --- | --- | ---: |
| Short ASCII | wildtext 0.1.3 | **4.5** |
| Short ASCII | glob 0.3.4 | 7.8 |
| Short ASCII | globset 0.4.22 | 12.0 |
| Short ASCII | wildmatch 2.7.0 | 4.6 |
| Trailing star | wildtext 0.1.3 | 2.9 |
| Trailing star | glob 0.3.4 | 2.5 |
| Trailing star | globset 0.4.22 | 13.0 |
| Trailing star | wildmatch 2.7.0 | **1.9** |
| Multiple stars | wildtext 0.1.3 | **24.3** |
| Multiple stars | glob 0.3.4 | 121.7 |
| Multiple stars | globset 0.4.22 | 38.1 |
| Multiple stars | wildmatch 2.7.0 | 72.6 |
| UTF-8 literals | wildtext 0.1.3 | **17.2** |
| UTF-8 literals | glob 0.3.4 | 54.4 |
| UTF-8 literals | globset 0.4.22 | 29.0 |
| UTF-8 literals | wildmatch 2.7.0 | 23.2 |
| Repeated ASCII literal | wildtext 0.1.3 | **392.2** |
| Repeated ASCII literal | glob 0.3.4 | 57,089,208.5 |
| Repeated ASCII literal | globset 0.4.22 | 30,041.7 |
| Repeated ASCII literal | wildmatch 2.7.0 | 38,615,979.0 |
| Repeated UTF-8 literal | wildtext 0.1.3 | **65.5** |
| Repeated UTF-8 literal | glob 0.3.4 | 11,152,958.5 |
| Repeated UTF-8 literal | globset 0.4.22 | 51,567.1 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 7,906,854.5 |

Measured on an Apple M5 Max with macOS 27.2.1 and Rust 1.100.1. Each number is
the median of nine batches of about a millisecond, expressed per operation.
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

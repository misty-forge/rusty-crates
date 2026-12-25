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
don't. The best result in each scenario is in bold, together with those that are
within the noise of it.

With a simple pattern that ends in a star, `wildtext` matched a field name in
3.3 ns, faster than the other matchers. It rejected one in 2.6 ns, while
`wildmatch` took 1.8 ns and `glob` 2.7 ns. With multiple stars, it was 1.5× as
fast as the next fastest matcher on texts that don't match, and close to `globset`
on texts that do. On short ASCII patterns, it was 1.3× as fast as `wildmatch` on
texts that match, and slightly faster on texts that don't. With a long literal
after a star that the text repeats many times, `wildtext` took under 0.4 µs, while
`glob` and `wildmatch` took from 5 to 70 ms.

The results of `wildmatch` on patterns with stars depend on how the compiler
translates it in a given program. In another build of this benchmark, it was up to
twice as fast as shown here: 6.3 ns on the matching texts of "Trailing star" and
37.8 ns on those of "Multiple stars". It was then also the fastest on "UTF-8
literals", with 14.7 ns on texts that match and 15.9 ns on texts that don't.

Texts that match:

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | wildtext 0.1.3 | **37.7** | **4.8** |
| Short ASCII | glob 0.3.4 | 135.3 | 10.1 |
| Short ASCII | globset 0.4.22 | 4,297.0 | 15.7 |
| Short ASCII | wildmatch 2.7.0 | 53.2 | 6.4 |
| Trailing star | wildtext 0.1.3 | 22.5 | **3.3** |
| Trailing star | glob 0.3.4 | 30.1 | 17.1 |
| Trailing star | globset 0.4.22 | 3,370.3 | 16.1 |
| Trailing star | wildmatch 2.7.0 | **8.9** | 10.8 |
| Multiple stars | wildtext 0.1.3 | **59.3** | **29.5** |
| Multiple stars | glob 0.3.4 | 189.0 | 128.7 |
| Multiple stars | globset 0.4.22 | 6,367.3 | 31.2 |
| Multiple stars | wildmatch 2.7.0 | 64.1 | 67.0 |
| UTF-8 literals | wildtext 0.1.3 | 39.9 | 20.5 |
| UTF-8 literals | glob 0.3.4 | 84.0 | 46.9 |
| UTF-8 literals | globset 0.4.22 | 6,016.4 | 22.1 |
| UTF-8 literals | wildmatch 2.7.0 | **33.6** | **19.5** |
| Repeated ASCII literal | wildtext 0.1.3 | 1,221.3 | **388.2** |
| Repeated ASCII literal | glob 0.3.4 | 2,372.7 | 52,167,354.0 |
| Repeated ASCII literal | globset 0.4.22 | 75,190.1 | 26,638.0 |
| Repeated ASCII literal | wildmatch 2.7.0 | **777.2** | 30,656,354.0 |
| Repeated UTF-8 literal | wildtext 0.1.3 | 330.3 | **65.1** |
| Repeated UTF-8 literal | glob 0.3.4 | 456.7 | 9,185,333.5 |
| Repeated UTF-8 literal | globset 0.4.22 | 25,528.6 | 40,286.5 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | **140.8** | 5,158,083.5 |

Texts that don't match:

| Scenario | Crate | Match (ns) |
| --- | --- | ---: |
| Short ASCII | wildtext 0.1.3 | **4.5** |
| Short ASCII | glob 0.3.4 | 8.2 |
| Short ASCII | globset 0.4.22 | 11.9 |
| Short ASCII | wildmatch 2.7.0 | 5.0 |
| Trailing star | wildtext 0.1.3 | 2.6 |
| Trailing star | glob 0.3.4 | 2.7 |
| Trailing star | globset 0.4.22 | 13.6 |
| Trailing star | wildmatch 2.7.0 | **1.8** |
| Multiple stars | wildtext 0.1.3 | **24.1** |
| Multiple stars | glob 0.3.4 | 142.1 |
| Multiple stars | globset 0.4.22 | 37.5 |
| Multiple stars | wildmatch 2.7.0 | 72.9 |
| UTF-8 literals | wildtext 0.1.3 | **17.4** |
| UTF-8 literals | glob 0.3.4 | 59.1 |
| UTF-8 literals | globset 0.4.22 | 24.9 |
| UTF-8 literals | wildmatch 2.7.0 | 23.5 |
| Repeated ASCII literal | wildtext 0.1.3 | **388.6** |
| Repeated ASCII literal | glob 0.3.4 | 69,429,937.5 |
| Repeated ASCII literal | globset 0.4.22 | 31,287.1 |
| Repeated ASCII literal | wildmatch 2.7.0 | 40,774,625.0 |
| Repeated UTF-8 literal | wildtext 0.1.3 | **64.5** |
| Repeated UTF-8 literal | glob 0.3.4 | 12,049,187.5 |
| Repeated UTF-8 literal | globset 0.4.22 | 52,683.6 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 6,798,416.5 |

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

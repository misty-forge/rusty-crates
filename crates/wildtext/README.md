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

With a simple pattern that ends in a star, `wildtext` matched a field name in
about 3 ns, 1.3× as fast as `wildmatch` and over 3× as fast as `glob` and
`globset`. On the multiple-star workload, it took 27 ns per string, 1.2× as fast
as the next fastest matcher in this run. It was close to `wildmatch` on short
ASCII patterns and slightly slower on UTF-8 literals. With a long literal after a
star that the text repeats many times, `wildtext` matched in under 0.4 µs, while
`glob` and `wildmatch` took from 6 to 51 ms.

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | wildtext 0.1.3 | 42.7 | 5.6 |
| Short ASCII | glob 0.3.4 | 189.9 | 10.0 |
| Short ASCII | globset 0.4.22 | 5,371.5 | 14.7 |
| Short ASCII | wildmatch 2.7.0 | 65.9 | 5.8 |
| Trailing star | wildtext 0.1.3 | 22.2 | 3.2 |
| Trailing star | glob 0.3.4 | 31.6 | 10.7 |
| Trailing star | globset 0.4.22 | 3,746.6 | 14.0 |
| Trailing star | wildmatch 2.7.0 | 9.0 | 4.2 |
| Multiple stars | wildtext 0.1.3 | 58.2 | 27.0 |
| Multiple stars | glob 0.3.4 | 206.4 | 122.0 |
| Multiple stars | globset 0.4.22 | 6,434.1 | 40.4 |
| Multiple stars | wildmatch 2.7.0 | 55.2 | 32.9 |
| UTF-8 literals | wildtext 0.1.3 | 38.6 | 17.5 |
| UTF-8 literals | glob 0.3.4 | 79.4 | 47.5 |
| UTF-8 literals | globset 0.4.22 | 5,644.4 | 30.5 |
| UTF-8 literals | wildmatch 2.7.0 | 29.9 | 15.6 |
| Repeated ASCII literal | wildtext 0.1.3 | 1,180.9 | 382.9 |
| Repeated ASCII literal | glob 0.3.4 | 2,407.7 | 51,086,864.8 |
| Repeated ASCII literal | globset 0.4.22 | 73,091.6 | 27,837.9 |
| Repeated ASCII literal | wildmatch 2.7.0 | 744.7 | 33,117,416.5 |
| Repeated UTF-8 literal | wildtext 0.1.3 | 325.8 | 68.5 |
| Repeated UTF-8 literal | glob 0.3.4 | 447.5 | 10,996,781.2 |
| Repeated UTF-8 literal | globset 0.4.22 | 24,415.1 | 45,054.7 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 154.8 | 5,766,312.5 |

Measured on an Apple M5 Max with macOS 27.2.1 and Rust 1.100.1. Each number is
the median of nine batches of about a millisecond, expressed per operation.
Matching reuses a compiled pattern and cycles through two matches and two
misses. The workloads use syntax shared by all four libraries. The
repeated-literal workloads match a star, a run of 1,000 `a` or 100 `é` and `?b`
against texts of up to 80,000 `a` or 100,000 `é`.

```sh
cargo bench --locked -p wildtext-bench --bench comparison
```

Other benchmarks, which measure `wildtext` alone, are described in the
[benchmarks README](https://github.com/misty-forge/rusty-crates/blob/main/benchmarks/wildtext/README.md).

[package-img]: https://img.shields.io/crates/v/wildtext.svg
[package-url]: https://crates.io/crates/wildtext

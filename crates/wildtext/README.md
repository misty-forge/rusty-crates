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
don't. The best result in each scenario is in bold and underlined, together with
those that are within the noise of it.

With a simple pattern that ends in a star, `wildtext` matched a field name in
2.0 ns, 5× as fast as the next fastest matcher, and rejected one in 1.1 ns, 1.6×
as fast. On short ASCII patterns, it was about 2× as fast as `wildmatch`. With
multiple stars, it was 1.4× as fast as the next fastest matcher on texts that
don't match, and level with `globset` on texts that do. With UTF-8 literals,
`wildmatch` was slightly faster on texts that match, and `wildtext` was the
fastest on texts that don't. With a long literal after a star that the text
repeats many times, `wildtext` took from 3 to 22 ns, while `glob` and `wildmatch`
took from 5 to 63 ms.

Building a pattern was the fastest with `wildtext` or within the noise of it,
except for the short pattern that ends in a star, which `wildmatch` built in 9 ns
and `wildtext` in 23 ns.

The results of `wildmatch` on patterns with stars depend on how the compiler
translates it in a given program. In another build of this benchmark, it was up to
twice as fast as shown here: 6.3 ns on the matching texts of "Trailing star" and
37.8 ns on those of "Multiple stars". It was then also the fastest on "UTF-8
literals", with 14.7 ns on texts that match and 15.9 ns on texts that don't.

Texts that match:

| Scenario | Crate | Build (ns) | Match (ns) |
| --- | --- | ---: | ---: |
| Short ASCII | <ins>wildtext 0.1.3</ins> | **<ins>27.4</ins>** | **<ins>3.0</ins>** |
| Short ASCII | glob 0.3.4 | 130.5 | 10.0 |
| Short ASCII | globset 0.4.22 | 4,294.4 | 15.9 |
| Short ASCII | wildmatch 2.7.0 | 52.7 | 6.3 |
| Trailing star | <ins>wildtext 0.1.3</ins> | 22.9 | **<ins>2.0</ins>** |
| Trailing star | glob 0.3.4 | 30.5 | 17.0 |
| Trailing star | globset 0.4.22 | 3,363.4 | 16.8 |
| Trailing star | wildmatch 2.7.0 | **<ins>8.9</ins>** | 10.8 |
| Multiple stars | <ins>wildtext 0.1.3</ins> | **<ins>39.1</ins>** | **<ins>29.7</ins>** |
| Multiple stars | glob 0.3.4 | 186.8 | 120.9 |
| Multiple stars | globset 0.4.22 | 6,352.1 | **<ins>30.7</ins>** |
| Multiple stars | wildmatch 2.7.0 | 62.4 | 66.5 |
| UTF-8 literals | <ins>wildtext 0.1.3</ins> | **<ins>33.8</ins>** | 21.6 |
| UTF-8 literals | glob 0.3.4 | 84.9 | 45.0 |
| UTF-8 literals | globset 0.4.22 | 6,085.1 | 22.2 |
| UTF-8 literals | wildmatch 2.7.0 | **<ins>33.2</ins>** | **<ins>19.1</ins>** |
| Repeated ASCII literal | <ins>wildtext 0.1.3</ins> | **<ins>296.6</ins>** | **<ins>21.7</ins>** |
| Repeated ASCII literal | glob 0.3.4 | 2,359.0 | 47,735,708.0 |
| Repeated ASCII literal | globset 0.4.22 | 75,031.2 | 25,695.3 |
| Repeated ASCII literal | wildmatch 2.7.0 | 776.5 | 33,611,771.0 |
| Repeated UTF-8 literal | <ins>wildtext 0.1.3</ins> | **<ins>87.0</ins>** | **<ins>7.6</ins>** |
| Repeated UTF-8 literal | glob 0.3.4 | 456.7 | 9,401,292.0 |
| Repeated UTF-8 literal | globset 0.4.22 | 25,184.2 | 39,348.9 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 140.9 | 5,548,146.0 |

Texts that don't match:

| Scenario | Crate | Match (ns) |
| --- | --- | ---: |
| Short ASCII | <ins>wildtext 0.1.3</ins> | **<ins>2.7</ins>** |
| Short ASCII | glob 0.3.4 | 8.0 |
| Short ASCII | globset 0.4.22 | 12.3 |
| Short ASCII | wildmatch 2.7.0 | 4.9 |
| Trailing star | <ins>wildtext 0.1.3</ins> | **<ins>1.1</ins>** |
| Trailing star | glob 0.3.4 | 2.5 |
| Trailing star | globset 0.4.22 | 13.7 |
| Trailing star | wildmatch 2.7.0 | 1.8 |
| Multiple stars | <ins>wildtext 0.1.3</ins> | **<ins>24.7</ins>** |
| Multiple stars | glob 0.3.4 | 131.4 |
| Multiple stars | globset 0.4.22 | 35.1 |
| Multiple stars | wildmatch 2.7.0 | 73.4 |
| UTF-8 literals | <ins>wildtext 0.1.3</ins> | **<ins>17.8</ins>** |
| UTF-8 literals | glob 0.3.4 | 55.2 |
| UTF-8 literals | globset 0.4.22 | 24.3 |
| UTF-8 literals | wildmatch 2.7.0 | 23.4 |
| Repeated ASCII literal | <ins>wildtext 0.1.3</ins> | **<ins>2.9</ins>** |
| Repeated ASCII literal | glob 0.3.4 | 62,651,916.5 |
| Repeated ASCII literal | globset 0.4.22 | 31,082.7 |
| Repeated ASCII literal | wildmatch 2.7.0 | 44,881,812.5 |
| Repeated UTF-8 literal | <ins>wildtext 0.1.3</ins> | **<ins>2.9</ins>** |
| Repeated UTF-8 literal | glob 0.3.4 | 12,049,792.0 |
| Repeated UTF-8 literal | globset 0.4.22 | 52,192.7 |
| Repeated UTF-8 literal | wildmatch 2.7.0 | 7,476,812.5 |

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

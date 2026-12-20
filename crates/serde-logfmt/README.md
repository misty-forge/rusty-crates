# serde-logfmt

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fserde-logfmt.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Deserialize logfmt records into Rust types with Serde.

```rust
use serde::Deserialize;
use serde_logfmt::logfmt;

#[derive(Deserialize)]
struct Record {
    level: String,
    count: u32,
}

let record: Record = logfmt::from_str("level=info count=3").unwrap();
assert_eq!(record.level, "info");
assert_eq!(record.count, 3);
```

[package-img]: https://img.shields.io/crates/v/serde-logfmt.svg
[package-url]: https://crates.io/crates/serde-logfmt

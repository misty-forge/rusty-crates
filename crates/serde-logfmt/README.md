# serde-logfmt

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fserde-logfmt.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Deserialize logfmt records into Rust types with Serde.

```rust
use serde::Deserialize;
use serde_logfmt::logfmt::from_str;

#[derive(Deserialize)]
struct Record {
    level: String,
    count: u32,
}

let record: Record = from_str("level=info count=3").unwrap();
assert_eq!(record.level, "info");
assert_eq!(record.count, 3);
```

## Attribution

Ported from [pamburus/hl](https://github.com/pamburus/hl/tree/a7f762aaf71fe3ac0ff3c57a37b53b77ad289c21/crates/serde-logfmt).
The included MIT license retains the upstream copyright notice.

[package-img]: https://img.shields.io/crates/v/serde-logfmt.svg
[package-url]: https://crates.io/crates/serde-logfmt

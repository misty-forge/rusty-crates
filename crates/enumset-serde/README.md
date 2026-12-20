# enumset-serde

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fenumset-serde.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Deserialize an [enumset](https://crates.io/crates/enumset) from a Serde
sequence or a comma-separated string. The same field can accept either
representation. The data format must support `deserialize_any`.

```rust
use enumset::{EnumSet, EnumSetType};
use serde::Deserialize;

#[derive(Debug, Deserialize, EnumSetType)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Read,
    Write,
}

#[derive(Deserialize)]
struct Config {
    #[serde(deserialize_with = "enumset_serde::deserialize")]
    modes: EnumSet<Mode>,
}

let config: Config = serde_json::from_str(r#"{"modes":"read, write"}"#)?;
assert_eq!(config.modes, Mode::Read | Mode::Write);
# Ok::<(), serde_json::Error>(())
```

An empty sequence gives an empty set. Repeated values are merged. Each
comma-separated item is trimmed and passed to the enum's deserializer, which
determines whether empty or unknown items are valid.

[package-img]: https://img.shields.io/crates/v/enumset-serde.svg
[package-url]: https://crates.io/crates/enumset-serde

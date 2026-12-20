# enumset-serde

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

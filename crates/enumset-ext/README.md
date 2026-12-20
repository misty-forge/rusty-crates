# enumset-ext

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fenumset-ext.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Additional set operations and conversions for
[enumset](https://crates.io/crates/enumset).

```rust
use enumset::EnumSetType;
use enumset_ext::EnumSetExt;

#[derive(Debug, EnumSetType)]
enum Mode {
    Read,
    Write,
}

let modes = Mode::Read | Mode::Write;
assert!(modes.includes(Mode::Read.into()));
assert!(modes.intersects(Mode::Write.into()));

let read_only: enumset::EnumSet<_> = Mode::Read.into();
assert!(!read_only.includes(modes));
assert!(read_only.intersects(modes));
assert!(!read_only.intersects(Mode::Write.into()));
```

`convert::str::EnumSet<T>` wraps `enumset::EnumSet<T>`. It parses
comma-separated values when `T` implements `FromStr` and formats them when
`T` implements `Display`. Parsing trims whitespace around each value and
merges duplicates. Each item, including an empty one, must be accepted by
`T::from_str`.

- The `clap` feature adds `EnumSet::clap_parser()` for command-line arguments.
- The `serde` feature lets the wrapper deserialize from either a sequence or a
  comma-separated string using `enumset-serde`.

[package-img]: https://img.shields.io/crates/v/enumset-ext.svg
[package-url]: https://crates.io/crates/enumset-ext

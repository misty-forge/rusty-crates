# clap-color-print

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fclap-color-print.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Use [color-print] markup in [clap] argument help written as Rust doc comments.

Add `clap` with its `derive` feature, `color-print`, and `clap-color-print`
to your application's dependencies.

```rust
use clap::Parser;
use clap_color_print::styled_help;

#[styled_help]
#[derive(Parser)]
struct Cli {
    /// Enable <g>verbose</> output.
    #[arg(long)]
    verbose: bool,
}
```

Place `#[styled_help]` above the clap derive. The macro processes argument fields
in named structs. Use the shorthand closing tag `</>` to opt into color-print
markup in a field's doc comments. The first paragraph becomes short help, with
its final period trimmed, and the full text becomes long help. Fields with
explicit `help` or `long_help` settings keep their existing help.

The generated code uses `color_print::cstr!` from your application's dependencies.

[clap]: https://crates.io/crates/clap
[color-print]: https://crates.io/crates/color-print
[package-img]: https://img.shields.io/crates/v/clap-color-print.svg
[package-url]: https://crates.io/crates/clap-color-print

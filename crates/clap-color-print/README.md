# clap-color-print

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

Ported from [hl's styled-help crate][hl] under the MIT license.

[clap]: https://crates.io/crates/clap
[color-print]: https://crates.io/crates/color-print
[hl]: https://github.com/pamburus/hl/tree/4f3abc8edb1d3d4b1ae61788a4b0f7c18ae20c62/crates/styled-help

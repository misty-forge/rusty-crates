# pagepipe

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fpagepipe.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Start a pager with writable stdin and inherited stdout and stderr. Supply
explicit arguments and child environment variables, or resolve the command
from `PAGER` with an optional application-specific override. The caller
decides when to page, including when stdout is redirected.

```rust
use pagepipe::Pager;
use std::io::{self, Write};

fn show_report(report: &str) -> io::Result<()> {
    let mut pager = Pager::custom(["less", "-R"])
        .with_env_var("LESSCHARSET", "UTF-8")
        .start()
        .expect("an explicit command always yields a launch result")?;
    writeln!(pager, "{report}")?;
    Ok(())
}
```

Dropping the writer closes stdin and normally waits for the child. Use
`detach_process` to move the child handle to a monitoring thread and collect
its exit status while the writer remains available. If the pager waits for
EOF, close the writer before explicitly waiting on the same thread. Dropping
the child handle first returns cleanup to the writer.

Original implementation by Pavel Ivanov in [hl](https://github.com/pamburus/hl/tree/a7f762aaf71fe3ac0ff3c57a37b53b77ad289c21/crates/pager)
under the MIT license.

[package-img]: https://img.shields.io/crates/v/pagepipe.svg
[package-url]: https://crates.io/crates/pagepipe

# clap-settings-derive

[![crates.io][package-img]][package-url]
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2Fclap-settings-derive.json)](https://coveralls.io/github/misty-forge/rusty-crates)

Use application settings as defaults for clap arguments and apply parsed values
back to the settings fields you bind.

## Try it

Create a binary crate with `cargo new --bin export-demo`. Once version
`0.1.0` is on crates.io, add these dependencies to its `Cargo.toml`.

```toml
[dependencies]
clap = { version = "4.6", features = ["derive", "string"] }
clap-settings-derive = "0.1.0"
```

Save this as `src/main.rs`. The export command takes its worker count and format
from settings. A CLI override updates the bound worker count in memory. The
format and optional profile apply to the current invocation.

```rust
use clap::{CommandFactory, FromArgMatches, Parser};
use clap_settings_derive::SettingsBindings;

struct ExportSettings {
    jobs: u16,
    format: String,
    profile: Option<String>,
}

#[derive(Parser, SettingsBindings)]
#[settings(type = ExportSettings)]
struct ExportArgs {
    #[arg(long, id = "jobs")]
    #[settings(bind = jobs)]
    jobs: u16,

    #[arg(long, id = "format")]
    #[settings(default = settings.format)]
    format: String,

    #[arg(long, id = "profile")]
    #[settings(optional = settings.profile.as_ref())]
    profile: Option<String>,
}

fn main() {
    // A real application can load these values from its configuration file.
    let mut settings = ExportSettings {
        jobs: 4,
        format: "json".into(),
        profile: Some("standard".into()),
    };

    let matches = ExportArgs::apply_defaults(ExportArgs::command(), &settings).get_matches();
    let args = ExportArgs::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    args.patch_bound_settings(&mut settings);

    println!(
        "Exporting {} with {} workers (profile: {})",
        args.format,
        settings.jobs,
        args.profile.as_deref().unwrap_or("none"),
    );
}
```

```text
$ cargo run --quiet
Exporting json with 4 workers (profile: standard)

$ cargo run --quiet -- --jobs 8 --format csv
Exporting csv with 8 workers (profile: standard)
```

## Field annotations

Each field with a `#[settings(...)]` annotation needs an explicit clap ID,
such as `#[arg(long, id = "jobs")]`.

### Bind a setting

```rust
#[settings(bind = jobs)]
```

If you omit `--jobs`, clap uses `settings.jobs`. After parsing,
`patch_bound_settings` copies the parsed count back into `settings.jobs`.

A binding can also target a nested field, for example
`#[settings(bind = export.jobs)]`. Both types must implement `Clone`, and
the argument type must implement `ToString` for the clap default. If the
types differ, each must implement `From` for the other.

### Set a default for this run

```rust
#[settings(default = settings.format)]
```

If you omit `--format`, clap uses `settings.format`. A supplied value
overrides the default in `args.format` for the current run.

### Set a default only when one is configured

```rust
#[settings(optional = settings.profile.as_ref())]
```

If you omit `--profile`, clap uses the configured profile when present.
Without either value, `args.profile` is `None`.

[package-img]: https://img.shields.io/crates/v/clap-settings-derive.svg
[package-url]: https://crates.io/crates/clap-settings-derive

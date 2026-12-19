default:
    @just --list

setup:
    cargo install --locked cargo-nextest cargo-hack cargo-llvm-cov cargo-deny cargo-semver-checks
    rustup component add llvm-tools-preview

fmt:
    cargo fmt --all
    tombi format

lint:
    cargo clippy --locked --workspace --all-targets -- -D warnings

test package="":
    cargo nextest run --no-tests warn --locked {{if package == "" { "--workspace" } else { "-p " + quote(package) }}}
    cargo test --locked --doc {{if package == "" { "--workspace" } else { "-p " + quote(package) }}}

doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps

catalog:
    cargo run --locked -q -p workspace-catalog

check:
    cargo fmt --all --check
    tombi format --check
    cargo run --locked -q -p workspace-catalog -- --check
    just lint
    just test

features:
    cargo hack check --locked --workspace --each-feature

audit:
    cargo deny check

coverage:
    cargo llvm-cov --workspace --locked --lcov --output-path target/lcov.info

ci: check features doc audit

new name:
    #!/usr/bin/env bash
    set -euo pipefail
    name={{quote(name)}}
    [[ "$name" =~ ^[a-z][a-z0-9_-]*$ ]] || { echo "Expected a lowercase crate name" >&2; exit 1; }
    dir="crates/$name"
    cargo new --lib --vcs none "$dir"
    sed -i.bak '/^\[package\]$/a\
    publish = false\
    description = ""
    ' "$dir/Cargo.toml"
    rm "$dir/Cargo.toml.bak"
    printf '# %s\n' "$name" > "$dir/README.md"
    printf '//! %s\n' "$name" > "$dir/src/lib.rs"
    cp LICENSE "$dir/LICENSE"
    cargo check -p "$name"
    tombi format Cargo.toml "$dir/Cargo.toml"

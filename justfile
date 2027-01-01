set default-list
set positional-arguments
set shell := ["cargo", "run", "--quiet", "--locked", "--manifest-path", "tools/tasks/Cargo.toml", "--"]

# Install the developer tools and Rust coverage component.
setup:
    @setup

# Format Rust source and TOML files.
fmt:
    @fmt

# Run Clippy and Tombi lint checks with warnings treated as errors.
lint:
    @lint

# Run tests and doctests for the workspace or a named package.
test package="":
    @test

# Build workspace documentation and treat warnings as errors.
doc:
    @doc

# Regenerate the crate catalog in the workspace README.
catalog:
    @catalog

# Resolve the version markers in the READMEs of crates whose version changed since a commit or branch.
readme-versions base="origin/main":
    @readme-versions

# Check the version markers in crate READMEs against the merge base with a commit or branch.
readme-versions-check base="origin/main":
    @readme-versions-check

# List publishable Cargo workspace packages.
list:
    @list

# Verify a crate's package for crates.io.
publish-check package:
    @publish-check

# Publish a crate to crates.io using Cargo credentials.
publish package:
    @publish

# Check formatting and the catalog, then run lint and tests.
check: fmt-check catalog-check lint test

# Check each Cargo feature individually.
features:
    @features

# Check dependency advisories, licenses, and sources.
audit:
    @audit

# Generate a workspace LCOV report in target/lcov.info.
coverage:
    @coverage

# List uncovered lines changed in the working tree since its merge base with a commit or branch.
uncovered base="origin/main":
    @uncovered

# Check a package for breaking API changes against its published version.
semver package:
    @semver

# Run all benchmarks of a crate or a named one, as in `just bench wildtext comparison`.
bench package name="":
    @bench

# Compare the instruction counts of the affected crates with those of the base (needs uv, and Docker outside Linux).
perf-gate *options:
    @perf-gate

# Run the checks, feature matrix, documentation build, and dependency audit.
ci: check features doc audit

# Scaffold a private library crate and register it in the workspace.
new package:
    @new

# Check formatting without changing files.
[private]
fmt-check:
    @fmt-check

# Check that the README catalog is up to date.
[private]
catalog-check:
    @catalog-check

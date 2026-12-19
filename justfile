set default-list
set positional-arguments
set shell := ["cargo", "run", "--quiet", "--locked", "--manifest-path", "tools/tasks/Cargo.toml", "--"]

setup:
    @setup

fmt:
    @fmt

lint:
    @lint

test package="":
    @test

doc:
    @doc

catalog:
    @catalog

# Verify a crate's package for crates.io.
publish-check package:
    @publish-check

# Publish a crate to crates.io using Cargo credentials.
publish package:
    @publish

check: fmt-check catalog-check lint test

features:
    @features

audit:
    @audit

coverage:
    @coverage

semver package:
    @semver

ci: check features doc audit

new package:
    @new

[private]
fmt-check:
    @fmt-check

[private]
catalog-check:
    @catalog-check

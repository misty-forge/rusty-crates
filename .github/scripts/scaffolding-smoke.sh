#!/usr/bin/env bash
set -euo pipefail

# Exercise an isolated workspace even after public crates are added.
repository=$(git rev-parse --show-toplevel)
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
git archive HEAD Cargo.lock justfile README.md LICENSE tools crates/wildtext/README.md \
    .github/fixtures/scaffolding/workspace.toml |
    tar -x -C "$fixture"
mv "$fixture/.github/fixtures/scaffolding/workspace.toml" "$fixture/Cargo.toml"
cd "$fixture"
# Refresh the archived lockfile for the fixture's reduced workspace.
cargo check -p workspace-tasks
listing=$(just)
printf '%s\n' "$listing" | grep -E '^    new package[[:space:]]+#'
printf '%s\n' "$listing" | grep -E '^    test package=""[[:space:]]+#'
just new smoke-test-crate
check_readme_badges() {
    local name=$1 readme=$2
    printf '%s\n' "# $name" '' '[![crates.io][package-img]][package-url]' \
        "[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmisty-forge%2Frusty-crates%2Fcoverage-badges%2F$name.json)](https://coveralls.io/github/misty-forge/rusty-crates)" |
        diff -u - <(head -n 4 "$readme")
    grep -Fx "[package-img]: https://img.shields.io/crates/v/$name.svg" "$readme"
    grep -Fx "[package-url]: https://crates.io/crates/$name" "$readme"
}
check_readme_badges smoke-test-crate crates/smoke-test-crate/README.md
check_readme_badges wildtext crates/wildtext/README.md
grep -Fx '//! smoke-test-crate' crates/smoke-test-crate/src/lib.rs
cmp LICENSE crates/smoke-test-crate/LICENSE
metadata() { cargo metadata --format-version 1 --no-deps; }
metadata | jq -e '.packages[] | select(.name == "smoke-test-crate" and .publish == [] and .rust_version == null and .edition == "2024")'
if metadata | jq -ce -f "$repository/.github/msrv-matrix.jq" > msrv.out 2> msrv.err; then
    exit 1
fi
test ! -s msrv.out
grep -F 'missing package.rust-version: smoke-test-crate' msrv.err
# Selecting the smoke package must exclude both kinds of tests in its sibling.
just new unselected-crate
cat > crates/unselected-crate/src/lib.rs <<'EOF'
//! Tests that must not run when selecting another package.
//!
//! ```
//! panic!("unselected doctest ran");
//! ```

#[test]
fn unselected_test() {
    panic!("unselected unit test ran");
}
EOF
just test smoke-test-crate
assert_test_failure() {
    if CARGO_TERM_COLOR=never just test unselected-crate > unselected-test.log 2>&1; then
        cat unselected-test.log
        return 1
    fi
    cat unselected-test.log
    grep -Eq "^[[:space:]]*$1[[:space:]]*$" unselected-test.log
}
# Check both failure paths independently using the same package.
unselected_lib=crates/unselected-crate/src/lib.rs
sed -i.bak '/^\/\/!/d' "$unselected_lib"
assert_test_failure 'unselected unit test ran'
grep -Fq 'Nextest run ID' unselected-test.log
mv "$unselected_lib.bak" "$unselected_lib"
sed -i.bak '/panic!("unselected unit test ran");/d' "$unselected_lib"
assert_test_failure 'unselected doctest ran'
public() { metadata | jq -f "$repository/.github/public.jq"; }
test "$(public)" = false
just catalog
cp README.md before
sed -i.bak '/^publish.workspace/d' crates/smoke-test-crate/Cargo.toml
test "$(public)" = true
if cargo run --locked -p workspace-catalog -- --check; then exit 1; fi
cmp README.md before
just catalog
grep -F '(crates/smoke-test-crate)' README.md
cargo run --locked -p workspace-catalog -- --check

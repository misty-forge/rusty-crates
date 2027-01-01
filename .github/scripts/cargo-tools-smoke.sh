#!/usr/bin/env bash
set -euo pipefail

fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export REAL_CARGO
REAL_CARGO=$(rustup which cargo)
export TOOL_STATE="$fixture/state"
mkdir -p "$fixture/bin" "$TOOL_STATE"

cat > "$fixture/bin/cargo" <<'MOCK'
#!/bin/sh
case "$1" in
    run)
        exec "$REAL_CARGO" "$@"
        ;;
    metadata)
        if [ "${FAIL_METADATA:-}" = 1 ]; then
            echo 'stub metadata error' >&2
            exit 43
        fi
        printf '%s\n' '{"packages":[{"name":"public-z","publish":null},{"name":"private","publish":[]},{"name":"public-a","publish":["crates-io"]},{"name":"example-crate","publish":[]}],"workspace_root":"."}'
        ;;
    publish)
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        ;;
    fmt)
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        [ "${FAIL_FMT:-}" != 1 ] || exit 42
        ;;
    install)
        [ "$*" = 'install --locked cargo-binstall' ] || exit 90
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        [ "${FAIL_INSTALL:-}" != cargo-binstall ] || exit 41
        [ "${HIDE_INSTALL:-}" != cargo-binstall ] || exit 0
        touch "$TOOL_STATE/binstall.installed"
        ;;
    binstall)
        test -e "$TOOL_STATE/binstall.installed" || exit 91
        if [ "$*" = 'binstall -V' ]; then
            exit 0
        fi
        [ "$#" = 6 ] || exit 90
        [ "$2 $4 $5" = '--no-confirm --disable-strategies compile' ] || exit 90
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        [ "${FAIL_INSTALL:-}" != "$6" ] || exit 41
        [ "${HIDE_INSTALL:-}" != "$6" ] || exit 0
        tool=${6#cargo-}
        if [ -e "$TOOL_STATE/$tool.tracked" ] && [ "$3" != --force ]; then
            exit 0
        fi
        touch "$TOOL_STATE/$tool.tracked" "$TOOL_STATE/$tool.installed"
        ;;
    deny|hack|llvm-cov|nextest|semver-checks)
        if [ "$2" = --version ]; then
            test -e "$TOOL_STATE/$1.installed"
        else
            test -e "$TOOL_STATE/$1.installed" || exit 91
            if [ "$1" = llvm-cov ]; then
                test -e "$TOOL_STATE/llvm-tools.installed" || exit 94
            fi
            printf '%s\n' "$*" >> "$TOOL_STATE/calls"
            [ "${FAIL_TOOL_RUN:-}" != "$1" ] || exit 45
        fi
        ;;
    test)
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        ;;
    *) exit 92 ;;
esac
MOCK

cat > "$fixture/bin/rustup" <<'MOCK'
#!/bin/sh
case "$*" in
    'component list --installed')
        if [ -e "$TOOL_STATE/llvm-tools.installed" ]; then
            echo llvm-tools-test-target
        fi
        ;;
    'component add llvm-tools-preview')
        printf '%s\n' "$*" >> "$TOOL_STATE/calls"
        [ "${FAIL_LLVM_TOOLS:-}" != 1 ] || exit 46
        touch "$TOOL_STATE/llvm-tools.installed"
        ;;
    *) exit 93 ;;
esac
MOCK

cat > "$fixture/bin/tombi" <<'MOCK'
#!/bin/sh
[ "$1" = format ] || exit 95
printf 'tombi %s\n' "$*" >> "$TOOL_STATE/calls"
[ "${FAIL_TOMBI:-}" != 1 ] || exit 44
MOCK

chmod +x "$fixture/bin/cargo" "$fixture/bin/rustup" "$fixture/bin/tombi"
export PATH="$fixture/bin:$PATH"

just publish-check example-crate
just publish example-crate
printf '%s\n' \
    'publish --locked --registry crates-io --dry-run --package example-crate' \
    'publish --locked --registry crates-io --package example-crate' > "$fixture/expected-publish"
diff -u "$fixture/expected-publish" "$TOOL_STATE/calls"
: > "$TOOL_STATE/calls"

if ! just list > "$fixture/list.out" 2> "$fixture/list.err"; then
    cat "$fixture/list.err" >&2
    exit 1
fi
cat "$fixture/list.err" >&2
printf '%s\n' public-a public-z > "$fixture/expected-list"
diff -u "$fixture/expected-list" "$fixture/list.out"
# Cargo can emit diagnostics even on success. Only the task runner's echo is unwanted.
if grep -Fq 'cargo run --locked -q -p workspace-catalog -- --list' "$fixture/list.err"; then
    echo 'Unexpected catalog command echo from just list' >&2
    exit 1
fi
if FAIL_METADATA=1 just list > "$fixture/list.out" 2> "$fixture/list.err"; then
    echo 'Expected a failed metadata query to stop the package listing'
    exit 1
fi
test ! -s "$fixture/list.out"
grep -F 'stub metadata error' "$fixture/list.err"

assert_installed_once() {
    test "$(grep -Fxc 'install --locked cargo-binstall' "$TOOL_STATE/calls")" = 1
    for package in cargo-deny cargo-hack cargo-llvm-cov cargo-semver-checks cargo-nextest; do
        test "$(grep -Fxc "binstall --no-confirm --force --disable-strategies compile $package" "$TOOL_STATE/calls")" = 1
    done
    test "$(grep -Fxc 'component add llvm-tools-preview' "$TOOL_STATE/calls")" = 1
}

expected_check=$(printf '%s\n' fmt-check catalog-check lint test)
test "$(just --dry-run check 2>&1)" = "$expected_check"
if FAIL_FMT=1 just check; then
    echo 'Expected failed formatting to stop check'
    exit 1
fi
test "$(cat "$TOOL_STATE/calls")" = 'fmt --all --check'
: > "$TOOL_STATE/calls"

just fmt
if FAIL_TOMBI=1 just fmt-check; then
    echo 'Expected failed TOML formatting check to fail the recipe'
    exit 1
fi
printf '%s\n' 'fmt --all' 'tombi format' 'fmt --all --check' 'tombi format --check' > "$fixture/expected-fmt"
diff -u "$fixture/expected-fmt" "$TOOL_STATE/calls"
: > "$TOOL_STATE/calls"

if FAIL_INSTALL=cargo-binstall just audit; then
    echo 'Expected a failed Binstall bootstrap to stop the audit'
    exit 1
fi
test "$(cat "$TOOL_STATE/calls")" = 'install --locked cargo-binstall'
: > "$TOOL_STATE/calls"

touch "$TOOL_STATE/binstall.installed"
if FAIL_INSTALL=cargo-deny just audit; then
    echo 'Expected a failed installation to stop the audit'
    exit 1
fi
if grep -Fxq 'deny check' "$TOOL_STATE/calls"; then
    echo 'Unexpected audit after a failed installation'
    exit 1
fi
test "$(cat "$TOOL_STATE/calls")" = 'binstall --no-confirm --force --disable-strategies compile cargo-deny'
rm "$TOOL_STATE/binstall.installed"
: > "$TOOL_STATE/calls"

just audit > "$fixture/audit.log" 2>&1
grep -Fx 'cargo deny check' "$fixture/audit.log"
if grep -Fxq 'audit' "$fixture/audit.log"; then exit 1; fi
just features
just coverage
just semver clap-settings-derive
just test clap-settings-derive
just setup

assert_installed_once
grep -Fx 'hack check --locked --workspace --each-feature' "$TOOL_STATE/calls"
grep -Fx 'llvm-cov --workspace --locked --exclude-from-report workspace-tasks --exclude-from-report workspace-catalog --exclude-from-report workspace-readme-versions --lcov --output-path target/lcov.info' "$TOOL_STATE/calls"
grep -Fx 'semver-checks -p clap-settings-derive' "$TOOL_STATE/calls"
grep -Fx 'nextest run --no-tests warn --locked -p clap-settings-derive' "$TOOL_STATE/calls"
grep -Fx 'test --locked --doc -p clap-settings-derive' "$TOOL_STATE/calls"

export TOOL_STATE="$fixture/setup-state"
mkdir "$TOOL_STATE"
just setup
just setup
assert_installed_once

export TOOL_STATE="$fixture/unavailable-state"
mkdir "$TOOL_STATE"
for entry in 'audit cargo-binstall' 'audit cargo-deny' 'setup cargo-nextest'; do
    read -r recipe tool <<< "$entry"
    if HIDE_INSTALL="$tool" just "$recipe" > "$fixture/unavailable.log" 2>&1; then
        echo "Expected $recipe to fail when $tool cannot run after installation"
        exit 1
    fi
    grep -F "installed $tool" "$fixture/unavailable.log"
    grep -F 'bin directory is on PATH' "$fixture/unavailable.log"
done

export TOOL_STATE="$fixture/repair-state"
mkdir "$TOOL_STATE"
touch "$TOOL_STATE/deny.tracked"
just audit
grep -Fx 'binstall --no-confirm --force --disable-strategies compile cargo-deny' "$TOOL_STATE/calls"
grep -Fx 'deny check' "$TOOL_STATE/calls"

export TOOL_STATE="$fixture/already-installed-state"
mkdir "$TOOL_STATE"
touch "$TOOL_STATE/deny.installed"
FAIL_INSTALL=cargo-binstall just audit
test "$(cat "$TOOL_STATE/calls")" = 'deny check'

export TOOL_STATE="$fixture/nextest-failure-state"
mkdir "$TOOL_STATE"
touch "$TOOL_STATE/nextest.installed"
if FAIL_TOOL_RUN=nextest just test clap-settings-derive; then
    echo 'Expected failed Nextest to stop the test recipe'
    exit 1
fi
test "$(cat "$TOOL_STATE/calls")" = 'nextest run --no-tests warn --locked -p clap-settings-derive'

export TOOL_STATE="$fixture/llvm-tools-failure-state"
mkdir "$TOOL_STATE"
if FAIL_LLVM_TOOLS=1 just coverage; then
    echo 'Expected failed LLVM component installation to stop coverage'
    exit 1
fi
test "$(cat "$TOOL_STATE/calls")" = 'component add llvm-tools-preview'

#!/usr/bin/env bash
set -euo pipefail

publisher="$PWD/.github/scripts/publish-coverage-badges.sh"
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
git init -q --bare "$fixture/remote"
git init -q -b main "$fixture/work"
mkdir "$fixture/reports"
printf '{"message":"90.00%%"}\n' > "$fixture/reports/example.json"
printf 'SF:src/lib.rs\nend_of_record\n' > "$fixture/reports/example.lcov"

cd "$fixture/work"
git config user.name 'Coverage test'
git config user.email 'coverage-test@example.com'
git remote add origin "$fixture/remote"
git commit --allow-empty -qm initial
git push -q origin main
export GITHUB_SHA=$(git rev-parse HEAD)

export GITHUB_OUTPUT="$fixture/output"

badge_tip() {
    git ls-remote --exit-code origin refs/heads/coverage-badges | cut -f1
}

run_publisher() {
    : > "$GITHUB_OUTPUT"
    bash "$publisher" "$fixture/reports"
}

run_publisher
test "$(cat "$GITHUB_OUTPUT")" = published=true
first=$(badge_tip)
test "$(git ls-tree --name-only "$first")" = example.json
test "$(git show "${first}:example.json")" = '{"message":"90.00%"}'
run_publisher
test "$(cat "$GITHUB_OUTPUT")" = published=true
test "$(badge_tip)" = "$first"

git commit --allow-empty -qm newer
git push -q origin main
cp "$fixture/reports/example.json" "$fixture/original.json"
printf '{"message":"91.00%%"}\n' > "$fixture/reports/example.json"
run_publisher
test ! -s "$GITHUB_OUTPUT"
mv "$fixture/original.json" "$fixture/reports/example.json"
test "$(badge_tip)" = "$first"

export GITHUB_SHA=$(git rev-parse HEAD)
run_publisher
test "$(cat "$GITHUB_OUTPUT")" = published=true
second=$(badge_tip)
test "$(git rev-parse "$second^")" = "$first"
test "$(git rev-parse "$second^{tree}")" = "$(git rev-parse "$first^{tree}")"
test -z "$(git status --porcelain)"

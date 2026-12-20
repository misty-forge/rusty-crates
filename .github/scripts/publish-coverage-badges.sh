#!/usr/bin/env bash
set -euo pipefail

coverage_dir=$1
badge_ref=refs/heads/coverage-badges
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT

mkdir "$scratch/badges"
cp -- "$coverage_dir"/*.json "$scratch/badges/"
export GIT_INDEX_FILE="$scratch/index"
git --work-tree="$scratch/badges" add --all
tree=$(git write-tree)
message="Update crate coverage for $GITHUB_SHA"

# Badge snapshots share a branch. Retry a race without replacing another run's commit.
for attempt in 1 2 3; do
    parent=$(git ls-remote origin "$badge_ref" | cut -f1)
    parents=()
    if [[ -n "$parent" ]]; then
        git fetch --no-tags origin "$parent"
        # Record each successful source revision even if the JSON is identical.
        if [[ $(git show -s --format=%s "$parent") == "$message" && $(git rev-parse "$parent^{tree}") == "$tree" ]]; then
            echo "published=true" >> "$GITHUB_OUTPUT"
            exit 0
        fi
        parents=(-p "$parent")
    fi

    # Check main after reading the badge tip. If main advances between this check
    # and the push, this snapshot can still land, but the lease prevents it from
    # replacing any newer snapshot already published to the badge branch.
    main=$(git ls-remote --exit-code origin refs/heads/main | cut -f1)
    if [[ "$main" != "$GITHUB_SHA" ]]; then
        echo "Skipping badges for superseded main revision $GITHUB_SHA"
        exit 0
    fi

    commit=$(git -c user.name='github-actions[bot]' \
        -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
        commit-tree "$tree" "${parents[@]}" -m "$message")
    if git push --force-with-lease="$badge_ref:$parent" origin "$commit:$badge_ref"; then
        echo "published=true" >> "$GITHUB_OUTPUT"
        exit 0
    fi
done

echo "Could not publish coverage badges after $attempt attempts" >&2
exit 1

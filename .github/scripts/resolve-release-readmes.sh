#!/usr/bin/env bash
set -euo pipefail

# Resolves the version markers in crate READMEs on a release branch that release-plz created from GITHUB_SHA.
branch=$1

git fetch --quiet origin "refs/heads/$branch"
head=$(git rev-parse FETCH_HEAD)
git checkout --quiet --detach "$head"
cargo run --locked --quiet -p workspace-readme-versions -- update "$GITHUB_SHA"

additions='[]'
while IFS= read -r -d '' path; do
    additions=$(jq -c --arg path "$path" --rawfile contents "$path" \
        '. + [{path: $path, contents: ($contents | @base64)}]' <<< "$additions")
done < <(git diff --name-only -z)
if [[ "$additions" == '[]' ]]; then
    echo "No versions to resolve on $branch"
    exit
fi

# GitHub signs commits created through this API. The expected head rejects a branch that changed meanwhile.
# release-plz keeps updating the same pull request, since it ignores commits by bots.
# shellcheck disable=SC2016 # GraphQL variables
query='mutation($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { url } } }'
jq -n --arg query "$query" --arg repository "$GITHUB_REPOSITORY" --arg branch "$branch" --arg head "$head" \
    --argjson additions "$additions" '{
        query: $query,
        variables: {input: {
            branch: {repositoryNameWithOwner: $repository, branchName: $branch},
            expectedHeadOid: $head,
            message: {headline: "chore: resolve versions in crate READMEs"},
            fileChanges: {additions: $additions}
        }}
    }' | gh api graphql --input - --jq .data.createCommitOnBranch.commit.url

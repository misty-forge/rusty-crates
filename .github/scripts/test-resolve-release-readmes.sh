#!/usr/bin/env bash
set -euo pipefail

# Git exports variables such as GIT_DIR to hooks and to `git rebase --exec`. They would redirect the commands below to
# the caller's repository.
# shellcheck disable=SC2046 # one variable name per word
unset $(git rev-parse --local-env-vars)
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

resolver="$PWD/.github/scripts/resolve-release-readmes.sh"
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
mkdir "$fixture/bin"
cat > "$fixture/bin/gh" <<'GH'
#!/usr/bin/env bash
set -e
test "$*" = 'api graphql --input - --jq .data.createCommitOnBranch.commit.url'
cat > "$REQUEST"
GH
# Stand in for the tool, which has its own tests.
cat > "$fixture/bin/cargo" <<'CARGO'
#!/usr/bin/env bash
set -e
test "$*" = "run --locked --quiet -p workspace-readme-versions -- update $GITHUB_SHA"
sed -i.bak 's/NEXT/é 0.2.0/' README.md
rm README.md.bak
CARGO
chmod +x "$fixture/bin/gh" "$fixture/bin/cargo"
export PATH="$fixture/bin:$PATH" REQUEST="$fixture/request.json" GITHUB_REPOSITORY=owner/repo

git init -q --bare "$fixture/remote"
git init -q -b main "$fixture/work"
cd "$fixture/work"
git config user.name 'Release test'
git config user.email 'release-test@example.com'
git remote add origin "$fixture/remote"
echo NEXT > README.md
git add README.md
git commit -qm initial
export GITHUB_SHA=$(git rev-parse HEAD)
git switch -qc release-plz-test
git commit -q --allow-empty -m release
git push -q origin main release-plz-test
release=$(git rev-parse HEAD)
git switch -q main

bash "$resolver" release-plz-test
jq -e --arg head "$release" '.variables.input
    | .expectedHeadOid == $head
    and .branch == {repositoryNameWithOwner: "owner/repo", branchName: "release-plz-test"}
    and (.fileChanges.additions | length == 1 and .[0].path == "README.md"
        and (.[0].contents | @base64d) == "é 0.2.0\n")' "$REQUEST"

# A resolved branch needs no commit.
rm "$REQUEST"
git commit -qam resolved
git push -q origin HEAD:release-plz-test
git switch -q main
bash "$resolver" release-plz-test
test ! -e "$REQUEST"

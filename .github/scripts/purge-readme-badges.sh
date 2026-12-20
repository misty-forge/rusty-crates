#!/usr/bin/env bash
set -euo pipefail

case "$1" in
    coverage)
        pattern='https://coveralls\.io/[^"]+/badge\.svg|https://img\.shields\.io/endpoint\?url=[^"]*%2Fcoverage-badges%2F'
        ;;
    release)
        pattern='https://img\.shields\.io/crates/v/'
        ;;
    *)
        echo "Expected coverage or release badge type" >&2
        exit 2
        ;;
esac

# The catalog uses the same image URLs as the crate READMEs, so their Camo URLs are shared.
urls=$(gh api -H 'Accept: application/vnd.github.html+json' \
    "repos/$GITHUB_REPOSITORY/readme" -X GET -f "ref=$GITHUB_SHA" |
    { grep -Eo '<img [^>]+>' || test "$?" -eq 1; } |
    sed -nE "\@data-canonical-src=\"($pattern)@s/.* src=\"(https:\/\/camo\.githubusercontent\.com\/[0-9a-f]+\/[0-9a-f]+)\".*/\1/p" |
    sort -u)

if [[ -z "$urls" ]]; then
    echo "No Camo URLs found for $1 badges" >&2
    exit 1
fi

status=0
while IFS= read -r url; do
    curl --fail --silent --show-error --max-time 30 --request PURGE "$url" || status=1
done <<< "$urls"
exit "$status"

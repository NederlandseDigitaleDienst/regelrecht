#!/usr/bin/env bash
# Puts the files in ASSETS_DIR on the GitHub release of TAG, each with a
# `<name>.sha256` next to it. Called by .github/workflows/release-engine.yml.
#
# A published asset is never replaced: someone may already have pinned its
# hash. The release can exist before this script runs, because a pushed tag
# starts the workflow as it was on the tagged commit, and that version may
# publish assets of its own without a hash. For an asset that is already there,
# the sha256 is that of the published file, not of the one just built.
#
# A release this script creates stays a draft until everything is on it. When
# the script stops halfway, running it again adds what is missing.
set -uo pipefail

: "${REPO:?REPO is required}"
: "${TAG:?TAG is required}"
: "${COMMIT:?COMMIT is required}"
: "${RUN_ID:?RUN_ID is required}"
: "${ASSETS_DIR:?ASSETS_DIR is required}"

work=$(mktemp -d "${TMPDIR:-/tmp}/publish-engine-release.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

fail() {
    echo "::error title=Engine release::$1"
    exit 1
}
gh_error() { tr '\n' ' ' <"$work/stderr"; }

release_json() {
    gh release view "$TAG" -R "$REPO" --json isDraft,assets 2>"$work/stderr"
}

# The state of asset $1: `uploaded`, `starter` (an upload that broke off), or
# empty when the release does not have it.
asset_state() {
    jq -r --arg name "$1" '.assets[] | select(.name == $name) | .state' <<<"$release"
}

# Upload $1, unless a complete asset of that name is on the release.
upload() {
    local name
    name=$(basename "$1")
    case "$(asset_state "$name")" in
    uploaded) return 0 ;;
    '') ;;
    *)
        gh release delete-asset "$TAG" "$name" -R "$REPO" --yes 2>"$work/stderr" ||
            fail "The incomplete asset $name could not be deleted. Error: $(gh_error)"
        ;;
    esac
    gh release upload "$TAG" "$1" -R "$REPO" 2>"$work/stderr" ||
        fail "$name could not be uploaded. Error: $(gh_error)"
    echo "uploaded: $name"
}

download() {
    gh release download "$TAG" -R "$REPO" --pattern "$1" --dir "$work/published" 2>"$work/stderr" ||
        fail "The published $1 could not be downloaded. Error: $(gh_error)"
}

shopt -s nullglob
files=("$ASSETS_DIR"/*)
[ ${#files[@]} -gt 0 ] || fail "There are no files in $ASSETS_DIR."

tagged=$(gh api "repos/$REPO/commits/refs/tags/$TAG" --jq .sha 2>"$work/stderr") ||
    fail "The commit of $TAG could not be read. Error: $(gh_error)"
[ "$tagged" = "$COMMIT" ] ||
    fail "$TAG is on $tagged, but these assets were built from $COMMIT."

# Not only the run of the pushed tag: the older workflow also publishes when
# someone starts it by hand with the tag as its ref.
busy=$(gh run list -R "$REPO" --workflow release-engine.yml --branch "$TAG" \
    --json databaseId,status 2>"$work/stderr") ||
    fail "The runs for $TAG could not be read. Error: $(gh_error)"
busy=$(jq -r --arg own "$RUN_ID" \
    '[.[] | select(.status != "completed" and (.databaseId | tostring) != $own) | .databaseId] | join(", ")' \
    <<<"$busy") || fail "The list of runs for $TAG is not the expected JSON."
[ -z "$busy" ] ||
    fail "Another run on $TAG is not finished ($busy) and may write to the same release. Wait for it, then rerun this job."

if ! release=$(release_json); then
    grep -q 'release not found' "$work/stderr" ||
        fail "The release of $TAG could not be read. Error: $(gh_error)"
    gh release create "$TAG" -R "$REPO" --verify-tag --draft --title "$TAG" --generate-notes \
        >/dev/null 2>"$work/stderr" ||
        fail "The release of $TAG could not be created. Error: $(gh_error)"
    release=$(release_json) ||
        fail "The new release of $TAG could not be read. Error: $(gh_error)"
fi

mkdir "$work/published" "$work/sums"
for file in "${files[@]}"; do
    name=$(basename "$file")
    source=$file
    if [ "$(asset_state "$name")" = uploaded ]; then
        download "$name"
        source=$work/published/$name
        cmp -s "$file" "$source" ||
            echo "::notice title=Engine release::$name was already published and differs from this build; the published file stays."
    fi
    sum=$(sha256sum <"$source") || fail "The sha256 of $name could not be computed."
    printf '%s  %s\n' "${sum%% *}" "$name" >"$work/sums/$name.sha256"

    # A hash that is already published has to match the published file.
    if [ "$(asset_state "$name.sha256")" = uploaded ]; then
        download "$name.sha256"
        cmp -s "$work/sums/$name.sha256" "$work/published/$name.sha256" ||
            fail "The published $name.sha256 does not match $name. Nothing was replaced; find out which of the two changed."
    fi

    upload "$file"
    upload "$work/sums/$name.sha256"
done

if [ "$(jq -r .isDraft <<<"$release")" = true ]; then
    gh release edit "$TAG" -R "$REPO" --draft=false >/dev/null 2>"$work/stderr" ||
        fail "The release of $TAG is complete but still a draft. Error: $(gh_error)"
fi

cat "$work/sums"/*.sha256
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    {
        echo "### $TAG on \`$COMMIT\`"
        echo '```'
        cat "$work/sums"/*.sha256
        echo '```'
    } >>"$GITHUB_STEP_SUMMARY"
fi

#!/usr/bin/env bash
# Covers script/publish-engine-release.sh with a `gh` stub that keeps a release
# as a directory: one file per asset, and a marker for a draft.
#
# What matters most here: a published asset keeps its bytes and gets the hash
# of those bytes, a half-finished release is completed by a second run, and
# nothing is written when the tag moved or the tag's own run is still busy.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
script="$here/publish-engine-release.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "${tmp:?}"' EXIT

pass=0
fail=0

mkdir "$tmp/bin"
cat >"$tmp/bin/gh" <<'STUB'
#!/usr/bin/env bash
# $S/release/<asset>, $S/starter/<asset> (broken upload), $S/draft,
# $S/tag-commit, $S/runs.json, $S/fail-upload (name of an asset that fails).
set -u
opt() { # value of option $1 in the remaining arguments
    local want=$1; shift
    while [ $# -gt 0 ]; do [ "$1" = "$want" ] && { echo "$2"; return; }; shift; done
}
case "$1 $2" in
"api repos/o/r/commits/refs/tags/engine-v1.2.3") cat "$S/tag-commit" ;;
"run list")
    [ "$(opt --branch "$@")" = engine-v1.2.3 ] || { echo "runs of every branch" >&2; exit 1; }
    case " $* " in *" --event "*) echo "runs of one event" >&2; exit 1 ;; esac
    cat "$S/runs.json"
    ;;
"release view")
    [ -f "$S/fail-view" ] && { echo "HTTP 502" >&2; exit 1; }
    [ -d "$S/release" ] || { echo "release not found" >&2; exit 1; }
    {
        ls "$S/release" | sed 's/$/ uploaded/'
        ls "$S/starter" | sed 's/$/ starter/'
    } | jq -Rn --argjson draft "$([ -f "$S/draft" ] && echo true || echo false)" \
        '{isDraft: $draft, assets: [inputs | split(" ") | {name: .[0], state: .[1]}]}'
    ;;
"release create")
    case " $* " in *" --verify-tag "*) ;; *) echo "may create the tag" >&2; exit 1 ;; esac
    echo "create" >>"$S/calls.log"
    case " $* " in *" --draft "*) touch "$S/draft" ;; esac
    mkdir "$S/release"
    ;;
"release upload")
    name=$(basename "$4")
    [ "$(cat "$S/fail-upload" 2>/dev/null)" = "$name" ] && { echo "HTTP 500" >&2; exit 1; }
    if [ -e "$S/release/$name" ] || [ -e "$S/starter/$name" ]; then
        echo "asset under the same name already exists" >&2; exit 1
    fi
    echo "upload $name" >>"$S/calls.log"
    cp "$4" "$S/release/$name"
    ;;
"release delete-asset") echo "delete $4" >>"$S/calls.log"; rm "$S/starter/$4" ;;
"release download")
    dir=$(opt --dir "$@"); mkdir -p "$dir"
    cp "$S/release/$(opt --pattern "$@")" "$dir/"
    ;;
"release edit")
    case " $* " in *" --draft=false "*) ;; *) echo "stays a draft" >&2; exit 1 ;; esac
    echo "publish" >>"$S/calls.log"
    rm "$S/draft"
    ;;
*) echo "unexpected: gh $*" >&2; exit 1 ;;
esac
STUB
chmod +x "$tmp/bin/gh"

# A fresh state with two built assets and no release.
setup() {
    S=$(mktemp -d "$tmp/state.XXXXXX")
    mkdir "$S/assets" "$S/starter"
    echo "built a" >"$S/assets/a"
    echo "built b" >"$S/assets/b.tar.gz"
    echo c0ffee >"$S/tag-commit"
    echo '[]' >"$S/runs.json"
}
published() { mkdir -p "$S/release"; printf '%s\n' "$2" >"$S/release/$1"; }
sum_of() { printf '%s  %s\n' "$(printf '%s\n' "$2" | sha256sum | cut -d' ' -f1)" "$1"; }

run() {
    out=$(PATH="$tmp/bin:$PATH" S="$S" GITHUB_STEP_SUMMARY='' REPO=o/r TAG=engine-v1.2.3 COMMIT=c0ffee \
        RUN_ID=42 ASSETS_DIR="$S/assets" bash "$script" 2>&1)
    status=$?
}

# $1 name, $2 expected status, $3 expected calls joined by ";"
expect() {
    local calls=''
    [ -f "$S/calls.log" ] && calls=$(paste -sd';' "$S/calls.log")
    if [ "$status" = "$2" ] && [ "$calls" = "$3" ]; then
        echo "ok: $1"
        pass=$((pass + 1))
        return
    fi
    echo "FAIL: $1"
    echo "    expected: exit $2, $3"
    echo "    got:      exit $status, $calls"
    sed 's/^/    | /' <<<"$out"
    fail=$((fail + 1))
}

# $1 name: every asset of the release has a sha256 that matches it, and the
# release is public.
expect_complete() {
    local problem='' name
    [ -f "$S/draft" ] && problem='still a draft'
    for name in a b.tar.gz; do
        (cd "$S/release" && sha256sum --status -c "$name.sha256") || problem="$name.sha256 does not match"
    done
    if [ -z "$problem" ]; then
        echo "ok: $1"
        pass=$((pass + 1))
    else
        echo "FAIL: $1: $problem"
        fail=$((fail + 1))
    fi
}

all='upload a;upload a.sha256;upload b.tar.gz;upload b.tar.gz.sha256'

setup
run
expect "without a release: a draft, the assets, then public" 0 "create;$all;publish"
expect_complete "every asset has its hash"

: >"$S/calls.log"
run
expect "a second run writes nothing" 0 ""

setup
published a "published a"
run
expect "an existing release is completed and not replaced" 0 \
    "upload a.sha256;upload b.tar.gz;upload b.tar.gz.sha256"
expect_complete "the hash is that of the published file"
grep -q 'a was already published and differs' <<<"$out"
status=$?
rm -f "$S/calls.log"
expect "the difference with this build is reported" 0 ""
[ "$(cat "$S/release/a")" = "published a" ]
status=$?
rm -f "$S/calls.log"
expect "the published file keeps its bytes" 0 ""

setup
echo b.tar.gz >"$S/fail-upload"
run
expect "a failed upload stops the run" 1 "create;upload a;upload a.sha256"
[ -f "$S/draft" ]
status=$?
: >"$S/calls.log"
expect "and leaves a draft" 0 ""
rm "$S/fail-upload"
run
expect "a second run adds what is missing" 0 "upload b.tar.gz;upload b.tar.gz.sha256;publish"
expect_complete "and completes the release"

setup
published a "published a"
echo "half" >"$S/starter/b.tar.gz"
run
expect "an upload that broke off is replaced" 0 \
    "upload a.sha256;delete b.tar.gz;upload b.tar.gz;upload b.tar.gz.sha256"

setup
published a "published a"
published a.sha256 "$(sum_of a "something else")"
run
expect "a published hash that does not match stops the run" 1 ""

setup
echo badcafe >"$S/tag-commit"
run
expect "a tag on another commit stops the run" 1 ""

setup
echo '[{"databaseId": 7, "status": "in_progress"}]' >"$S/runs.json"
run
expect "a busy run of the tag stops the run" 1 ""

setup
echo '[{"databaseId": 42, "status": "in_progress"}, {"databaseId": 7, "status": "completed"}]' >"$S/runs.json"
run
expect "its own run and a finished one do not" 0 "create;$all;publish"

setup
touch "$S/fail-view"
run
expect "an unreadable release is not taken for a missing one" 1 ""

setup
rm "$S/assets"/*
run
expect "no assets is an error" 1 ""

echo "$pass passed, $fail failed"
[ "$fail" -eq 0 ]

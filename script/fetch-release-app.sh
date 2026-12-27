#!/usr/bin/env sh
# Puts the chronolexografie app of every engine release that a source in
# pocs/registry.yaml names (`engine`) in <dest>/<tag>/. For the poc-portal
# image (busybox sh) and `just poc-build`.
#
# Usage: script/fetch-release-app.sh <registry.yaml> <dest>
set -eu

# The sha256 of poc-chronolexografie-frontend.tar.gz per release. Pinned here,
# because the .sha256 beside the asset changes along with it.
sha_of() {
  case "$1" in
    engine-v0.3.0) echo 72eb484e8ea729ce267d7efad2d0ab62d15c7ba9345f2ef6d769cc5677fa7a82 ;;
    *) echo "no sha256 pinned for '$1' in script/fetch-release-app.sh" >&2; return 1 ;;
  esac
}

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
for tag in $(sed -n 's/^ *engine: *//p' "$1" | sort -u); do
  sha=$(sha_of "$tag")
  curl -fsSL -o "$tmp" "https://github.com/NederlandseDigitaleDienst/regelrecht/releases/download/$tag/poc-chronolexografie-frontend.tar.gz"
  # shasum: a Mac need not have sha256sum.
  got=$( (sha256sum "$tmp" 2>/dev/null || shasum -a 256 "$tmp") | cut -d' ' -f1)
  [ "$got" = "$sha" ] || { echo "$tag: sha256 is $got, pinned is $sha" >&2; exit 1; }
  mkdir -p "$2/$tag"
  tar -xzf "$tmp" -C "$2/$tag"
done

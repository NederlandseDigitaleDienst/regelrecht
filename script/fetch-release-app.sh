#!/usr/bin/env sh
# Puts the chronolexografie app of every engine release in pocs/engines.txt in
# <dest>/<tag>/. For the poc-portal image (busybox sh) and `just poc-build`.
#
# Usage: script/fetch-release-app.sh <engines.txt> <dest>
set -eu

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
while read -r tag _ _ sha; do
  case $tag in engine-*) ;; *) continue ;; esac
  curl -fsSL -o "$tmp" "https://github.com/NederlandseDigitaleDienst/regelrecht/releases/download/$tag/poc-chronolexografie-frontend.tar.gz"
  # shasum: a Mac need not have sha256sum.
  got=$( (sha256sum "$tmp" 2>/dev/null || shasum -a 256 "$tmp") | cut -d' ' -f1)
  [ "$got" = "$sha" ] || { echo "$tag: sha256 is $got, pinned is $sha" >&2; exit 1; }
  mkdir -p "$2/$tag"
  tar -xzf "$tmp" -C "$2/$tag"
done < "$1"

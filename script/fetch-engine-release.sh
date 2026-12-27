#!/usr/bin/env sh
# Puts <asset>.tar.gz of every engine release in engines.txt in <dest>/<tag>/.
# For the image builds (busybox sh), `just wasm-releases` and `just poc-build`.
#
# Usage: script/fetch-engine-release.sh <engines.txt> <asset> <dest>
set -eu

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
while read -r tag _ _ hashes; do
  case $tag in engine-*) ;; *) continue ;; esac
  sha=$(echo "$hashes" | tr ' ' '\n' | sed -n "s/^$2=//p")
  [ -n "$sha" ] || { echo "$tag: no sha256 for $2 in $1" >&2; exit 1; }
  curl -fsSL -o "$tmp" "https://github.com/NederlandseDigitaleDienst/regelrecht/releases/download/$tag/$2.tar.gz"
  # shasum: a Mac need not have sha256sum.
  got=$( (sha256sum "$tmp" 2>/dev/null || shasum -a 256 "$tmp") | cut -d' ' -f1)
  [ "$got" = "$sha" ] || { echo "$tag: sha256 of $2 is $got, pinned is $sha" >&2; exit 1; }
  mkdir -p "$3/$tag"
  tar -xzf "$tmp" -C "$3/$tag"
done < "$1"

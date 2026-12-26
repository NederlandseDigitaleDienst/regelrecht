#!/usr/bin/env bash
# Move regelwerken to schema v0.10.0 (`just migrate-schema`).
#
# Built from packages/, where the pinned toolchain and the cargo config are
# found, and run from where it was called, so relative paths mean what the
# caller typed.
set -euo pipefail

PACKAGES="$(cd "$(dirname "$0")/../packages" && pwd)"

(cd "$PACKAGES" && cargo build --quiet -p regelrecht-pipeline --bin law-migrate)
TARGET=$(cd "$PACKAGES" && cargo metadata --no-deps --format-version 1 \
    | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
exec "$TARGET/debug/law-migrate" "$@"

#!/usr/bin/env bash
# The regulation directories of the corpus of the chronolexografie PoC, one
# per line, relative to the repository root: the shared regulation, and the
# own regulation of each case (casussen/<id>/regulation). Each holds `nl/`.
# The reductions are in `cells/` beside them, which this list leaves out.
#
# `just bdd-chrono` and CI join them with `:` into REGULATION_PATH; `just
# validate` walks them.
set -euo pipefail

CORPUS=packages/poc-chronolexografie/corpus
cd "$(dirname "$0")/.."
echo "$CORPUS/regulation"
# The cases run the laws and regulations of the State from the regelrecht
# corpus: the directories pocs/registry.yaml lists for the bundle
# (UIT_REGELRECHT in packages/poc-chronolexografie/src/bundel.rs, which a
# test there holds equal to the register).
sed -n 's|^ *- \(corpus/regulation/[^ ]*\) *$|\1|p' pocs/registry.yaml
for dir in "$CORPUS"/casussen/*/regulation; do
    if [ -d "$dir" ]; then
        echo "$dir"
    fi
done

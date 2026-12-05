# Language comparison sources

The programs and runtimes behind `/concepts/other-languages` (one decision
built from four regulations, see "The layered comparison" below) and
`/concepts/other-languages-line-by-line`, which runs one article of the Wet op
de zorgtoeslag in three languages in the reader's browser.

- `zorgtoeslag/zorgtoeslag.yaml`: the RegelRecht version, a regelwerk with the
  same scope as the other two (a single person, 2025). It is not in the corpus:
  the corpus regelwerk models the whole article, partners included.
- `zorgtoeslag/zorgtoeslag.catala_en`: the Catala program. For the curve the
  page appends one scope that maps `Zorgtoeslag` over the incomes.
- `zorgtoeslag/zorgtoeslag_openfisca.py`: the OpenFisca tax-benefit system,
  imported in Pyodide and called with `curve(inkomens)`.
- `zorgtoeslag/zorgtoeslag.lrml.xml`: the LegalRuleML version. Not executed.
- `pyodide-files.json`: the Pyodide packages and OpenFisca wheels, each with a
  sha256. `scripts/comparison-assets.mjs` fetches them into
  `public/comparison/pyodide/` (gitignored) during `prebuild`.

`../comparison/rosetta.ts` cuts the statute's words out of the corpus
regelwerk and the matching lines out of each source at build time; an anchor
that no longer matches fails the build. The three sources are edited in the
reader's browser, and the two preset buttons replace a literal in them, so a
change to a value those presets look for (`28200.96`, `0.137`, `13.7%`) needs
the presets in `../scripts/language-comparison.ts` to change with it.

## The Catala interpreter

`public/comparison/catala/catala_web_interpreter.js` is committed, because
building it takes an OCaml toolchain the docs build does not have. It is
Catala's own web interpreter, built from the release source without changes:

| | |
|---|---|
| Catala | 1.3.2 (opam packages `catala` and `catala-js`) |
| OCaml | 4.14.2 |
| js_of_ocaml-compiler | 6.5.0 |
| zarith_stubs_js | v0.16.1 |
| sha256 | `0d8008605e6656296cf8e05b45837510336290246bd573922b732ef927b1d6da` |

To rebuild it, in a checkout of the Catala 1.3.2 tag:

```sh
opam switch create catala 4.14.2
opam install --deps-only ./catala.opam ./catala-js.opam
dune build --profile release compiler/web/catala_web_interpreter.bc.js
cp _build/default/compiler/web/catala_web_interpreter.bc.js \
  <regelrecht>/docs/public/comparison/catala/catala_web_interpreter.js
```

Install the dependencies of those two packages only. `opam install --deps-only .`
also pulls in `catala-proof`, which builds z3 and takes an hour.

The page loads the file as a script only when the reader presses Compute. It
exposes `interpret({ files, scope, language })` on the global object.

## The layered comparison

`layers/` holds one decision built from four regulations (the Wet op de
zorgtoeslag, the Regeling standaardpremie, article 6:7 of the Algemene wet
bestuursrecht and article 69 of the Vreemdelingenwet 2000), once per language.
`layer-sources.ts` reads those files: which file each step adds, what has to
change outside it, and what the runtimes are given to run. It holds no prose.
`layers.ts` adds the page's sentences to it.

Two readers use `layer-sources.ts`: the docs page, and the comparison slides in
the demo (`frontend-demo/src/comparison/`), which import it by relative path so
that a slide cannot show other code than the page. For the same reason the
modules that run the code live here and not under `src/scripts/`:
`runtimes.ts` loads the engine, the Catala interpreter and Pyodide, and
`layer-runners.ts` runs the four steps in each. A module the demo imports uses
relative imports only, because the `~` alias exists in the docs build alone.
The demo fetches its own copy of the runtimes with
`scripts/comparison-assets.mjs --out public/comparison`.

- `regelrecht/`: four regelwerken. Validate them with `script/validate.sh`.
- `catala/`: a file per regulation. Where a later regulation needs an earlier
  file to change, the changed file stands next to it as `<name>.with_<what>`;
  the page computes the added lines from the pair, and the later version may
  only add lines.
- `openfisca/`: a module per regulation, and `stelsel.py`, which builds a
  system from the modules of a step and computes one decision. `stelsel.py` is
  the caller, not a regulation.
- `legalruleml/`: fragments, not validated against the OASIS schema and not
  executed.

Placing a file next to the others, or naming it in the list to load, is not
counted as a change for any language.

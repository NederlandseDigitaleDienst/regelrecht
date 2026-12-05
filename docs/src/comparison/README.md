# Language comparison sources

The programs and runtimes behind `/concepts/other-languages`, which runs one
article of the Wet op de zorgtoeslag in three languages in the reader's browser.

- `zorgtoeslag/zorgtoeslag.catala_en`: the Catala program, run as shown.
- `zorgtoeslag/zorgtoeslag_openfisca.py`: the OpenFisca tax-benefit system,
  imported in Pyodide and called with `run(inkomen)`.
- `zorgtoeslag/zorgtoeslag.lrml.xml`: the LegalRuleML version. Not executed.
- `pyodide-files.json`: the Pyodide packages and OpenFisca wheels, each with a
  sha256. `scripts/comparison-assets.mjs` fetches them into
  `public/comparison/pyodide/` (gitignored) during `prebuild`.

The law-format version is not here: the page cuts it out of
`corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml` at build time.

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

The page loads the file as a script only when the reader presses Run. It
exposes `interpret({ files, scope, language })` on the global object.

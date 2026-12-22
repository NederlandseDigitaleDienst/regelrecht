---
title: "Harvester"
description: "Downloads Dutch legislation from BWB and CVDR and converts it into the corpus YAML format."
---

The harvester downloads Dutch legislation and converts it to the RegelRecht YAML format. It handles two sources: national law from the BWB (Basiswettenbestand / wetten.nl) and decentralized regulations from the CVDR (Centrale Voorziening Decentrale Regelgeving). The CLI picks the right source from the identifier, so `BWBR…` IDs are fetched from BWB and `CVDR…` IDs from the CVDR.

## Overview

- **Language**: Rust
- **Location**: `packages/harvester/`
- **Sources**: BWB / wetten.nl (national law) and CVDR (local/decentralized regulations)
- **Output**: ruleworks that hold only the legal text (no `machine_readable` yet)

## How it works

```mermaid
flowchart LR
    A[BWB Repository] -->|1. Manifest XML| B[Harvester]
    A -->|2. WTI metadata| B
    A -->|3. Content XML| B
    B -->|4. Parse & Split| C[Articles]
    C -->|5. Generate| D[Rulework]
    D --> E[Corpus Juris]
```

### Pipeline Steps

1. **Validate input** - BWB ID format (`BWBR` + 7 digits) and date
2. **Resolve the version** - from `manifest.xml`, find the text in force on the requested date, or today when no date is given (see [Which version is downloaded](#which-version-is-downloaded))
3. **Download WTI metadata** - title, regulatory layer, publication date
4. **Download content XML** - the consolidated law text (with size limit check)
5. **Parse elements** - via extensible registry of element handlers
6. **Split articles** - hierarchical splitting into artikel → lid → lijst → li with dot-notation numbering (e.g., `1`, `1.1`, `1.1.a`), followed by the [annexes](#annexes)
7. **Normalize text** - fix spacing, wrap at 115 chars (the slug in the output path is ASCII-folded through Unicode NFKD; article text keeps its accents)
8. **Generate YAML** - schema-compliant output with yamllint compliance
9. **Atomic write** - temp file → sync → rename

### Which version is downloaded

BWB keeps every consolidated text of a law under a label such as `2026-01-01_1`: the date the version came into force, and a sequence number. A correction or a retroactive amendment adds a text for the same period with a higher number. The manifest records two periods for each text: when it is in force, and when BWB shows it as the text for that period.

The harvester takes the text that is in force on the requested date and that BWB shows today. The file is named after the date the version came into force, not after the requested date.

When no text covers the date, for example because the law was withdrawn, the harvester takes the text with the latest end date among those BWB shows today. BWB does not always end the last text of a repealed law. Once the repeal date (`datum_intrekking`) has come, the day before it is the last day of the law. The manifest's `_latestItem` attribute is not used to choose: after a retroactive amendment it can point at a period that has already ended.

### Element Processing

The harvester uses an extensible **registry system** for XML element handling:

| Handler Type | Elements | Behavior |
|-------------|----------|----------|
| **Inline** | `nadruk`, `extref`, `intref`, `al` | Pass through with text |
| **Structural** | `lid`, `lidnr`, `lijst`, `li` | Manage numbering, recurse |
| **Skip** | `meta-data`, `jci`, `kop`, `brondata` | Excluded from output |
| **Passthrough** | `sup`, `sub` | Extract without special handling |
| **Table** | `table` | A markdown table, see [Tables](#tables) |
| **Marker** | `plaatje`, `illustratie`, `formule` | Text where there is any, otherwise `[formule niet in tekst beschikbaar]` |

The marker matters more than it looks. The BWB XML states some norms as a
picture: artikel 22a Participatiewet puts the whole kostendelersnorm formula in
an `<illustratie>`. Those elements used to be skipped, so the sentence that
introduces the formula ended on its colon and the norm vanished with nothing to
show it had. An incomplete article then read as a complete one. The harvester
still cannot render an image, but it no longer drops it in silence, and a
`<formule>` carrying a readable fallback keeps that text.

### Dutch Law Hierarchy

Articles are split following the legal text structure:

```
artikel (number from kop/nr)
├── lid (number from lidnr)
│   ├── al (text container)
│   └── lijst
│       └── li (number from li.nr, e.g., "a", "1°")
└── lijst (can appear directly)
    └── li
```

Produces dot-notation: `1`, `1.1`, `1.1.a`, `1.1.a.1°`

### Annexes

An annex (`<bijlage>`) is part of the regulation and goes into the same rulework, under `articles`, after the articles and in document order. The schema leaves `number` free, so an annex needs no field of its own.

When an annex consists of articles, those articles are harvested like all others and carry the annex in their number, such as `B2:9`. Any other annex becomes an entry whose number opens with `Bijlage`, followed by what its own heading says: `Bijlage A`, `Bijlage 1`, `Bijlage Lijst I`, or only `Bijlage` when the heading has no number. A second annex with the same name gets ` (2)` behind it. If an annex holds articles and also text outside them, that text gets an entry too; headings around the articles do not count as text. An `<artikel>` without a number cannot be an entry, so inside an annex its text stays part of the annex.

An annex with headings is split at two levels of them. At each level that is the highest kind that occurs: divisions, then subheadings, then titled tables. Each part is named after its annex and its own number or title, for example `Bijlage B, tabel 3a`. The text before the first heading keeps the name of the annex itself. A single heading divides nothing, so an annex with one heading stays whole.

The split depends on the headings alone and never on the length of the text. A number therefore stands for the same part in every version of the regulation, until the legislature changes the headings.

The `url` of an entry points at the annex on wetten.overheid.nl. The harvester derives the anchor from the path of the element in the BWB XML, and falls back to the URL of the version when the XML gives no path.

Other components recognize an annex by that first word (`is_annex_number` in the harvester, `isAnnexNumber` in the editor). The tests of both read `packages/harvester/tests/fixtures/entry-numbers.json`. The [enrichment walk](./pipeline#large-laws-and-agent-sessions) uses the rule to skip annexes.

The text of an annex is stored as the source has it. The harvester adds a space after a comma in articles, where a missing one is a typing error, but not in annexes and tables, where it would change `dibenzo[a,d]`. An image becomes `[afbeelding]` there, and a `<formule>` without readable text gets the formula marker.

### Tables

Tables become markdown tables, in annexes and in articles alike. Markdown has no merged cells, so a merged value is repeated in every cell it covers. A merged value of more than 200 characters is written once, and the other cells refer to it with `[zie cel hierboven]` or `[zie cel links]`. Several header rows become one. A row that spans the full width has its text in the first cell and leaves the rest empty.

Some tables in the source contradict themselves. A cell that names its own column goes in that column, even where a merged cell claims to reach. When two cells in one row name the same column, the text of both is kept in it. That case is logged as a harvest warning, and so is a row with more cells than the table declares.

A table row cannot be wrapped. When a file with tables or annexes has a line longer than yamllint allows, it opens with a comment that turns off the line-length rule.

## Usage

### CLI

```bash
# Download today's version of a law
regelrecht-harvester download BWBR0018451

# Download for a specific date
regelrecht-harvester download BWBR0018451 --date 2022-03-15 --output ./laws

# Large law with increased size limit
regelrecht-harvester download BWBR0020368 --max-size 200

# Download a decentralized regulation by CVDR ID (source detected automatically)
regelrecht-harvester download CVDR681386
```

### As Library

```rust
use regelrecht_harvester::{download_law, http::create_client, validate_bwb_id, validate_date};

validate_bwb_id("BWBR0018451")?;
validate_date("2025-01-01")?;

let client = create_client()?;
let law = download_law(&client, "BWBR0018451", "2025-01-01").await?;
println!("Title: {}", law.metadata.title);
println!("Articles: {}", law.articles.len());
```

For CVDR regulations use `download_cvdr_law(&client, cvdr_id, date)`, where the date is optional; `detect_source` returns the right source for either kind of identifier.

## Output path convention

```
{output}/{regulatory_layer}/{slug}/{date}.yaml
```

Example: `regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml`

The regulatory layer is determined from the WTI metadata (`soort-regeling` field). A `circulaire` has no layer of its own in the schema and is saved as `BELEIDSREGEL`, the closest one, with a warning. A type the harvester does not recognise is saved as `WET`, with a warning. That includes `zbo`, `pbo` and `reglement`: BWB uses `zbo` for binding rules and policy rules alike, and the schema has no layer for the rules of an independent administrative body, a professional body or a chamber of parliament. The pipeline records that warning in `status.yaml`; the CLI only prints the number of warnings.

## HTTP Resilience

- **Timeout**: 30 seconds (accommodates large XML files)
- **Max response size**: 100 MB (configurable via `--max-size`)
- **Retries**: 3 attempts with exponential backoff (500ms, 1s, 2s)
- **Retry triggers**: Connection errors, timeouts, 5xx responses
- **No retry on**: 4xx client errors

## Current limitations

- **Formatting in articles** - subheadings and footnotes inside an article are left out; in an annex they are kept
- **Images** - an image becomes a marker, also when an annex consists of images only
- **Annexes of CVDR regulations** - not harvested as entries; the above applies to BWB
- **No machine_readable** - output contains text only; executable logic added separately
- **Reference extraction incomplete** - cross-references detected but not fully resolved
- **Retroactive amendments to a past version are not included** - BWB often records them as an annotation (`terugwerkende-kracht`) under the article instead of changing its text, and the harvester skips annotations. A harvest for a past date can therefore lack an amendment that applies retroactively to that date
- **Large laws** - a large law such as the Wet op het financieel toezicht (52.6 MB) fits in the default 100 MB limit; anything larger needs `--max-size`

## Testing

```bash
just harvester-test
```

Integration tests use fixtures from `tests/fixtures/zorgtoeslag/` (real WTI and content XML) to validate the complete pipeline from XML to valid YAML.

## Further reading

- [Law Format](/concepts/law-format) - the YAML format the harvester produces
- [Pipeline](./pipeline) - job orchestration for harvesting tasks

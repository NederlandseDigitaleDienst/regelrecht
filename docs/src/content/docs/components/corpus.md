---
title: "Corpus Library"
description: "The shared Rust crate for loading, parsing, and validating the YAML regulation corpus."
---

The corpus library is a shared Rust crate for loading and managing the regulation corpus. It abstracts over multiple source types (local filesystem and GitHub repositories) and handles YAML parsing, registry management, and scope checks on what each source provides.

## Overview

- **Language**: Rust
- **Location**: `packages/corpus/`
- **Type**: Library crate (used by other packages)

## What it does

The corpus library provides a single API for loading ruleworks regardless of where they are stored. It reads the `corpus-registry.yaml` manifest, authenticates with remote sources, fetches YAML files, and parses them into typed Rust structures.

Other packages use it:
- The **editor-api** uses it to serve ruleworks to the frontend
- The **admin** uses it to proxy corpus data to the dashboard
- The **pipeline** and the **poc-portal** use it as well

The engine does not depend on it. The engine reads ruleworks through `regelrecht-law-model` and gets them handed in by its caller.

## Key modules

| Module | Purpose |
|--------|---------|
| `registry.rs` | `CorpusRegistry` - loads `corpus-registry.yaml`, merges local overrides |
| `source_map.rs` | `SourceMap` - maps law IDs to parsed ruleworks |
| `models.rs` | `Source`, `SourceType` (Local/GitHub), `RegistryManifest` |
| `github.rs` | `GitHubFetcher` - fetches YAML via GitHub API (feature-gated) |
| `validation.rs` | Scope check: a `ScopeWarning` for each law that falls outside the jurisdictional scope its source declares |
| `auth.rs` | Token management for private repositories |
| `client.rs` | `CorpusClient` - higher-level read/write access used by editor-api |
| `backend.rs` | The `RepoBackend` trait and the factory that picks an implementation per source |
| `github_api_backend.rs` | API-only backend: no local clone, reads through the Contents API, writes buffered in memory and flushed as one PUT or DELETE per file |
| `implements_index.rs` | Reads the committed implements-index, the precomputed artefact that replaces a full-corpus scan for IoC resolution and for finding which articles elsewhere bind to a rulework (see [The implements-index](#the-implements-index)) |
| `timing.rs` | Request-scoped phase timings, surfaced as a `Server-Timing` header and as tracing spans |
| `annotation_schema.rs`, `dto.rs`, `config.rs`, `error.rs` | Annotation schema validation (JSON schema, behind the optional `annotation-validation` feature), transfer types, deployment config, and error types |
| `bin/implements_indexer.rs` | The `implements-indexer` binary that generates the committed implements-index from a corpus checkout |

## Usage

```rust
use regelrecht_corpus::CorpusRegistry;
use std::path::Path;

// load(manifest_path, local_override_path): the second argument merges a
// corpus-registry.local.yaml override when present.
let registry = CorpusRegistry::load(Path::new("corpus-registry.yaml"), None)?;

// Local sources only; GitHub sources are skipped. `today` is the date
// each law's versions are collapsed against.
let local = registry.load_local_sources("2026-01-01")?;

// index_all_sources_async includes GitHub sources. For those it builds a
// metadata-only index; law bodies are fetched lazily on first read. Pass the auth file when
// private repositories need a token, or None when all sources are public.
// Sources that fail to enumerate are returned next to the map, not as an error.
let (source_map, failures) = registry
    .index_all_sources_async(Some(Path::new("corpus-auth.yaml")), "2026-01-01")
    .await?;

let law = source_map.get_law("wet_op_de_zorgtoeslag");
```

The `github` feature flag (on by default) enables remote fetching from GitHub repositories, including `load_bodies`, which loads the local sources, the `load_all` sources and a given set of law IDs. Each source loads on its own, and what could not be loaded is returned next to the laws. Without it, only local filesystem sources are available.

The HTTP calls themselves are not made here. Every GitHub REST request goes through `packages/github/` (crate `regelrecht-github`), a small hand-written client covering only the endpoints in use (trees, contents, refs, compare, pulls and archive downloads), with ETag and rate-limit state kept in one place. The editor API calls it directly as well; the corpus library keeps the domain layer on top.

## The implements-index

`implements-index.json` sits at the root of the corpus repository. The `implements-indexer` binary writes it, CI in the corpus repository runs that binary, and the editor-api reads the file through the backend instead of parsing every rulework itself. It records the git tree sha of the subtree it scanned, and a reader uses it only when that sha matches its own checkout or branch. A file that does not parse is left out of the index, never recorded as linking to nothing, and the reader then fetches and parses that rulework on its own.

For every YAML file, `files` lists the `$id`s of the higher laws the rulework `implements`. Since the indexer also collects per-article bindings, an optional `bindings` field sits next to it, with an entry for each file that has at least one binding. The entry holds the rulework's `$id` (left out when the body states none) and a list of `{article, regulation, target, target_article, kind}` bindings:

| `kind` | The article | `target` | `target_article` |
|--------|-------------|----------|------------------|
| `source_output` | reads an output of another law | the output | absent |
| `source_article` | takes the decision of an article of another law | the output read from it, or empty for the whole decision | the article |
| `source_projection` | reads the aggregates of a reduction's article | empty | the article, absent in the older form without one |
| `implements` | fills an open term of another law | the open term | the article that declares it |
| `overrides` | replaces an output of another law (RFC-007) | the output | the article whose output it replaces |

A binding to the rulework's own `$id` is not recorded. The bindings are collected in a pass of their own, which reads past a duplicated key the way the `implements` parse does. Where a key that carries a binding occurs twice in one mapping, which binding the body means cannot be decided: the entry then holds `"bindings": null`, meaning not known, and the file's `implements` list is indexed as before.

```json
"bindings": {
  "regulation/nl/regeling/regeling_x/2025-01-01.yaml": {
    "law_id": "regeling_x",
    "bindings": [
      {"article": "2", "regulation": "wet_y", "target": "toetsingsinkomen", "kind": "source_output"},
      {"article": "3", "regulation": "wet_z", "target": "termijn_weken", "target_article": "6:7", "kind": "overrides"}
    ]
  }
}
```

The format version stays 1. A reader that does not know `bindings` ignores it, so readers that are already deployed keep working. An index without the field comes from an older indexer. Its implements lists are still served, but it says nothing about bindings, so the backend reports the bindings of those ruleworks as not known rather than as empty. `implements-indexer --check` reports such an index as out of date.

The editor-api keeps one index per traject snapshot, built from this file or the scan, and answers two questions from it: which rulework implements a law (`.../implementors`) and which articles elsewhere bind to it (`.../consumers`). It does not fetch a body only to learn its bindings; when bindings are missing it asks the committed index again at the next rebuild, and it uses a body the process already holds. The consumers answer carries `complete: false` while any rulework in the snapshot has bindings that are not known (from an index without them, or a body whose bindings cannot be read) or could not be read at all. A save updates both answers for the saved rulework.

## Further reading

- [Federated Corpus](/concepts/federated-corpus) - how the registry model works
- [Law Format](/concepts/law-format) - structure of the YAML files this library parses

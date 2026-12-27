---
title: "PoC Portal"
description: "The Rust service that serves several proof-of-concepts behind one hostname, each behind its own password, and marks every page inside a PoC with how far its model of the law has been checked."
---

The PoC portal is the service behind `poc.regelrecht.rijks.app`. It puts several proof-of-concepts under one hostname, one path prefix each, and asks for a separate password per PoC. The PoCs are case studies built with policy teams; they are not the corpus and not law in force.

## Overview

- **Language**: Rust (Axum)
- **Location**: `packages/poc-portal/` (crate `regelrecht-poc-portal`)
- **Production URL**: `poc.regelrecht.rijks.app`
- **Port**: 8000
- **Register**: `pocs/registry.yaml`, compiled into the binary

## What it does

The platform publishes each deployed component on its own subdomain, so three PoCs as three components would get three hostnames and could not share one. The routing between PoCs therefore happens inside a single container: this one.

A request to `/<slug>/...` belongs to the PoC with that slug. Without a valid cookie for that slug, the portal answers `401` with a password form in the body. It does not redirect, so a deep link keeps its address and signing in continues to the page the visitor asked for. After the right password the portal sets a cookie scoped to `/<slug>` and valid for 30 days.

The index at `/` shows every PoC in the register as a card, plus a card for the [Demo](./demo), which is the one entry that needs no password.

Every HTML page served from inside a PoC gets a strip at the top that the portal splices in after `<body>`. It names the PoC, its status and its `voorbehoud` (the caveat, in the PoC's own words), and links back to the index. The strip is there because a computed amount looks equally convincing whether the rules behind it were checked with lawyers or sketched in an afternoon, and a screenshot or a forwarded deep link skips the index where that would otherwise be said.

## Architecture

| Module | Purpose |
|--------|---------|
| `registry.rs` | Parses and validates the register |
| `config.rs` | Reads the environment at startup and refuses to start when anything is missing |
| `gate.rs` | Password check and the signed cookie |
| `app.rs` | The router: index, password form, static PoCs, proxied PoCs, the strip |
| `proxy.rs` | Reverse proxy to a PoC that runs as its own component |
| `bron.rs` | Fetches and caches the sources a static PoC loads while it runs |
| `pagina.rs` | The index and the password screen, rendered as HTML with `nldd-*` components |
| `version.rs` | The commit the binary was built from, at `/_version` |

### The register

`pocs/registry.yaml` is the single place where the PoCs are described. The cards, the served and proxied paths, the password variable per PoC and the deploy filters in `script/deploy-filters.mjs` all derive from it. It is embedded with `include_str!`, so the binary cannot disagree with the register it was built with. To add a PoC or change its status, use the `poc-add` skill, which also covers the deploy wiring the register does not contain.

Each entry has a public half and an internal half. `titel` and `samenvatting` appear on the index and on the password screen, both of which anyone can reach, the latter by guessing a slug. `titel_intern`, `samenvatting_intern`, `tags` and the status are shown only behind the password.

The portal refuses a register with an invalid or duplicate slug, a source on a proxied PoC or a source name used twice, a `voorbehoud` shorter than 30 characters, a static PoC without a `bron`, a proxied PoC without an `upstream`, or a proxied PoC with the assistant switched on. `status` has no default: it is one of `verkenning`, `in-ontwikkeling` or `gevalideerd`, and there is deliberately no value for production.

### Two kinds of PoC

- **`statisch`**: a Vue app built into this image with `POC_BASE=/<slug>/` and served from `/app/static/<slug>` with its own single-page fallback. A path whose last part has no extension gets the PoC's `index.html` with status 200, so a deep link into the PoC's own router survives a hard refresh; a missing file still answers 404. Today these are `frontend-poc-terugbetaalregimes/`, `frontend-poc-nieuwkomersbekostiging/`, `frontend-poc-regels-op-een-plek/`, `packages/poc-chronolexografie/frontend/` and `frontend-poc-invulhulp/`. The first two take their case corpus from `corpus-poc/`, chronolexografie from its own `packages/poc-chronolexografie/corpus/`. Regels-op-een-plek has no corpus in this repository: its rulework, map and precomputed outcomes come from a source at run time (see below). They run the engine as WASM in the browser.
- **`proxy`**: a PoC that runs as its own component, not published on the web, and is forwarded to in-cluster at `http://{deployment}-{upstream}:8000`. The deployment name comes from the pod's hostname, so a preview reaches its own upstream and not production's. Outside the cluster, `POC_UPSTREAM_<SLUG>` sets the address. The path is forwarded unchanged and cookies pass both ways, because the proxied app keeps its own session.

A source can hold all of a PoC's data, not only extra cases. Regels-op-een-plek keeps its rulework, map layers and precomputed outcomes in a private repository and loads them as the source `spoorzone` before it mounts (`src/bron.js`). The portal passes on YAML files only, so a JSON or GeoJSON file in that source carries `.yaml` after its name; JSON is valid YAML, and the app reads it as JSON. The portal serves the whole source as one uncached response, about 34 MB for this PoC. Without the token the app shows why its data is missing. Its tests skip the comparison with the precomputed outcomes unless `POC_BRON_SPOORZONE` points at a local copy.

The proxied PoC is napp, in `packages/poc-napp/` with its frontend in `frontend-poc-napp/`. It runs the subsidy process from a bill as a chain of requests, decisions, payment orders and objections, on an Axum backend with SQLite and a reconstruction of the bill as its law. It has its own README.

RegelHet is proxied as well, at `/regelhet/`. It is the server in `packages/regelhet/` with the screens of `frontend-regelhet/`. It runs the disabled parking card of a fictitious municipality. One process holds two linked servers: the municipality at `/regelhet/gemeente/` and its GGD at `/regelhet/ggd/`. Each serves both citizens and the back office, in test mode, with its chronicles in memory. What it runs and how is on its own page, [RegelHet](./regelhet). Its test login sits behind the portal's password, the same way napp's own login does.

### chronolexografie

Chronolexografie lives in one directory, `packages/poc-chronolexografie/`: the Rust crate, with its frontend in `frontend/`. A PoC whose core is a Rust crate built to WASM may use this layout; the other PoCs keep `frontend-poc-<slug>/`. The app plays the method of [chronolexography](/concepts/chronolexography) on the cell from `packages/cel`.

The PoC has a corpus of its own, `packages/poc-chronolexografie/corpus/`, with the layout of a source: the cases in `casussen/`, each with its own rulework in `casussen/<id>/regulation/nl/`, and the cells in `cells/`. It holds the rulework that is the PoC's own: the cells, the Wet digitale overheid, which the regelrecht corpus does not hold yet, and the case rulework: the fictional ordinance and policy of a fictional municipality or school. The other laws and regulations of the State that the cases run, the Awb among them, come from the regelrecht corpus. `UIT_REGELRECHT` in `src/bundel.rs` lists those directories, and the register lists the same ones. When the PoC and the corpus both hold a `$id`, the PoC's own version wins for the whole `$id`. A copy in the PoC would hide the corpus version, so the PoC keeps none.

Each case is one file in `casussen/`, and this repository holds three. The file names the cell (a directory under `cells/`) and the article that establishes the application. The law does not mark the output of the decision that says whether it grants what was asked, so the case file names it under `uitkomst`. The file also lists the case's own corpus under `corpus` and holds the scenarios, with the values each step fills in. A step can name outputs of its decision under `uitvoer`, with the value it expects, such as an amount; `tests/scenarios/` checks them. The app derives everything else from the law when it loads the case (`src/casus.rs`).

A case can let the applicant log in (`inloggen`): the form offers the records of a fact that a cell of the case keeps, and the key of the chosen record goes into a field of the application. In the business parking permit, that fact is an authentication by an accredited service under article 15 of the Wet digitale overheid (not yet in force), and the key is the company's KvK number.

A case can instead send the applicant through a simulated login step, in the manner of eHerkenning, by adding `inlogstap` under `inloggen`:

```yaml
inloggen:
  feit: wet_digitale_overheid#15#AUTHENTICATIE
  sleutel: kvk_nummer
  veld: kvk_nummer
  inlogstap:
    cel: voorbeeld_erkende_dienst
    toegang: voorbeeld_register_erkende_dienst#4#toegang_verleend
    dienst: urn:etoegang:DV:00000009999999997000:services:1
    middel: voorbeeld_register_erkende_dienst#1#middel_uitgegeven
```

The applicant leaves the app for a login screen marked as simulated, and enters a user name and the one password all test accounts share. The screen lists the user names from the records of the fact `middel`, the means of login the cell issued. The cell `cel` answers the boolean output `toegang` of an article in its own policy, with the parameters `gebruikersnaam` and `dienst` and the day of the login. In the test source, its register decides that answer: a means of login it issued, and an authorization for the service that has not been revoked. When access is granted, the cell records `feit`, filling each of its fields from the output of the same name, and the article's other outputs return to the browser as the claims of an assertion. Without access the login is refused, and the screen says why. An article that lacks a field of `feit` is an error in the case. Neither records anything.

Who is logged in is session state in the browser (`sessionStorage`), never something read back from a chronicle. A chronicle records that an authentication took place, and one chronicle could serve several sessions at once. The form takes the claim `sleutel` into the field `veld`, and a claim named after another field of the application fills that field too. Logging out clears only the session. Until someone logs in, the applicant's tab shows a notice where the application form would be. At an application step, a scenario opens the form without a session, for a submission that does not come through the login, such as one on paper. A case without `inlogstap` keeps the choice from the chronicle. The test source in `tests/bron-inlogstap` shows the facts and the reduction a cell needs for this.

A case can also keep a UI spec in its own directory (`casussen/<id>/ui_spec.yaml`), in the form a source uses (see below). The business parking permit uses it to prefill the applicant's name and address from the trade register, looked up by the KvK number of whoever logged in.

A step of a scenario is an action, such as `aanvraag` or `besluit`, or a line of text. Beside the page, the app shows a guide that walks through the actions of every scenario, whether the case is the PoC's own or comes from a source (`frontend/src/scenarioGuides.js`). A line of text goes with the next action as an instruction, without a check of its own; a line after the last action shows at the end of the scenario. Where the case has a login (`inloggen`), the guide names the party to choose in the field *Ingelogd als*. With a login step, a scenario has steps `inloggen` instead, which name the user name under `invoer` and may expect `uitkomst: geweigerd`; the scenario player in `tests/scenarios` keeps what a login asserts as the session for the steps after it. An application step without a session may name the login field itself, as a submission on paper does; after a login it may not. A scenario of text alone gets no guide, and the tab Scenario's lists its lines.

What another cell knew before the first scenario sits under its `begin`, as executograms with their fields. A later fact can be about one of those records, such as a correction of a registration in the trade register. The case file cannot name the record by its id, because the cell assigns that only when it records it. So the earlier executogram carries a `kenmerk`, a name unique within the case, and the later fact names it under `verwijst_naar`:

```yaml
begin:
  datum: 2026-03-02
  executogrammen:
    - feit: beleid_handelsregister_kamer_van_koophandel#1#INSCHRIJVING
      kenmerk: inschrijving_drukkerij
      velden: {kvk_nummer: '99990066', postcode: 7713 AB, aantal_werkzame_personen: 1, datum_inschrijving: '2026-02-23'}
    - feit: beleid_handelsregister_kamer_van_koophandel#2#CORRECTIE
      verwijst_naar: inschrijving_drukkerij
      velden: {postcode: 7713 AB, aantal_werkzame_personen: 2}
```

The cell records that fact with `refers_to` set to the id of the named record (schema v0.8.17). A reduction with `projection.per` reads it as a step in the aggregate of that record. An executogram in a `begin` may refer only to an earlier one in the same `begin`. Without `verwijst_naar` a fact refers to nothing, so a correction recorded that way counts in no aggregate.

A `vastleggen` step of a scenario records a fact in the cell its `cel` names. Without `cel`, the case's own cell records it, on the tab of the authority: a fact the law gives that cell to record while it handles the case, such as a payment on its decision. The form offers the case's own cell only a fact whose `competent_authority` names it. A receipt the law gives that cell is such a fact, and the cell records it as a step of its own: no step of another cell writes it there. Such a step may give its record a `kenmerk`, as a `besluit` or a generic step may. Its `verwijst_naar` names a record in the chronicle of the cell that records: the record of an earlier step of the scenario, or one in that cell's `begin`. It may not name a submission, because a record that refers to a submission would read as a decision on it:

```yaml
- stap: beslissen
  verwijst_naar: aanvraag
  kenmerk: vergunning
- stap: vastleggen
  feit: fictieve_vergunningwet#4#leges_betaald
  verwijst_naar: vergunning
  kenmerk: betaling
  invoer: {bedrag: 5000}
- stap: vastleggen
  feit: fictieve_vergunningwet#4#leges_terugbetaald
  verwijst_naar: betaling
  invoer: {bedrag: 5000}
```

In free play the form of a fact asks which decision of that cell it refers to, once there is one, and the answer may be none. When it loads the case, the app refuses a reference that names no earlier kenmerk or that names a submission or a record of another cell, and a step kenmerk that a `begin` already gives.

Some facts the law requires only for one record: an article that fires as a hook says when it requires them (`required_when` on an item under `acts`, `requires[].when` before schema v0.10.0, [RFC-060](/rfcs/rfc-060)). The app derives these from the chronicles after every step. The cell's own system records what `executors` in its `cel.yaml` gives it, in the same step and through a simulated coupling. Work for a person comes first among that cell's forms, one form per record, without the fields the fact takes from the record. The app never offers such a fact apart from its record.

Ordering and handing out a parking card are no such facts. The policy of the municipality says that they can follow a decision that grants a card, as transitions ([RFC-062](/rfcs/rfc-062)), and requires neither. The app offers both as forms of their own, which ask for the decision.

A fact that another authority establishes is work for that authority's cell ([RFC-061](/rfcs/rfc-061)). When an application for a parking card comes in, the municipality's policy requires the advice of the GGD; the GGD's tab shows the request, and the authority's tab shows that it waits. The GGD records the advice in its own chronicle, holding the application as `received`, and nothing lands in the municipality's chronicle. When the municipality decides, it asks the GGD's cell what the advice says, and that cell answers from its own chronicle. While a request for a fact is open, the cell's tab shows that fact only as the request. A `vastleggen` step for the advice needs no reference. A fact that holds the values a single open request takes from its record answers that request; when two requests match, the app refuses the step and asks which record the fact is for.

What a cell answers is often no output of a decision. A payment or a balance is the answer of a reduction. A step can therefore list under `antwoorden` what a cell of the case should answer once the step is done, on the step's play date. Each entry names an output as `<regelwerk>#<article>#<output>` under `bron`, the parameters under `invoer`, and the value under `verwacht`. Without `cel` the case's own cell answers. The cell computes the answer as it prefills a form (`Cell::consult`), so `bron` is an article of a law or of the cell's own policy that binds the reduction's answer, never the reduction itself ([RFC-056](/rfcs/rfc-056)):

```yaml
- stap: vastleggen
  feit: fictieve_vergunningwet#4#leges_betaald
  verwijst_naar: vergunning
  invoer: {bedrag: 5000}
  antwoorden:
    - bron: fictief_beleid_leges#1#betaalde_leges
      verwacht: 5000
```

The guide beside the page asks the cell for these answers after the step and shows each one beside the value the scenario expects.

Some answers matter on a day when nobody acts, such as what has been paid two weeks after a decision. A `toetsen` step does nothing: it carries `antwoorden` and a `datum` no earlier than that of the step before, and no cell, fact, values or outcome. The guide marks it done once the play date reaches its day. A parameter of an answer can name the record of a step by that step's `kenmerk`, written as `{kenmerk: <naam>}`. The app replaces it with the id of that record. The step must be the same step or an earlier one. A kenmerk that no step gives, or that only a later step gives, makes the case fail to load. The test case in `tests/procedure-zonder-awb/` ends with a check step:

```yaml
- stap: toetsen
  datum: 2026-03-02
  antwoorden:
    - bron: fictief_beleid_leges#1#betaalde_leges
      verwacht: 0
```

Outside a scenario the authority sees these answers as well. A field of a UI spec element can carry `answer: {from: <output>, decision: <parameter>}`. The authority's tab then shows the element beside each decision its cell took under the deciding article. It shows what the cell answers on the play date, with the decision's id as the parameter that `decision` names. The page writes an amount in euros when the output's `type_spec` says `eurocent` or `euro`. A field of the same element with `visibility: asked` becomes an input for a value no rulework holds, such as a rate of interest. Each answer whose article takes a parameter by that name receives it. An output the law does not hold, or an article without the named parameter, shows as a line that says so. No case of this repository uses such a field at the moment. For a fictional policy whose article 1 takes the decision as the parameter `besluit`, one looks like this:

```yaml
elements:
  - id: UI1
    element: betaling van de leges
    fields:
      - name: betaald_op_besluit
        visibility: shown
        answer:
          from: fictief_beleid_betaling#1#betaald_op_besluit
          decision: besluit
```

The harness names no step of a procedure. It submits under an article, decides on a submission, decides ex officio and sends a copy of a decision; the law says what each does. When a case loads, `src/casus.rs` lists the submissions its rulework establishes (`produces` with `requests`), each with the cell that the `competent_authority` of the requested article names, and the decisions a cell takes ex officio. An appeal is therefore played only in a case with a court among its cells, and rulework without the Awb loads and plays. Which output holds a decision taken in another's place follows from its type (`decision`), not from its name.

A scenario can use these steps directly. A step gives its record a `kenmerk`, and a later step acts on it through `verwijst_naar`:

```yaml
- stap: indienen
  artikel: fictieve_vergunningwet#1
  kenmerk: aanvraag
  invoer: {aanvrager: A. Voorbeeld, meerderjarig: true}
- stap: beslissen
  verwijst_naar: aanvraag
  kenmerk: vergunning
- stap: ambtshalve
  artikel: fictieve_vergunningwet#3
  verwijst_naar: vergunning
```

The authority's tab has a form for a decision its cell takes ex officio. The authority picks the article and, if the new decision concerns an earlier one, that decision. It then fills in what the article asks. At a `stap: ambtshalve` step of a scenario, the form starts from the step's article and values. Outside such a step, the form chooses no article until the authority picks one, so a single click cannot take a decision nobody meant. The Rust scenario tests in `tests/procedure-zonder-awb/` play a fictional law with such a step, with no objection and a withdrawal ex officio. The three cases of this repository still write their scenarios in Awb steps (`aanvraag`, `bezwaar`, `beroep`), and the frontend reads the Awb by name in one module, `frontend/src/awb.js`.

Everything runs in the visitor's browser. The cell, the engine and the app's core (`kern.rs`, `casus.rs`) compile to WebAssembly in this crate, with the feature `wasm`. No server holds state. Each browser tab holds its own session with a case: the chosen case, its cells and their chronicles. This is not the login to the portal, which the cookie keeps. The tab saves the session in `sessionStorage` after every step, so a reload goes on where it was and two tabs never touch each other's session.

Most laws and regulations of the State come from the regelrecht corpus. Case rulework sits beside its case file, in `casussen/<id>/regulation/nl/`. That holds even where two cases share a municipality: the parking card and the business parking permit each keep their own policy of Wilgendaal. `regulation/nl/` holds the rest. Today that is the Wet digitale overheid, a law the regelrecht corpus does not hold yet, and the policy by which Wilgendaal announces its decisions (Awb 3:41). Both parking cases need that one policy, and two copies of it would conflict when `just bdd-chrono` loads every case at once. A case runs on the shared rulework its file lists under `corpus`, on the rulework in its own directory, which counts without being listed, and on the reductions of its cells whose answers that rulework reads. A cell two cases share, such as the municipality of Wilgendaal, therefore brings into each case only the reductions whose answers that case reads. The other case's policy stays out. Other rulework neither runs nor acts on the case, even with a hook on every decision. A case file may not list anything under `casussen/`, and rulework under `casussen/<id>/` needs the case file `<id>.yaml` beside it.

The browser gets the whole corpus in one bundle, `bundel.json`, without the scenarios. The register names the directories under `corpus` for `chronolexografie` in `pocs/registry.yaml`: the PoC's own corpus and the directories it takes from the regelrecht corpus. `frontend/scripts/copy-assets.js` builds the bundle from them. A test in `src/bundel.rs` fails when the PoC's own directory holds shared rulework or a cell that no case lists. `script/deploy-filters.mjs` finds the PoC's own corpus through the cargo graph, because it sits in the crate's directory. It lists the directories from the regelrecht corpus by hand. `script/deploy-filters.test.mjs` keeps that list equal to the register.

The scenarios run as bucket A over this corpus. `just bdd-chrono` loads the shared regulation, that of every case and the directories from the regelrecht corpus, as `script/chrono-regulation-dirs.sh` lists them, but runs only the scenarios in the PoC's own directories (`--own`). The scenarios beside a law in the regelrecht corpus are bucket A of that corpus. CI runs the same in the `bdd-demo` job. `just validate`, the type check and the cross-law check cover the corpus as well.

A static PoC can also load cases from another repository, as a source. The register lists each source under `sources`, with its repository, branch and path, and with `token_env`, the env var that holds the token for that repository. The path names a folder, or a manifest that makes the source from directories elsewhere on the branch, so a repository laid out for other work serves as a source without moving anything. Under `directories` the manifest maps each directory of the source to a directory of the repository, and `repo_root` is the path from the manifest's own directory to the repository root, such as `../..`. An optional `ui_spec` names one file of the repository, the UI spec of the source, which the portal serves at the root of the source as `ui_spec.yaml`; a source that is a folder holds that file at its root itself. A case that keeps a `ui_spec.yaml` in its own directory of the source (`casussen/<id>/ui_spec.yaml`) shows that UI spec instead of the source's. The file must be YAML and lie outside the directories the source is made of. Chronolexografie reads from it how the application form fills and shows each field (below), and which answers an element shows beside a decision (`answer`, described above). A UI spec lists its elements under `elements`. The older form, `elementen` with a `prefill` map per element, is still read. A UI spec with neither list, or with both, is refused. The source then shows a message, its forms are not prefilled, and no answers show beside a decision (`packages/poc-chronolexografie/src/ui_spec.rs`). The portal serves a source at `/<slug>/bron/<name>`, behind the PoC's own password (`packages/poc-portal/src/bron.rs`). It fetches the branch from the GitHub API with the token and keeps each fetch for 60 seconds. A push to that branch reaches the PoC within a minute, without a build of regelrecht. The token stays in the portal and never reaches the browser.

The UI spec says how the application form fills and shows the fields the law asks. A field with `fill: {from: <output>}` is prefilled from that output, and the applicant may change it. The system fills a field with `fill: {by: system}`, and the form shows it read-only. With only `by: system`, the login fills it with the claim of the same name, and the field stays empty when the login gives none. The field the login puts its key in (`veld` under `inloggen`, above) is always the login's, whatever the UI spec says of it. A second key under `fill` names something other than the login to fill it: `from: <output>` for what the cell answers for that output, `value` for a fixed value, `submission: date` for the day the form submits on, or `submission: requested_decision` for the article whose decision the application asks for (`requests`). A form on a portal can fill the channel of the application with a fixed value this way, and the date of the application (Awb 4:2) with `submission: date`.

A field with `visibility: hidden` does not show at all. The application still holds it, with whatever fills it, so a hook that reads the field gets its value. In a case with a login step, an application without a session does not come through the form; it counts as one on paper. The system then fills nothing, and the scenario step names what the application holds.

A field may also carry `label` and `help`: how a screen names it and the line under it. They apply per field name, across every form, and the PoC refuses two elements that give one field a different label or help. The PoC passes them on with its forms (`teksten`), and `VeldInvoer.vue` in `packages/frontend-shared` shows them where a caller hands them over.

An element with an `answer` is not part of the form. The PoC refuses a UI spec in which two elements disagree about a field: one hides it or fills it by the system while another asks it, or one prefills it while another has the system fill it.

An element with an `assist` describes an invulhulp: screens shown one after the other that record nothing. Each screen under `screens` has an `id`, a `title` and `help`, and one of two keys. With `article: <regelwerk>#<article>` it asks the parameters of that article, and the cell executes the article and shows every output. With `submission: <regelwerk>#<article>` it shows the application form of that submission. The law decides which fields a screen asks; the field texts above decide how they look. Under `fill`, a field of a screen takes an output of an earlier article screen, as `from: <regelwerk>#<article>#<output>`, without executing it again. The field may also be an input of the screen's article: the screen then shows it as known and passes the value under the input's name. The engine uses that value instead of resolving the input, and does not run the article the input points to. A field under `fill` can also take a fixed value, as `value: <value>`, which the screen passes without showing it. An article screen lists under `ask` the inputs of its article that the user fills in instead of the engine resolving them; an input asked and left empty, where the law allows that, counts as absent. The UI spec is refused when a source names no earlier screen, a `fill` has both or neither of `from` and `value`, a screen asks a field it also fills, or a `submission` screen asks anything. A case is refused when a screen's article is not in force, a `submission` is no submission of the case, the source's article has no such output, the screen does not ask the field, an `ask` names no input of the article, or a `value` names no parameter or input of it (`src/ui_spec/invulhulp.rs` and `src/kern/invulhulp.rs` in `packages/poc-chronolexografie`). How a value stands on a screen is the UI spec's to say as well. An amount the law gives `unit: eurocent` and the UI spec gives `format: euro` is typed and shown in euros, with at most two decimals, and the article gets eurocent; without it the screen shows the bare number. The engine and the law format do not change, and the factor follows from the unit: loading a case refuses `format: euro` on a field with another unit, and on a name no article screen shows. Only an article screen converts: a submission form, also the one an invulhulp shows, keeps the amount in eurocent, as its prefill and its record hold it. A label or a line of help names a value the law gives as `{<regelwerk>#<article>#<name>}`, such as `{wet_op_de_zorgtoeslag#3#vermogensgrens_verzekerde}`. The screen then shows the definition under that name in the version in force on the play date, an amount in `unit: eurocent` in euros, so the UI spec repeats no amount from the law. Only the texts of the fields and of an invulhulp may carry one. Loading a case refuses a reference to a value the article does not define on the play date, or to a table or list (`src/kern/wetswaarden.rs`). A yes-or-no field with `widget: checkbox` is one checkbox, labelled as a statement ("Ik heb een zorgverzekering"). With `widget: choice` it is a question with the answers yes and no and neither chosen at first. The screen does not compute, and a submission form does not submit, while a question the law requires stays unanswered. The [invulhulp PoC](#invulhulp) plays one.

A manifest may also name `berichten` and `berichtteksten`: the templates of the messages to the citizen and the house style of the authority, which the portal serves at the root of the source as `berichten.yaml` and `berichtteksten.yaml`. A template binds to one record: the decision of an article, the submission an article establishes, or a fact an article requires. It gives each output of that record a place in the letter and computes nothing.

What a message must show follows from the law. For a decision whose procedure has the stage `BEKENDMAKING`, that is its own outputs and those of every hook the engine fires on it at that stage, such as the remedy that Awb 3:45 requires to be stated. The PoC checks the templates against the law of each case on its play date. A missing template, or a required output without a place, refuses the templates for that case: the case still plays, and the source says why (`packages/poc-chronolexografie/src/berichten.rs`).

The PoC also reads from a decision which submissions the law names against it. A hook that fires on the decision may give the kind of a submission as an output, as Awb 3:45 gives `BEZWAAR`. The law then names that submission against the decision when the article that decides on it takes the contested decision as a parameter of type `decision`. The last day comes from the output that the submission reads its deadline from. A screen reads beside it whether the decision still stands and whether the last day has passed. Where no hook gives a kind, the law names no submission, so the PoC lists no appeal against the decision on an objection as long as the Awb leaves that unmodelled (`packages/poc-chronolexografie/src/rechtsmiddel.rs`).

A source holds the same directories as the corpus: `casussen/`, `regulation/nl/` and `cells/`. A case from a source runs on that source alone. It brings its own Awb and every other rulework it needs, and nothing of the regelrecht corpus takes their place. A case id that is already taken is set aside, and the app says so.

A source with `verborgen: true` in the register keeps its cases off the PoC's choice screen, and its notices too. The address of such a case still opens it. Opening the PoC with `?alle-casussen` shows the hidden cases in that browser and marks their cards, and `?alle-casussen=uit` hides them again; the browser remembers the choice in `localStorage`. Hiding is not access control. Anyone with the PoC's password can still open the case's address or fetch `/<slug>/bron/<name>`.

The engine a source runs on follows from the source itself. `pocs/engines.txt` lists the engines the portal offers, each with its first and last schema version: the engine in the image and the [engine releases](/operations/ci-cd#engine-releases). On every fetch the portal reads the `$schema` of each rulework with `machine_readable`, and picks the engine that supports them all. A rulework with only text does not count. The cases of a source on a release open in the app of that release, at `/<slug>/<tag>/<case>` behind the same password. When a source migrates, it moves to the other app at the next fetch, and old addresses are sent on in both directions.

If no engine supports every version, the portal answers `422` for the source, with each version and a rulework that names it. The ranges in the list do not overlap: the engine in the image still loads schemas older than v0.10.0, but the portal does not offer it for them. A source on v0.8.26 to v0.9.0 therefore has no engine here until it migrates. An address that names a case the app does not have shows the errors of every source, also of a hidden one.

When GitHub fails, the portal serves its last good copy. A fetch that takes longer than 15 seconds counts as failed. Without a copy it answers `502`, and without a token `503`. A source that is not available never stops the app: a banner gives the reason, and the other cases play as before. Errors in the source show only when the page loads, because the CI of regelrecht never sees the source. To work on one locally without a token, set `POC_BRON_<NAME>` to a folder or a manifest (see [Running locally](#running-locally)).

The third proxied PoC is wetsgeschiedenis, in `packages/poc-wetsgeschiedenis/` with its frontend in `frontend-poc-wetsgeschiedenis/`. It plays the parliamentary papers of a bill onto its text: the notes of amendment on their date and the adopted amendments on the date of the vote. It measures the result against the Senate's amended bill, the Staatsblad or the BWB text, and shows the explanatory memorandum and the rest of the file per article, in the order the papers appeared. Next to the bills it ships with (in `corpus-poc/wetsgeschiedenis/`), a visitor can look up any act by its BWB id, or a bill still before parliament by the number of its parliamentary file, since such a bill has no BWB id yet. The service then reads on wetten.overheid.nl which parliamentary files made and amended it, fetches the chosen one from officielebekendmakingen.nl and the Tweede Kamer's Gegevensmagazijn, plays it, and adds it to the list. It can also follow the whole act through time, every version on wetten.overheid.nl, with every transition played from its Staatsblad. The service is Rust (axum), the frontend Vue around the generated viewer. The replay chain stays Python: the service runs `werker.py` as a process per task, which fetches with curl and reports every outside call back to the service's log (`GET /api/log`, `GET /api/diagnose`). The chain in `afspeler/` is exported from the case repository where it is developed, so fixes belong there. Tasks run one at a time in a queue: what a visitor asks for goes before the background, where the service fetches the parliamentary files of an act newest first and attaches their explanatory text to the transition they made. An act with many versions comes in two steps: first the newest forty, then in the background its whole history. Before 1995 wetten.overheid.nl links no parliamentary file to a version. The files that made such an act, like the first tranches of the Algemene wet bestuursrecht (1989 to 1993), exist only as scans with OCR from Staten-Generaal Digitaal. The chain finds them by the act's title and the queue fetches them first. They are read, not played: the bill numbered its articles differently (3.2.2, later 3:3), so per version of the bill each article is matched by its text to the oldest version on wetten.overheid.nl, and each paper is read in the numbering of its own date. What is fetched is shared by every visitor; it lives in `WG_DATA` and is gone after a restart unless that is a volume. The component needs outbound access to wetten.overheid.nl, zoek.officielebekendmakingen.nl, repository.overheid.nl and gegevensmagazijn.tweedekamer.nl. The same chain runs without the service through the `law-wetsgeschiedenis` skill, which fetches into a local cache and answers per article and lid for an agent drafting a regelwerk.

### invulhulp

The invulhulp runs the core of chronolexografie as WASM in the browser, on an empty bundle and one source: the files that `corpus-poc/invulhulp/bron.yaml` names. That manifest takes the parking card case from chronolexografie, with the UI spec from `corpus-poc/invulhulp/ui_spec.yaml`.

The second case is the S&O-verklaring under article 23 of the Wet vermindering afdracht loonbelasting en premie voor de volksverzekeringen. It lives in `corpus-poc/invulhulp/casussen/` with its own UI spec at `casussen/s_en_o_verklaring/ui_spec.yaml`. The first screen of that UI spec executes article 1 of the act: does the company count, and does the work? The second executes article 23 and takes both answers as the inputs that article reads from article 1. These screens rebuild a check RVO offers, without its name or texts, and the register's `voorbehoud` links to the real one.

The third case is the price cap on energy in 2023, under the Subsidieregeling bekostiging plafond energietarieven kleinverbruikers 2023. Its first screen executes article 2.1, the quantities of electricity and gas up to the volume cap. The second executes article 5.2 with those quantities bound, and gives the lower final bill per energy carrier. The regulation applied only to 2023, and the register says so.

The fourth case is the zorgtoeslag. Its first screen executes article 8 of the Algemene wet inkomensafhankelijke regelingen and gives the toetsingsinkomen. The second executes article 2 of the Wet op de zorgtoeslag with that income bound. Like the first screen, it asks inputs that would otherwise come from a register (`ask`), such as whether the person has a partner. The third divides the yearly amount over twelve instalments under article 22 of the Algemene wet inkomensafhankelijke regelingen. The first two screens pass `bsn` as a fixed value, because their articles name a person and the invulhulp has none. The register's `voorbehoud` says this is not the trial calculation of Toeslagen and links to it.

With more than one invulhulp in the source, the page lists them first and the user picks one. The build reads the manifest with `frontend/scripts/bron-dev.js` of chronolexografie and copies its WASM build. The form on each screen is the one RegelHet shows (`frontend-regelhet/src/gedeeld/`), imported rather than copied, so `frontend-poc-invulhulp/` holds only the steps between screens. Nothing leaves the tab and no application is sent.

`npm run dev -w poc-invulhulp` starts it on port 7190, after `just poc-chronolexografie-wasm`.

### The gate

One shared password per PoC, read from `POC_PW_<SLUG>` (the slug in capitals, hyphens as underscores). The portal will not start when a PoC in the register has no password, since that PoC would otherwise be open to anyone.

The passwords are user env vars on the ZAD component `poc`, set in the ZAD Operations Manager; zad-cli has no command for them. A preview copies the env vars from production when it is created, so a preview made before a password existed fails to start with `NoPassword`.

After a correct password the portal sets an HMAC-signed cookie that names the slug and an expiry. The signing key is `POC_COOKIE_SECRET`, separate from the passwords so that rotating one password leaves the other PoCs' cookies valid. The cookie only says "this browser knew the password"; a PoC's own login, such as napp's, sits behind it unchanged. The redirect after signing in stays under the PoC's own prefix, and the content security policy is `POC_CSP` from `packages/auth/src/security_headers.rs`. The details are in `gate.rs`.

### The policy assistant

A static PoC can have `assistent: true`. The image then also carries `packages/poc-assistent/`, a Node server that runs the Claude Code CLI headless with MCP tools specific to one case, and `start.sh` starts one process per case on localhost, from port 3600 upward, and exports `POC_ASSISTENT_<SLUG>` so the portal knows where to forward `/<slug>/api/...`. Without a `CLAUDE_CODE_OAUTH_TOKEN` or `ANTHROPIC_API_KEY` no assistant starts, `/api` answers `503`, and the app hides its assistant panel.

The list of cases comes from `POC_ASSISTENT_CASUSSEN` in `start.sh`, not from the register; its default is `terugbetaalregimes nieuwkomersbekostiging`. A new PoC with `assistent: true` therefore also needs that default or the variable changed.

### Image and deployment

`packages/poc-portal/Dockerfile` builds the engine and chronolexografie to WASM, the portal's design-system bundle from `frontend-poc-portal/`, each static PoC with its own base path, and the Rust binary. The portal and the proxied PoCs deploy as four ZAD components, `poc`, `napp`, `regelhet` and `wetsgeschiedenis`; see [Deployment](/operations/deployment). Only `poc` is published on the web. The image builds WASM from two crates the portal does not depend on: the engine and `regelrecht-poc-chronolexografie`. `script/deploy-filters.mjs` therefore ties the `poc` component to those two and to the portal binary, so a change to the engine or the cell rebuilds the image. The corpus of chronolexografie lies in that crate's directory and comes with it.

### Build commit

`GET /_version` answers with the regelrecht commit the image was built from, without a password: `{"commit":"<40 hex characters>"}`. A test harness reads it to run its scenarios against the commit that is live. A slug cannot contain an underscore, so no PoC can take this path.

The `build-poc` job in `.github/workflows/deploy.yml` passes `github.sha` to the Dockerfile as the build argument `REGELRECHT_COMMIT`, and `version.rs` reads it when the binary is compiled. On a pull request that is the test-merge commit GitHub builds, not the head of the branch. It can be fetched as `refs/pull/<n>/merge` only until the next push to the branch or to main replaces it. The image is rebuilt only when `script/deploy-filters.mjs` finds a change that touches it. After a merge that does not touch the image, the endpoint still names the older commit. The image is then the same at both commits, so scenarios give the same result against either.

The answer is fixed at compile time and nothing from outside can change it. A value that is not exactly 40 lowercase hex characters becomes `"unknown"` at compile time, and so does a missing one in a local build. A build argument therefore cannot put other text into the response. The handler reads nothing from the request, not the path, the query, a header or a cookie. serde_json writes the body, which goes out as JSON with `Cache-Control: no-store`; the portal adds no CORS headers to it.

## Running locally

```bash
just poc
```

This builds the engine and chronolexografie to WASM, the design-system bundle and the static PoCs into `.poc-static/`, then starts the portal at `http://localhost:8611`. The recipe sets the local cookie key and the password `demo` for every PoC; both are dev-only values written in the Justfile, and production reads its own from ZAD.

`just poc-build`, the step behind it, names the static PoCs one by one (`terugbetaalregimes`, `nieuwkomersbekostiging`, `regels-op-een-plek`, `chronolexografie` and `invulhulp`), as does `packages/poc-portal/Dockerfile`. Neither is derived from the register, so a new static PoC has to be added to both by hand.

`just poc-chronolexografie` builds chronolexografie as WASM and starts its own Vite dev server, without the portal.

To work on a source without a token, point `POC_BRON_<NAME>` at a local folder that has the layout of the source, or at a manifest in a local checkout. A relative path counts from the repository root, where `just` starts:

```bash
POC_BRON_<NAME>=<checkout-of-the-source>/path/to/bron.yaml just poc-chronolexografie
```

The Vite dev server then answers the route of the source from that folder (`frontend/scripts/bron-dev.js`), and so does the portal under `just poc`. The folder is read again on every request, so an edit shows after a reload. With the same variable, `cargo test -p regelrecht-poc-chronolexografie` loads every case in the folder and plays its example to a decision. Without it, a case from that source shows "bron niet beschikbaar" and the test skips the folder.

`just poc` starts none of the proxied PoCs and no assistant. A proxied card answers `503` until its `POC_UPSTREAM_<SLUG>` points at a running backend. `just poc-regelhet` runs the linked servers of RegelHet below `/regelhet/` on port 7180, so `POC_UPSTREAM_REGELHET=http://127.0.0.1:7180 just poc` shows it through the gate. For the assistant, run `just poc-assistent <case>` in a second terminal (it needs `CLAUDE_CODE_OAUTH_TOKEN` or `ANTHROPIC_API_KEY`) and start the portal with the matching variable, for example `POC_ASSISTENT_TERUGBETAALREGIMES=http://127.0.0.1:3600 just poc`.

The Vite dev server has no app of a release: it runs every source on the engine of this checkout.

### Playing the scenarios of a source

The scenario test of chronolexografie (`packages/poc-chronolexografie/tests/scenarios/`) plays the scenarios of a source the way it plays the PoC's own cases. A source needs no test runner of its own:

```bash
just poc-chronolexografie-scenarios <checkout-of-the-source>/path/to/bron.yaml <report-folder>
```

The recipe runs `cargo test --test scenarios` with two variables. `POC_BRON` names the manifest or folder of the source. `POC_SCENARIOS_UIT` is optional and names a folder for the reports. A relative path in either counts from the repository root. Without `POC_BRON` the test plays only the PoC's own cases.

The test chooses every case of the source and plays each scenario step by step, with the step's `invoer` over the case's `voorbeeld`. It compares `uitkomst` on a decision, a decision on objection, and a new decision after a court ruling (`opnieuw_beslissen`). It compares `uitvoer` on three kinds of step. On an application, the outputs are what its receipt computes (`wat_volgt`). On a decision, they are its own outputs. On a decision on objection, they are its outputs together with those of the new decision it holds. A generic step compares the outputs of the record it makes. An `uitkomst` or `uitvoer` on any other kind of step is an error, so nothing passes unchecked. On any step the test asks the answers under `antwoorden` once the step is done; an answer that differs, or that the cell refuses, makes the step wrong.

A step written as text is skipped. When a step leaves out a field the form asks, the report notes it. On a submission or a record the field is sent empty; from the findings of a decision it is left out, as on the page.

A decision on a submission goes through `kern::toetsen_en_beslissen`: first the check of what the deciding article itself asks the authority, such as the admissibility of an objection, then the decision, the two calls the page makes. Such a judgement that the step does not give counts as `false`, like an unchecked switch on the page.

The test does not stop at the first wrong step. It fails at the end with one line per wrong step, such as:

```
voorbeeld_subsidie, 'Geregistreerd: verleend', step 2: output 'subsidie_verleend': expected false, got true
```

The report folder gets `laden.json` and one `scenario-<case>-<nn>.json` per scenario, written before the test fails. `laden.json` has two keys:

| Key | Holds |
|-----|-------|
| `bron` | What became of the source: `naam`, `versie`, `fout`, `fouten`, `meldingen` and the ids under `casussen` |
| `casussen` | Per case: `casus`, `gekozen`, `kies_fout`, `scenarios` (their number), and `vormen`, the forms on the playing date, or `vormen_fout` |

A scenario report:

| Key | Holds |
|-----|-------|
| `casus`, `scenario`, `index` | The case, the name of the scenario and its place in the case |
| `fouten` | The number of wrong steps |
| `stappen` | Per step `nr` and `soort`. A step as text has `tekst`. An action has `datum`, `verhaal` and `verwacht`, and where they apply `kreeg`, `uitvoer` (per output `uitkomst`, `verwacht`, `kreeg`, `klopt`), `antwoorden` (per answer `bron`, `cel`, `verwacht`, `kreeg`, `klopt`, and `fout` when the cell refused), `leeg_gelaten`, `geweigerd` and `fout` |
| `metingen` | Per record a step added to a chronicle: `na_stap`, `cel`, `gram`, `waarom` for a decision, `wat_volgt` for a submission |

## Configuration

### Portal

| Variable | Default | Purpose |
|----------|---------|---------|
| `POC_COOKIE_SECRET` | none, required | Key for the cookie signature, at least 32 characters |
| `POC_PW_<SLUG>` | none, required per PoC | The password for that PoC |
| `POC_STATIC_DIR` | `/app/static` | Root of the built static PoCs and of `/_assets` |
| `POC_PORT` | `8000` | Listening port |
| `HOSTNAME` | set by the platform | The pod name; the portal derives the deployment name (`regelrecht`, `pr123`) from it to address proxied PoCs in-cluster |
| `POC_UPSTREAM_<SLUG>` | derived from `HOSTNAME` | Address of a proxied PoC, overriding the in-cluster default; for local development |
| `POC_ASSISTENT_<SLUG>` | set by `start.sh` | Address of the assistant for that PoC |
| `CLAUDE_CODE_OAUTH_TOKEN` | none | Token for the Claude Code CLI the assistant runs on; without it (and without `ANTHROPIC_API_KEY`) no assistant starts |
| `ANTHROPIC_API_KEY` | none | Alternative to the OAuth token |
| `POC_ASSISTENT_CASUSSEN` | both assistant cases | Space-separated list of cases `start.sh` starts an assistant for |
| the `token_env` of a source | none | Token for that source's repository, named in the register: a fine-grained token with only Contents read. Without it the cases of that source are unavailable |
| `POC_BRON_<NAME>` | none | A local folder or manifest that replaces the source `<name>`, without a token; for local development |

Passwords and tokens live only in the platform's environment, never in the repository.

### napp

napp runs as its own component and reads its own variables. The defaults below are the binary's; the image sets the port to `8000`, the base path to `/napp/` and the database to `/data/napp.db`.

| Variable | Default | Purpose |
|----------|---------|---------|
| `DATABASE_URL` | `sqlite:napp.db?mode=rwc` | SQLite database |
| `NAPP_PORT` | `8400` | Listening port |
| `NAPP_BASE_PATH` | `/` | Path prefix; must match the portal path, because the portal forwards `/napp/...` unchanged |
| `NAPP_STATIC_DIR` | `dist` under `frontend`, relative to the working directory | Built frontend |
| `NAPP_LAW_DIR` | `law` | Directory with the law YAML napp runs on (`corpus-poc/napp/law/` in the image) |
| `NAPP_MOCK_SSO` | on | Demo login next to real SSO; `0` switches it off |
| `BASE_URL` | none | Public base URL, read by the shared auth crate |
| `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_DISCOVERY_URL` | none | SSO Rijk through the shared auth crate; without them only the mock login is available |
| `OIDC_REQUIRED_ROLE` | realm membership | Role required after login; unset, membership of the ZAD realm is enough |

### regelhet

The image of [RegelHet](./regelhet#behind-the-poc-portal) sets the port to `8000`, test mode, the store in memory and the surface `all`. It runs `regelrecht-regelhet-poc`, which starts the servers of `packages/regelhet/instanties.yaml` (`REGELHET_INSTANTIES`) in one process, each under a path below `/regelhet/` ([The PoC host](./regelhet#the-poc-host)). It builds the screens once with `POC_BASE=./`; each server names its path in the page. Because every server lives below `/regelhet/`, the portal keeps one slug and one password for them.

### wetsgeschiedenis

The image sets the port to `8000`, the base path to `/wetsgeschiedenis/`, the built frontend to `/app/static`, the shipped timelines to `/app/vast` and the data directory to `/data`. `just poc-wetsgeschiedenis` runs it locally.

| Variable | Default | Purpose |
|----------|---------|---------|
| `WG_PORT` | `8420` | Listening port |
| `WG_BASE_PATH` | `/wetsgeschiedenis/` | Path prefix; must match the portal path |
| `WG_STATIC_DIR` | `dist` under `frontend-poc-wetsgeschiedenis/` in the repository | Built frontend, made by `npm run build` |
| `WG_VAST_DIR` | `corpus-poc/wetsgeschiedenis/gegevens` | The timelines the image ships with |
| `WG_DATA` | `data` under `packages/poc-wetsgeschiedenis/` | Fetched papers and timelines |
| `WG_MAX` | `150` | How many fetched files and acts are kept; the oldest goes first |

## Further reading

- [Shared Frontend Package](./frontend-shared) - the saved-state, variant and runner modules the static PoCs use
- [Demo](./demo) - the one public entry on the index
- [Deployment](/operations/deployment) - the `poc`, `napp`, `regelhet` and `wetsgeschiedenis` components

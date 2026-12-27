---
title: "Chronolexography"
description: "How RegelRecht records legal facts as dated entries in the chronicle of the organization that establishes them, and answers later questions from that chronicle."
---

A cell is an organization that keeps a record of the legal facts it establishes. Each fact goes into the cell's own chronicle (*kroniek*) as a dated entry, called a chronolexogram. When a later question comes up, such as "was this permit granted before?", the cell answers it from that chronicle. The vocabulary comes from the [Chronolexografie position paper](https://chronolexografie.nl/position-paper/) and [RFC-022](/rfcs/rfc-022). The position paper has a sequel, [Chronolexografie als staatsboekhouding](https://doi.org/10.5281/zenodo.25056210) (2026), which works the design out further. [The open questions page](/concepts/chronolexography/open-questions) notes where it differs from regelrecht.

This page shows how RegelRecht implements it. The design is in [RFC-046](/rfcs/rfc-046) and [RFC-048](/rfcs/rfc-048). What is still open is in [Open Questions in Chronolexography](/concepts/chronolexography/open-questions).

Recording is an optional layer on top of the law ([RFC-046](/rfcs/rfc-046)). The procedure that a cell follows, from application to appeal, is modeled in the law itself ([Applications, Decisions and Objections](/concepts/administrative-procedures)).

| Part | Role | Where |
|---|---|---|
| Cell | Keeps its chronicle. Records submissions and takes decisions through the engine | `cells/<cell>/` of a corpus, `packages/cel` |
| Reduction | Reads the chronicle and gives an answer under a name | `cells/<cell>/reductions/`, or `cells/reductions/` for one of no cell |
| Policy | Says that an open term of the law takes a cell's answer | `regulation/nl/uitvoeringsbeleid/` |
| Engine | Executes the law and asks one cell per question. Stores nothing | `packages/engine` |

The paths are relative to the root of a corpus. The cells and cases in this repository are in the corpus of the [PoC](/components/poc-portal#chronolexografie), `packages/poc-chronolexografie/corpus/`.

## A cell

A cell is a directory with a file `cel.yaml` and its reductions, one directory per `$id` under `reductions/`. `Cell::open` opens the cell with the chronicle stored on disk. `Cell::in_memory` opens it with an empty chronicle.

```yaml
# cells/<cell>/cel.yaml
name: Het college van burgemeester en wethouders van Voorbeeldstad
category: college van burgemeester en wethouders
answers:
  eerder_vergunning_verleend: reductie_eerder_vergunning_verleend
executors:
  beleid_vergunningen_voorbeeldstad#7#vergunning_verzonden: system
```

The law names a role, not an organization ([Competent Authority](/concepts/competent-authority)). The engine matches a role of type `INSTANCE` to the cell's `name`, and a role of type `CATEGORY` to its `category`.

`answers` is the cell's catalogue. It lists the answers the cell gives, and for each one the reduction of its own that computes it. The catalogue holds no logic. When the catalogue names a reduction that the cell does not keep, the cell refuses to open.

`executors` says who records a fact that an article firing as a hook requires (`required_when` on an item under `acts`, `requires[].when` before schema v0.10.0, [RFC-060](/rfcs/rfc-060)): `system` for a coupling the cell holds, `person` for someone who records the fact by hand. A fact it does not name is for a person. `Cell::pending_facts` derives the pending facts from the chronicle, `Cell::record_pending_fact` records one, and `Cell::record_system_facts` asks a coupling to do the work for every pending fact it gives to a system, and records the fact for each piece of work that succeeded. `Simulated` is a coupling that lets all work succeed; the PoC uses it. A fact another authority establishes is never the cell's work, whatever `executors` says: it waits for the cell of that authority, which finds it with `Cell::requests_due` and records it with `Cell::record_requested_fact` ([RFC-061](/rfcs/rfc-061)). Neither reads the other's chronicle; they ask each other ([Asking another cell](#asking-another-cell)).

## What a chronicle holds

A chronicle holds three kinds of entry. An executogram is a fact that an article requires, recorded by the cell that establishes it.

| Kind | Recorded by | Where the fields come from |
|---|---|---|
| Submission (`AANVRAAG`, `BEZWAAR`, `BEROEP`) | `Cell::record_submission` | The submission item of the article, and the hooks on it |
| Decision (`BESLUIT`, `UITSPRAAK`) | `Cell::decide`, `Cell::decide_after` | The inputs of the deciding article, including the findings |
| Executogram (`EXECUTOGRAM`) | `Cell::record_executogram` | A fact that an article below schema v0.10.0 declares under `requires` without a kind ([RFC-051](/rfcs/rfc-051)); from v0.10.0 every fact is an act of a declared kind |

```json
{
  "id": "019a1b2d-…",
  "kind": "BESLUIT",
  "basis": "wet_voorbeeld#3",
  "recording_actor": "gemeente_voorbeeldstad",
  "sequence": 4,
  "recorded_at": "2026-10-20T09:14:03.512204Z",
  "recorded_on": "2026-10-20",
  "refers_to": "019a1b2c-…",
  "fields": { "bsn_aanvrager": "999993653", "medische_beoordeling": true },
  "outputs": { "vergunning_verleend": true, "bezwaartermijn_einddatum": "2026-12-01" },
  "law_versions": [
    { "law_id": "wet_voorbeeld", "valid_from": "2026-01-01", "hash": "sha256:4f1c…" }
  ]
}
```

A chronolexogram does not copy anything the law already says. The law in force on `recorded_on` tells where each field came from and on what legal basis. To see which fields were the authority's findings, the cell takes the decision again (a replay). The chronicle only grows: entries are added in date order and never changed.

Each entry's `sequence` fixes its place in the chronicle, and `recorded_at` holds the moment the entry was written. The chronicle sets both when it appends an entry, whatever the caller put there, and neither goes back. `recorded_at` is the time of the machine, so under a test clock it may lie on another day than `recorded_on`. This follows the sequel to the position paper, *Chronolexografie als staatsboekhouding* (§3.5): "De volgorde in een kroniek ligt vast in het volgnummer; bij elk nummer staat de vastleggingstijd. Die loopt niet terug." A question reads a chronicle up to and including a sequence number. A question by day reads up to the last number recorded on or before that day, as the paper has it: "Een vraag naar een moment wordt vertaald naar het laatste volgnummer tot dat moment." The day of an entry stays `recorded_on`. An entry kept before entries were numbered has neither field; it takes its number from its place when the chronicle is read back, and has no moment.

A submission and a decision do name the law they rest on. `law_versions` lists, once each, every rulework version whose articles ran when the entry was recorded, and the version of each reduction whose answer it took: the `$id`, the `valid_from` and a hash of the content. That is a reference, as a decision letter cites the article it rests on. What a reduction reads in turn is not listed.

A cell in `packages/cel` keeps one chronicle. The position paper lets a cell keep several chronicles (chronolexokronieken), and building that is on [the open questions page](/concepts/chronolexography/open-questions).

A step records in exactly one chronicle. The position paper says that "elke vastlegging gebeurt dus in exact één chronolexogram", and a recording is atomic only within that chronicle. Order does not exist across chronicles either. So a step never writes a copy or a receipt into the chronicle of another cell. A cell that needs what another cell recorded asks that cell, which reduces its own chronicle and answers ([RFC-048](/rfcs/rfc-048)). In the PoC, the scenario player in `packages/poc-chronolexografie/tests/scenarios/` checks this after every step it plays, and `a_step_records_in_one_chronicle` checks it on a fictional case built for the purpose.

## Recording and deciding

- `Cell::record_submission` runs the article that establishes the submission. It runs that article at the node its submission fills (below schema v0.10.0, the stage named after the kind of submission), so the hooks on the submission run too. A required field that is missing goes under `missing`, because an incomplete application is still an application (Awb 4:5). The moment the law counts from is the day the cell records the submission. A submission may refer to a decision (`refers_to`). An objection does, and holds that decision as a field of type `decision`. From schema v0.10.0, a hook on the submission reads what the decision and its announcement hold as `$act.refers_to.<name>`, such as the end of the objection period in Awb 6:9. It reads them as the cell held them when it recorded the submission, so an announcement recorded later leaves the outcome as it was. Below v0.10.0, a submission that holds the decision as such a field takes its values over under the same names. On those versions, a submission without such a field, such as an application for a duplicate of what the decision granted, takes nothing over and holds its own values. The cell does not store what the article and its hooks give. `Cell::submission_outputs` computes it again from the fields, under the law in force on `recorded_on`. The cell itself answers each open term the article reaches, from its chronicle up to the submission. Another cell answers as it knew things on `recorded_on`, so a record it makes on a later day leaves the outcome as it was. A decision on the submission computes it the same way, for example whether an objection came in time (Awb 6:9).
- `Cell::decide` takes the id of a submission in the chronicle that asks for this decision. It then runs the later stages. The engine gets the article of that submission as `taken_on`, so a hook on the decision can read what it was taken on ([Hooks](/concepts/hooks-and-reactive-execution)). A decision taken ex officio has no submission. It gets the article of the record it refers to, and no `taken_on` when it refers to none. A date a later stage requires is what a hook of an earlier stage gave under that name, such as a day of announcement set by policy. When such a hook gives no date, the later stage cannot run and the decision is not taken. Only where no hook of an earlier stage gives a date under that name does the cell take the day of the decision. On schema v0.10.0 the transitions say this themselves ([RFC-062](/rfcs/rfc-062)). The decision runs the node its item fills. A field its kind of act marks with `act_date` gets the day the cell records the decision. Any other date is the authority's to supply. When the decision is taken again, that date is computed again as well, so a date of the first decision never carries over. A finding is what the authority itself decides on an open norm in a single case. Findings are passed separately from the parameters. Some outputs have the type `decision`, such as a new decision taken on an objection. The cell checks each of those that is not null by taking it again under its own article, and keeps it as the value of that output. It also records it as a decision of its own, referring to the decision that took it, so the hooks on its act fire ([Objection](/concepts/administrative-procedures#objection)). Replaying that record replays the decision that took it, and a record that no longer holds what the value holds does not replay.
- `Cell::announce` records the announcement of a decision as a record of its own ([The day a decision is made known](/concepts/administrative-procedures#the-day-a-decision-is-made-known)). It runs the stages of the announcement, with the decision's values as what they read.
- `Cell::record_executogram` records a fact completely or not at all. `Cell::record_executogram_referring` records one that refers to an earlier entry. To change a fact, the cell records a new executogram. The old one stays.

The code of the cell names no article of any law. Everything it checks comes from the law. The cell refuses:

- a field that the law does not give, and a field of the wrong type;
- a `moment` that the submitter supplies;
- a decision on an id that is not a submission asking for it;
- in a decision, a value from the caller that the law takes from somewhere else;
- a finding of the wrong type on a term of the deciding article;
- a fact that the article does not require, or a fact under an article that is not in force that day;
- a fact with a field named `id`, because the rows use `id` for the executogram itself;
- a fact whose `competent_authority` does not name the cell.

The engine refuses a finding that no article in the decision asks for, and a finding of the wrong type.

Sometimes a decision has an output with a different legal character than the deciding article. That output stays a value inside the decision. For example, a judgment can hold the decision that the court sets in place of the annulled one. The court's cell does not record that decision as a decision of its own.

## Answering from the chronicle

A reduction reads what the cell recorded earlier and gives an answer under a name, such as `eerder_vergunning_verleend` ("was this permit granted before?"). It is the only kind of rulework that reads a chronicle.

```yaml
# cells/gemeente_voorbeeldstad/reductions/reductie_eerder_vergunning_verleend/<valid_from>.yaml
regulatory_layer: REDUCTIE
execution:                         # shortened
  parameters: [bsn_aanvrager]
  input:
    - name: besluiten
      type: array
      source:                           # one row per decision under art. 3
        projections: reductie_besluit_voorbeeld#besluit
        where: {bsn_aanvrager: $bsn_aanvrager}
  output:
    - name: eerder_vergunning_verleend
```

The law itself never asks the cell. The deciding authority's policy does. It fills the open term of the law with the cell's answer:

```yaml
# beleid_vergunningen_voorbeeldstad, art. 1 (UITVOERINGSBELEID)
implements:
  - {law: wet_voorbeeld, article: '3', open_term: eerder_vergunning_verleend}
execution:
  input:
    - name: antwoord
      nullable: true
      source:
        reduction: eerder_vergunning_verleend
        parameters: {bsn_aanvrager: $bsn_aanvrager}
```

This policy article is called a binding: it binds the open term to the answer.

- Each cell decides for itself how it reduces. The engine only asks it for an answer by name. The cell in `packages/cel` uses what the engine offers: rulework of its own kind (`REDUCTIE`) in the cell's own directory. The directory says whose reduction it is, so the reduction names no `competent_authority`. Each article of a reduction with a `machine_readable` is an aggregate, which plays the records of the chronicle, or a read model, which reads aggregates (`source.projections`) and may call policy for a norm. One file may hold both. Which forms earlier schema versions allowed is in the [version history](/reference/schema#version-history). A rule that only combines other rulework reads no chronicle and is no reduction; it belongs in the authority's policy.
- A reduction may also call a reduction of no cell, in `cells/reductions/`. Such a reduction has no chronicle of its own, and no cell gives it as an answer. It reads the chronicle of the cell that runs the reduction that calls it.
- A reduction never calls a reduction of another cell, because that reduction would read the wrong chronicle. The corpus loader of the PoC refuses such a call.
- The engine asks the cell for the answer wherever the binding runs. The cell then runs the reduction that its catalogue names for that answer. Because the binding is an article of policy, its value becomes the value of the term, even when that value is null. A finding of the authority cannot replace it ([Inversion of Control](/concepts/inversion-of-control#policy-that-fills-an-open-term-with-a-cells-answer)). Sometimes the cell has no answer and the authority should judge the case itself. The policy then says so with an open term of its own (`decided_per_case_by`).
- The engine does not ask the cell when a parameter of the binding is unknown, for example a number that the article reading this law did not pass on. The input is then unknown for the same missing facts ([RFC-036](/rfcs/rfc-036)). A reduction asked about nobody would refuse to run, and that would fail the whole decision, also where this input does not decide it. A call to another law passes an unknown on to a parameter the target declares optional; the engine does not, because it does not see how the cell's reduction declares its parameters. A null parameter is handled in the cell of `packages/cel`. If the reduction needs the parameter and does not declare it nullable, the cell stays silent, and the binding says what then holds.
- The loader refuses `source.projections` outside a `REDUCTIE`, as it does the older `source.decisions` and `source.facts`. It refuses `source.reduction` outside such a binding.

### Playing the chronicle forward (experimental)

A reduction with a `projection` declares a state, a few named properties each with a type, and says per article what a record under it does with that state. A property starts from the value of its type: false for a boolean, 0 for a number or an amount, null for a string or a date, and an empty list for an array.

A property may be empty, such as the number of inhabitants of a district that has none on record. It then declares `nullable: true`, as a parameter or an output does, and starts as null instead of false or 0. A step may set it to null, and a read model skips or counts the empty ones with an `EQUALS` against null. A string or a date may hold null without it. An array is never null; each cell of an array with columns may be. Without `nullable`, a null that reaches a boolean, number or amount fails the step, and the loader refuses a step that fills such a property from a source that may be null.

```yaml
state:
  - {name: inwonertal, type: number, nullable: true}
```

The engine plays the chronicle forward, record by record, one aggregate per record of a kind (`per`, see [One aggregate per decision](#one-aggregate-per-decision-experimental)). A read model answers from their last states.

A step names the article its records rest on, such as `test_chronicle_effects#3`. Where the article gives more than one kind of record, a third segment names the kind (`#BESLUIT`; in a reduction below schema v0.10.0 `#BESCHIKKING`, which names the same records). Where it requires more than one fact, the third segment is the name of the fact in lower case (`#plaats_gehuurd`). `per` takes the same notation. The loader refuses a step that could apply to more than one of them. From schema v0.10.0 a step and `per` name their record as the address of an act instead, in full names: `{kind: algemene_wet_bestuursrecht#BESLUIT, article: parkeerverordening_fictief#2}`. The rules per schema version are in the [version history](/reference/schema#version-history).

What a record does with the state is law, so a step does not compute it. It is written like an article: its `input` takes outputs of a law through `source.regulation`, with parameters from a field of the record (`$record.<field>`) or a property of the state (`$state.<property>`). Its `actions` give properties of the state their values. A value is a bare reference: an input of the step, a field of the record or a property of the state. A property no action names keeps its value. In the parking-card test, article 7 of the test law says that a grant gives the applicant a card, and article 8 says that a card handed in is gone:

```yaml
steps:                                # shortened
  - record: test_chronicle_effects#1#BESCHIKKING
    input:
      - name: in_bezit_na_besluit
        type: boolean
        source:
          regulation: test_chronicle_effects
          output: in_bezit_na_besluit
          parameters:
            in_bezit: $state.in_bezit
            kaart_verleend: $record.kaart_verleend
    actions:
      - output: in_bezit
        value: $in_bezit_na_besluit
  - record: test_chronicle_effects#5
    input:
      - name: in_bezit_na_inlevering
        type: boolean
        source:
          regulation: test_chronicle_effects
          output: in_bezit_na_inlevering
    actions:
      - output: in_bezit
        value: $in_bezit_na_inlevering
```

A step is a function of the record and the state before it. It passes no parameter of the question, so the fold depends on the chronicle alone; a day the question asks about is compared in an article of the law when the question is answered. The engine calls the law in the version in force on the day the record was recorded, not on the calculation date. The output a step takes may read nothing else: no `input` and no open term, directly or through another output it reads. Another output of the same article may read either. `$referencedate` is the day of the record.

When the reduction loads, the loader checks each step against the laws it already holds, and the engine checks again when it plays. In the trace, the call hangs under the node of the record, which shows every property the step set, before and after.

#### Which records count

What one record does with another stays in the law as well. An article declares it in `acts[].effects` (`produces[].effects`, and for a fact `requires[].effects`, before schema v0.10.0): `revokes`, optionally only `when` a boolean of the same record is true: an output of a decision, a non-nullable parameter of any other item, such as a withdrawal, or a field of its kind. That an item is no decision follows from the transitions of its procedure, so the engine refuses an output there when the article runs, not when it loads. A decision on a well-founded objection revokes the contested decision this way. The receipt of a copy of a court ruling ([RFC-053](/rfcs/rfc-053)) revokes the decision it refers to when the ruling annuls it:

```yaml
# test_chronicle_effects, article 11 (fictional, v0.10.0)
acts:
  - kind: TOEZENDING
    parameters: [vernietigd]
    effects:
      - revokes: refers_to
        when: $vernietigd
```

`revokes` has one meaning: the record does not count, from the start (ex tunc). That covers a decision revoked on objection, a decision the court annuls, and a ruling annulled on further appeal, which brings back what it annulled. A change from a later day on (ex nunc), such as a suspension or a withdrawal "met ingang van" a date, is no effect. It is a step of the reduction with a date property, as for any other change of state, and the law compares that date with the day asked about.

A record counts unless a later record that itself counts revokes it. A revoked record revokes nothing, so what it alone revoked counts again. Because this never depends on the state, the engine decides it first, in one pass from the last record back. It then runs the steps of the records that count, in the order the cell recorded them. The trace shows the first phase as a `COUNTS` node and the steps as a `FOLD` node.

`refers_to` names, on every record, the record this record is about: a submission the decision it contests, a decision the submission it was taken on, a fact the record it concerns. A decision taken on no submission, such as a withdrawal ex officio, refers to the decision it affects; the cell takes one with `Cell::decide_ex_officio`. A decision revokes only a record its `refers_to` reaches, directly or through the records it refers to in turn: the decision on an objection reaches the contested decision through the objection. The effect still names the record through a parameter of the article, such as `revokes: $bestreden_besluit`; `refers_to` only limits which record that may be, and the cell refuses another. The rule counts no fixed number of steps and knows no procedure, so a decision on objection and a new decision after the court annulled one follow it alike.

A correction of a recorded fact is a fact of its own. One that corrects a single field has a step that sets that property and leaves the rest. One that says an earlier fact was wrong from the start revokes it, and a new fact takes its place. The tests are in `packages/cel/bdd/features/corrections.feature`.

A policy reaches a projection the normal way: the binding asks the cell, and the cell plays its chronicle through the reduction's projection with the parameters the binding passes. The engine refuses a reduction with a projection on every path that bypasses the chronicle: asked directly, from another rulework, at a stage, or with a `state` the caller passes. The tests are in `packages/cel/bdd`.

### One aggregate per decision (experimental)

A state holds one value per property. One state per person breaks down once a person holds several decisions, each with its own days, such as two business parking permits of one company. A projection therefore plays one aggregate per record of a kind (`per`). Each such record is the root of an aggregate. The aggregate holds the root and every record that refers to it through `refers_to`, directly or through another record of the aggregate. Another record of the root's kind that refers into the aggregate is an aggregate of its own and counts in this one for its effects only. A root that does not count applies no step; the other records of its aggregate that count still apply theirs.

```yaml
# reductie_bedrijfsparkeervergunning (PoC), article vergunning
projection:
  per:
    kind: algemene_wet_bestuursrecht#BESLUIT
    article: parkeerverordening_fictief#2
  state:
    - {name: besluit_datum, type: date}
    - {name: vergunning_geldig_tot, type: date}
  steps:
    - record:
        kind: algemene_wet_bestuursrecht#BESLUIT
        article: parkeerverordening_fictief#2
      actions:
        - {output: besluit_datum, value: $record.dag_van_verlening}
        - {output: vergunning_geldig_tot, value: $record.vergunning_geldig_tot}
```

A projection per record answers no question of its own and has no `execution`. A read model reads its aggregates with `source.projections`, which names the article of the aggregate (`<regulation>#<article>`). It gets one row per root the chronicle holds on the calculation date: the last state of its aggregate, with the root's `id`. With `where`, it reads only the roots whose field or output of a given name equals a parameter of the reading article, such as `kvk_nummer: $kvk_nummer`. An article of policy says what the rows mean on the day asked about.

`where` matches only a field or an output that the law declares for the root record. It does not read the state of the aggregate, `refers_to` or the record's `id`. The engine refuses any other name when it loads the read model or plays its aggregates, because no root would match it. To filter on the state, use a `FOREACH` over the rows.

A decision put in the place of another on objection is a decision of its own, so it is the root of an aggregate of its own. It refers to the decision on the objection that took it, and counts only while that decision counts: when the court annuls the decision on the objection, the contested decision counts again and the new decision in its place is gone (`a_grant_on_objection_the_court_annulled_no_longer_counts` in `packages/cel/tests/appeal_across_cells.rs`). The engine reads this from the records: the decision on the objection holds the new decision as a value under the article the new one rests on. A step reads the id of its own record as `$record.id`, the record it refers to as `$record.refers_to`, and from schema v0.10.0 its variant, such as TOEKENNING, as `$record.variant`. An aggregate can keep which of its records grants the permit, and the record it rests on, by storing those ids in its state.

A step may also name an act the article performs at a stage of its procedure without producing it, such as `<article>#BEKENDMAKING`. From schema v0.10.0 that step names the announcement by the decision it refers to: `{kind: algemene_wet_bestuursrecht#BEKENDMAKING, refers_to: {kind: algemene_wet_bestuursrecht#BESLUIT, article: <article>}}`. The announcement refers to its decision, so it joins the decision's aggregate. That is how a reduction applies Awb 3:40: the step on the decision keeps what it decided, and the step on the announcement makes it count.

A row does not say whether its root counts. A root that does not count applies no step, so a property its step sets keeps its start value. A reduction that needs to know therefore has its step on the root set a property of its own, such as `verleend`, which a revoked root leaves false.

A recorded fact is played the same way, one aggregate per recorded instance, with `per` naming the fact where its article requires more than one. Real legislation often lays down two acts in one article, so the article stays whole rather than being split to suit the reductions. The step on the root copies the fields of the fact into the state, and the read model gets one row per instance. A revoked root keeps its row, with the start values of its state, so a read model that counts rows has to skip it.

A fact may hold a table, such as the result of a polling station with the number of votes per list. The law declares it as a parameter of type `array` with its `columns`: one row per element, one value per column. The state then has a property of type `array` with the same columns, and the step on the root copies the whole array. A list of rows has one type everywhere, `array`, whether it is a parameter, an output or a property of the state. A parameter may declare its columns, and in the state an array always does:

```yaml
# test_reductie_uitslagen (fictional), article uitslag
projection:
  per: test_uitslagen#1
  state:
    - {name: stembureau, type: string}
    - name: lijsten
      type: array
      columns:
        - {name: aanduiding, type: string}
        - {name: aantal_stemmen, type: number}
  steps:
    - record: test_uitslagen#1
      actions:
        - {output: stembureau, value: $record.stembureau}
        - {output: lijsten, value: $record.lijsten}
    - record: test_uitslagen#2   # a correction that refers to the result
      actions:
        - {output: lijsten, value: $record.lijsten}
```

The loader checks that the columns of the state match those of the fact, where the fact declares them. The cell does not check a recorded fact against those columns, and a column of type `amount` declares no unit. The rows are checked once a step puts them in the state. A row lacking a column holds null there. A row with a column the array does not declare, or with a value that is not of its column's type, fails the step. A step replaces the array and never adds rows to it, so a correction that refers to the result gives the whole new array. The read model reads the array as a field of each row, `$uitslag.lijsten`, and iterates over it with a `FOREACH` inside the `FOREACH` over the rows. The inner one sees the element of the outer one. The tests are in `packages/cel/bdd/features/tables.feature` and `packages/engine/tests/projection_table.rs`.

The engine plays each aggregate on every question, in the version of the reduction in force on the calculation date. The trace of the reading input holds a `PROJECTION` node per aggregate, with its `COUNTS` and `FOLD`. The cell gives the records of its chronicle for it (`Chronicle::records`); `evaluate_projection` plays a read model on the records it is given.

## Documents between cells

Each actor keeps its own chronicle. The law sends documents from one actor to another. With an appeal, the court receives a copy of the contested decision together with the notice of appeal (Awb 6:5 lid 2). After the judgment, the parties receive a copy of it (Awb 8:79 lid 1). A cell takes in another cell's document as a copy. It never reads the other cell's chronicle.

- `Cell::afschrift` makes a copy of one of the cell's own decisions. The copy holds the chronolexogram, the decision value from a replay in that cell, and `about`: what the submission behind the decision had received. When a field of type `decision` holds an id, the copy holds the value of that decision instead, nested in the same way. Only the cell that took the decision makes a copy of it.
- `record_submission` with `Reference::Received(&copy)` records a submission against a decision of another cell. The chronolexogram then holds `received: {from, id}` instead of `refers_to`. Its field of type `decision` holds the decision value itself, because this cell cannot replay the other cell's decision. `received` also keeps what the copy's announcement held (`announced`) and the kind and the day of the decision (`decision`), so `$act.refers_to` reads the same when the cell computes the submission again.
- `Cell::record_receipt` records that the cell received a copy. It does so as an executogram of the fact that the law requires for it. The receipt refers to the cell's own decision that the copy is about.
- `Cell::decide_after` decides on a submission again. It needs a later chronolexogram, such as a receipt, that refers to the last decision on that submission. The new decision holds that chronolexogram as `after`. This rule names no article. Whether the earlier decision still counts is up to whoever reads the chronicle.

The cell refuses these:

- a copy of something that is not a decision;
- a copy of its own decision, offered back to it;
- from schema v0.10.0, a submission against another cell's decision that holds no field of type `decision`, because the cell keeps the copy only as the value of such a field and a hook could not read it again;
- a receipt for a decision that the copy is not about, or a receipt dated before the decision in the copy;
- a second receipt of the same copy, so a copy sent twice is recorded once;
- a decision taken again without such a later chronolexogram;
- a fact that refers to a record not in the chronicle.

When it opens a chronicle, the cell checks `after` and every receipt in the same way, and that a fact that refers to a record without having received a copy refers to one before it. A reduction reads receipts like any other recorded fact. The row of a receipt also gives the decision it is about, under `refers_to`. [RFC-053](/rfcs/rfc-053) gives the design, for the appeal to the administrative court.

## Asking another cell

A cell knows the other cells of its sphere only by the questions they answer. It never reads their chronicles. The position paper allows no processing outside the cell ("Op geen enkele wijze is bewerking hiervan buiten de cel mogelijk") and has reduction take place in the cell that holds the chronolexograms, at the request of whoever asks. In `packages/cel` the questions are the trait `SphereCell`, and a sphere is a list of `&dyn SphereCell`:

- who are you: `recording_actor` and `authority`;
- what do you answer, from your chronicle up to sequence number N or as you knew things on day D: `known`, which the engine asks as it asks any answerer ([Answers of other cells](#answers-of-other-cells));
- which facts do your records require of me: `required_of`;
- on which day did you record fact F for my record R: `fact_recorded_on`.

An answer names the sequence number it read up to (`last_sequence`). The same question up to that number gives the same answer, also after the asked cell recorded more that day.

`Cell` answers them from its own chronicle. A competent cell builds its work list (`Cell::requests_due`) by asking every other cell `required_of` and taking off the executograms in its own chronicle. The requiring cell finds a fact done by asking `fact_recorded_on`. `required_of` leaves in what the asking cell already recorded, because only that cell knows; asking it back would make two cells ask each other in a circle. For the same reason a fact that waits for another (`after`) whose earlier fact the asked cell finds nowhere comes back with that earlier fact named in `Required::after`, and the asking cell looks for it in its own chronicle.

A cell in this process keeps no sphere of its own, so `required_of` takes the other cells beside the asker (`beside`) and derives with those and the asker. A cell on another server would ignore that argument.

One outcome differs from when the competent cell read the chronicle itself. When the requiring cell's sphere holds two cells of the competent authority, the work list of the competent cell fails, also for a fact it already recorded or whose `after` is not met yet. Before, it failed only for a fact still open. Both are a setup error. `packages/cel/tests/cell_of_the_sphere.rs` checks the rest: a cell known only by its answers gives another cell the same pending facts, work list and decision as the cell itself.

## Answers of other cells

A decision can take other cells along, such as the Chamber of Commerce for the business parking permit. Suppose a binding fills an open term that has its own `competent_authority`. The engine then asks the cell in the call that the term names: the deciding cell, or a cell the decision took along ([Competent Authority](/concepts/competent-authority#who-answers-an-open-term)). If the term names no competent authority, the engine asks the cell of the authority that holds the policy. One binding can combine the answers of several cells, one per term. A cell that does not have the answer in its catalogue stays silent.

The cell that runs the decision needs a legal basis to use the answer of another cell ([RFC-056](/rfcs/rfc-056)). Either the binding is in its own policy, or a law gives the term to the holder of the policy: the term names that holder as competent, and the holder's own cell gives the answer. A court that decides the case itself (Awb 8:72 lid 3 onder b) takes the decision of the administrative body, and decides for that body (`Call::decides_for`). Without a basis the engine refuses before it asks the other cell. An answer from the deciding cell's own chronicle needs none. A prefilled form has a check of its own. `Cell::consult` takes an output of a law or of the cell's own policy, never of a reduction or of another authority's policy. The engine checks any binding in that source as above.

One question goes to one cell. If the call holds more than one cell that the term names, the decision fails. The engine never merges answers. Which cell of a category should answer is an [open question](/concepts/chronolexography/open-questions).

Synthesis is what the asking article does with those answers. It takes answers from different cells, each to its own question, and makes one outcome of them. The business parking permit, for instance, follows from what the Chamber of Commerce records about the company and from the municipality's own record of permits. Each cell reduces only its own chronicle.

A decision cites every answer it took, in `sources`. The *staatsboekhouding* paper asks this of a decision (§5.6): it states "op welke gegevens het is gebaseerd: welke lexostatussen, uit welke kroniek, met welke afspeellogica in welke versie, met welke parameters en tot en met welk volgnummer". A source holds the provenance of the answer (the cell, the chronicle it read, the answer, the reduction by `$id`, article and `valid_from`, and `last_sequence`), the parameters the binding passed, and the value. The sequence number counts in the named chronicle. For now every cell keeps one chronicle, named `chronicle` (`CELL_CHRONICLE` in the engine), and a source kept before sources named their chronicle reads as one from it. The hash of the reduction stays in `law_versions`. An answer that came from a server elsewhere also keeps the answer as that server signed it, a compact JWS, under `signed`:

```json
"sources": [
  { "answerer": "fictieve_keuringsdienst", "chronicle": "chronicle",
    "answer": "keuring_goedgekeurd",
    "law_id": "reductie_keuring", "article": "1", "valid_from": "2026-01-01",
    "records_read": 3, "last_record": "019a1b2e-…", "last_sequence": 7,
    "parameters": { "bsn_aanvrager": "999993653" }, "value": true,
    "signed": "eyJhbGciOiJFZERTQSJ9.…" }
]
```

`Cell::citing` gives the decisions that rest on what a cell recorded in its chronicle up to a sequence number: each cites an answer of that cell that read that far in that chronicle. A correction of record 5 of `fictieve_keuringsdienst` thus finds the decisions that read up to it or further. Its replay tells whether the record counted in each. The cell reads this from the decisions and keeps no list beside them. A decision taken before decisions cited their sources has none, and is never among them.

## Explaining a decision

The cell stores no reasons. It explains a decision by taking it again.

- `Cell::explain` takes the decision again on its original day, with the law the corpus now holds in force on that day. It reads its own chronicle up to the decision, and asks each cell the decision cites up to the sequence number its answer read. A cited cell may record more on the same day, and the replay does not see it. It fails if the outcome differs.
- The replay asks every other cell as that cell knew things on the day of the decision. This includes each cell the decision cites no answer of, and every cell when the decision keeps no sources. A cell that gave no answer did so because the answer is not in its catalogue, its reduction was not yet in force, or a parameter named nobody. Its records change none of these, so it is silent again. An answer of null is an answer, and the decision cites it.
- `Cell::law_since` compares the `law_versions` of an entry with the corpus, without a replay. It names each version that is gone, has other content, or has been replaced on the day of the entry by a later version.
- `Cell::findings` reads from that replay which findings counted.
- In the trace of the decision, the node of a cell's answer holds the run of the cell's reduction. That run includes the `PROJECTION` node and, under each record that counted, the law calls of its step. The engine asks the cell for this run only in a traced execution.
- `Cell::explain_answer` runs a reduction again on its own, for one answer of a decision.

A changed rulework and a different outcome are two findings. A correction that leaves the outcome alone still replays, and `law_since` names it. A different outcome fails the replay, and the error names the ruleworks that changed since. The replay does not refuse a changed version, because that would make every decision unexplainable after any edit of a rulework it ran. Replaying under the recorded version is an [open question](/concepts/chronolexography/open-questions).

## Try it

- `cargo test --manifest-path packages/cel/Cargo.toml` runs the tests of the cell.
- The [PoC portal](/components/poc-portal#chronolexografie) plays the cases in a browser.

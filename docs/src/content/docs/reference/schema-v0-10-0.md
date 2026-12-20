---
title: "Schema v0.10.0: Changes and Migration"
description: "What schema v0.10.0 changes against v0.9.0, construct by construct, with the old and the new form side by side and how to move a rulework across."
---

Schema v0.10.0 is a breaking version. Its design is [RFC-062](/rfcs/rfc-062): a hook fires on an act, and the articles that place one act after another compose the procedure. This page walks through every construct that changed, with the form a rulework took up to v0.9.0, the form it takes now, the reason in a sentence or two, and what to do when you move a rulework across. The one-line summary is in the version history on [Schema Reference](/reference/schema#version-history), and the field definitions are generated below it.

The new examples come from the ruleworks this version moved: the Algemene wet bestuursrecht (Awb), articles 49 and 51 of the BABW, and article 13a of the Leerplichtwet 1969. An old example is the same article as it stood before.

You do not have to move. A rulework on v0.9.0 or earlier keeps loading unchanged; see [What stays readable](#what-stays-readable) at the end.

## Hooks fire on an act

**Before.** A hook named a legal character and the name of a stage, or the kind of a submission:

```yaml
# algemene_wet_bestuursrecht, article 3:45 (before)
hooks:
  - hook_point: pre_actions
    applies_to:
      legal_character: BESCHIKKING
      stage: BEKENDMAKING

# algemene_wet_bestuursrecht, article 4:2 (before)
hooks:
  - hook_point: pre_actions
    applies_to:
      submission: AANVRAAG
```

**After.** `applies_to.act` is required and names the kind of act the hook fires on. `legal_character` and `variant` narrow it to an act that concerns a record with that characteristic or variant. `basis` narrows it to the act performed in the run of one article.

```yaml
# algemene_wet_bestuursrecht, article 3:45
hooks:
  - hook_point: pre_actions
    applies_to:
      act: BEKENDMAKING

# algemene_wet_bestuursrecht, article 4:2
hooks:
  - hook_point: pre_actions
    applies_to:
      act: AANVRAAG
      legal_character: BESCHIKKING

# algemene_wet_bestuursrecht, article 6:23
hooks:
  - hook_point: pre_actions
    applies_to:
      act: BEKENDMAKING
      basis: algemene_wet_bestuursrecht#7:11
```

`stage`, `submission`, `established_by` and `decision_type` are gone from a hook. What a narrowing looks at depends on the act. A decision is narrowed on its own `legal_character` and variant, and an announcement on those of the decision it announces. An application refers to nothing yet, so it is narrowed on the item its transitions lead to, also when that item is taken in another article or another law.

**Why.** A stage name belonged to the stage list that defined it, so a hook that named one depended on how the Awb happened to call its stages. An article of law speaks of acts: 3:45 says what the announcement states, whatever comes before it ([Hooks fire on acts](/rfcs/rfc-062#hooks-fire-on-acts)).

**Migrate.** Replace `{legal_character: K, stage: S}` with `{act: <the act S performs>}`, and keep `legal_character: K` only when the article limits itself to that kind. Replace `{submission: K}` with `{act: K}` and `established_by: X` with `basis: X`. A hook on a decision that named no stage fired at the decision: give it `act: BESLUIT`. Read the article again for each hook, because the mechanical rewrite keeps a filter the text may not have. 3:45, 3:46 and 6:7 speak of "een besluit", so they lost their `legal_character`; 4:2 is about the application for a beschikking, so it gained one.

The concept is explained on [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution#hooks-on-acts-schema-v0100).

## `acts` in place of `produces`

**Before.** `execution.produces` was one object, such as `{legal_character: BESCHIKKING, decision_type: TOEKENNING}`, or a list of items that each named their kind in `type`:

```yaml
# leerplichtwet_1969, article 13a (before)
produces:
  - type: AANVRAAG
    requests: leerplichtwet_1969#13a
  - type: BESCHIKKING
    decision_type: TOEKENNING
```

**After.** `execution.acts` lists the acts performed under the article, which have the article as their `basis`. Each act names its `kind`, the word `act_kinds[].kind` and `requires[].kind` use for the same thing. A hook and a transition keep `act: <KIND>`. `acts` is always a list, also with one act, and `kind` is required:

```yaml
# leerplichtwet_1969, article 13a
acts:
  - kind: AANVRAAG
    parameters: [bsn_jongere, eerste_verlofdag, laatste_verlofdag]
  - kind: BESLUIT
    legal_character: BESCHIKKING
    variant:
      output: verlof_verleend
      cases: {'true': TOEKENNING, 'false': AFWIJZING}

# an article with one act
acts:
  - kind: BESLUIT
    legal_character: BESCHIKKING
    variant: TOEKENNING
```

**Why.** An article does not produce an act. It is the ground on which the act is performed, and the act cites it as its `basis`. With the object form gone there is one shape to read and to write. The object form had fields a list item lacked, such as a leftover `submission: {kind}`, and those go with it.

**Migrate.** Rename `produces` to `acts` and `type` to `kind`. Write an object form as a list of one act and give it a `kind`. The loader refuses `produces` in a rulework on v0.10.0, and `acts` in one on an earlier version, so the key changes together with `$schema`.

## A beschikking is a besluit

**Before.** BESCHIKKING was a kind of its own, in the `type` of an item and in `legal_character`, and a hook on a decision named it.

**After.** Awb 1:3 declares one kind, BESLUIT (lid 1). A beschikking is a besluit "dat niet van algemene strekking is" (lid 2), so it is a BESLUIT that carries `legal_character: BESCHIKKING`. An act carries `legal_character` beside its `kind`:

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49
acts:
  - kind: AANVRAAG
    parameters: [bsn_aanvrager, kaart_als_bestuurder, kaart_als_passagier]
  - kind: BESLUIT
    legal_character: BESCHIKKING
    variant:
      output: gehandicaptenparkeerkaart_verstrekt
      cases: {'true': TOEKENNING, 'false': AFWIJZING}
```

The decision on an objection under 7:11 is a BESLUIT without `legal_character`: the article speaks of a "beslissing op het bezwaar", not of a beschikking. The variants AFWIJZING and BELEIDSREGEL are declared on BESLUIT in 1:3, and GOEDKEURING in 10:25. A narrowing on `legal_character` is a comparison of strings. There is no hierarchy of kinds.

**Why.** The Awb defines the besluit and then says which besluiten are beschikkingen. Two kinds side by side made a hook on "every besluit", such as 3:46, either fire on one of them or need two entries.

**Migrate.** Write `type: BESCHIKKING` as `kind: BESLUIT` with `legal_character: BESCHIKKING`, and an object form `{legal_character: BESCHIKKING}` as an act `{kind: BESLUIT, legal_character: BESCHIKKING}` in `acts`. Declare a variant of your own on BESLUIT. A record address in a reduction, such as `<law>#<article>#BESCHIKKING`, becomes `#BESLUIT`.

## The rulework that defines a kind declares it

**Before.** The kinds of act were a fixed list in the schema (`legal_character` had an `enum`, and so did the `type` of a `produces` item), and which kinds were submissions was a list in the code.

**After.** An article declares the kinds of act its text defines under `act_kinds`, and their variants under `act_variants`. A kind carries the fields every record of it holds; the field that holds the date of the act carries `act_date: true`.

```yaml
# algemene_wet_bestuursrecht, article 1:3
act_kinds:
  - kind: BESLUIT                           # lid 1
  - kind: AANVRAAG                          # lid 3
    fields:
      - name: datum_ontvangst               # 4:13 counts from receipt
        type: date
        act_date: true
act_variants:
  - kind: BESLUIT
    variant: BELEIDSREGEL                   # lid 4
  - kind: BESLUIT
    variant: AFWIJZING                      # lid 2, "de afwijzing van een aanvraag"

# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 51
act_kinds:
  - kind: AFGIFTE
    fields:
      - name: dag_van_afgifte               # lid 1, "vanaf de dag van afgifte"
        type: date
        act_date: true
```

A kind belongs to the rulework that declares it. Its full name is `<$id>#<kind>`, such as `algemene_wet_bestuursrecht#BESLUIT`. The short name is enough as long as one rulework in force declares the kind; when two do, the short name is an error and the full name says which one is meant.

Beside the kinds it already had, the Awb now declares HOREN in 7:2, the hearing before the decision on an objection, and MEDEDELING in 7:12, the notice that follows the announcement of that decision. The former stage BEHANDELING is gone: it was a period, not an act.

**Why.** The meaning of a kind comes from the statute that defines it, so the declaration sits with that statute. A special law that defines a kind of its own, such as the issue of a parking card, declares it without a change to the schema ([section 2 of the RFC](/rfcs/rfc-062#2-the-rulework-that-defines-a-kind-of-act-declares-it)).

**Migrate.** Declare a kind or a variant only in the article whose text defines it, and give it a field only where an article of the law names that value. AANVRAAG has `datum_ontvangst` because 4:13 counts from it; BESLUIT has no date field, because no article counts from the day a decision is taken. A rulework that uses the Awb's kinds declares nothing and names them. A variant the statute names but does not define, such as TOEKENNING in BABW 49 ("verstrekt"), is declared by the rulework that uses it, with a comment that says it is your own choice.

## Transitions in place of a procedure block

**Before.** The Awb held a top-level block `procedure` with lists of stages, and each stage listed the dates it required. An item chose a list with `procedure_id`, and an application named the decision it asked for with `requests`:

```yaml
# algemene_wet_bestuursrecht (before)
procedure:
  - id: beschikking
    default: true
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: AANVRAAG
        requires:
          - name: aanvraag_datum
            type: date
      - name: BESLUIT
        requires:
          - name: besluit_datum
            type: date

# leerplichtwet_1969, article 13a (before)
produces:
  - type: AANVRAAG
    requests: leerplichtwet_1969#13a
  - type: BESCHIKKING
    decision_type: TOEKENNING
```

**After.** No rulework holds a procedure as a whole. The article whose text places one act after another says so, in `procedure_transitions` in its `machine_readable`, with a comment that names the lid:

```yaml
# algemene_wet_bestuursrecht, article 1:3
procedure_transitions:
  # Lid 3: een aanvraag is een verzoek "een besluit te nemen".
  - from: AANVRAAG
    to: BESLUIT

# algemene_wet_bestuursrecht, article 3:41
procedure_transitions:
  - from: BESLUIT
    to: BEKENDMAKING

# algemene_wet_bestuursrecht, article 7:2
procedure_transitions:
  - from: BEZWAAR
    to: HOREN
  - from: HOREN
    to:
      act: BESLUIT
      basis: algemene_wet_bestuursrecht#7:11
```

`from` and `to` each name a kind, or an object that narrows it by `basis`, `legal_character` or `variant` as a hook does, or a list of either. A transition runs from act to act. It has no `when`: it is a possibility, not a duty, and orders two acts only when both happen. A period is no act, so a deadline stays an output of a hook on the act it counts from. The Awb's other transitions are 7:11 lid 1 (BEZWAAR to the BESLUIT of 7:11), 7:12 lid 3 (the BEKENDMAKING of that decision to MEDEDELING), 8:70 (BEROEP to UITSPRAAK) and 8:79 (UITSPRAAK to TOEZENDING). A policy or a special law adds transitions through its own articles.

The acts of an article need nothing more, as article 13a shows under [`acts` in place of `produces`](#acts-in-place-of-produces).

The engine composes the procedure from the transitions of every rulework in force when the procedure runs:

- The items of one procedure are the items of one article, or the items that share a `procedure` label. A label groups items across articles, and `<law>#<label>` joins a procedure of another rulework.
- Its start is the item that no transition from another of its items leads to. Several items of the same kind and variant, such as two applications for one decision, fill that one start together.
- Its nodes are the acts the transitions reach from the start. An item fills the node of its kind and variant, or of its kind. Any other item stands on its own, such as the withdrawal of an application. An item from and to which no transition leads is no start when another item leads on.
- An item alone in its procedure, with no transitions to another item, fills its one node: a lone decision is still the decision its article concludes with.

What an article concludes with is the one item that fills a node and from which the transitions lead to no item of another kind, and to no later item of its own kind in the same article. In 13a that is the BESLUIT: the transition of 1:3 leads from the AANVRAAG to it, and the one of 3:41 leads on to an announcement, which is no item of 13a.

A procedure is named by its label, or else by `<law>#<article>` of its start, in a trace and in an error. Two starts, a kind that no rulework in force declares and a cycle are errors when the procedure runs, with a message that names the articles. Loading checks none of them, because the transitions that are loaded decide them.

**Why.** No article of the Awb lists the stages of a procedure. Each says that one act follows another: the decision after the application, the announcement after the decision. A stage list put that knowledge in one block, beside the articles that ground it, and a role followed from a default list and a `requests` that built the Awb's notion of an application into the format. With transitions each step names the lid it comes from, and the stage dates go because the date of an act belongs to its kind.

**Migrate.** Remove `procedure`, `procedure_id` and `requests`. Drop a `requests` that names its own article. For one that names another article, put the same `procedure` label on both items. A rulework that uses the Awb's acts adds no transitions; one that defines an order of its own adds them in the article that grounds it. The administrative procedure itself is explained on [Applications, Decisions and Objections](/concepts/administrative-procedures).

## `produces.moment` is gone

`produces.moment` named the parameter that took the moment of the act. An act in `acts` has no `moment`, and the loader refuses one. Its place is `act_date` on the field of the kind: the date of the act fills that field wherever the act is performed, so the article no longer says which of its parameters it is.

**Migrate.** Remove `moment` when you move `produces` to `acts`, and make sure the kind of the act declares the field with `act_date: true`. A parameter the article reads under that name then gets the date of the act.

## Free kinds, and `variant` in place of `decision_type`

**Before.** `legal_character`, the `type` of an item and the kind of a submission were enums, and a decision carried a fixed `decision_type`.

**After.** They are free strings. A value that a loaded rulework declares under `act_kinds` is a kind the engine acts on; any other value in `kind` is a label. A `legal_character` that no hook and no transition narrows on, such as TOETS, is a label too. `variant` takes the place of `decision_type`. It is a name, or it follows from an output of the article: `{output, cases}` maps each value of the output to a variant, as BABW 49 does above, and `$<output>` names a string output that holds the variant.

A variant that follows from an output is known once the article's actions ran. A hook narrowed by `variant` fires only on a decision of that variant, and not before, such as on the application.

**Why.** One article often decides both ways: BABW 49 grants a card or refuses it, and a fixed `TOEKENNING` called the refusal a grant. The enum is gone because kinds are now declared by ruleworks ([section 2 of the RFC](/rfcs/rfc-062#2-the-rulework-that-defines-a-kind-of-act-declares-it)).

**Migrate.** Rename `decision_type` to `variant`. Where the decision can go either way, read the variant from the boolean or string output that says which way it went. Leerplichtwet 13a reads it from `verlof_verleend`, and the parking ordinance of the chronolexography casus reads it from `bedrijfsparkeervergunning_verleend`.

## Several decisions in one procedure

A `variant` on `to` gives a node a variant of its own, so one procedure can hold two decisions of one kind, such as an advance and a final settlement. The schema conformance suite has a fictional example (`packages/engine/tests/schema_conformance/valid/v0_10_0_acts.yaml`):

```yaml
# test_conformance_acts, article 1
procedure_transitions:
  - from: AANVRAAG
    to: BESLUIT
  - from:
      act: BESLUIT
      variant: VOORSCHOT
    to:
      act: BESLUIT
      variant: VASTSTELLING
```

The two items carry one label and their own variant (`{kind: BESLUIT, procedure: subsidie, variant: VOORSCHOT}` and the same with `VASTSTELLING`), and each fills the node of its variant. Where a procedure runs through more than one node of a kind, a trace and an error name the node with its variant, as `BESLUIT/VOORSCHOT`. The advance leads on to the settlement, but it stays a decision: an item counts as a submission only when it leads on to an item of another kind.

## `effects` on any item

**Before.** Only a decision could revoke an earlier record, and its `when` read one of the decision's outputs.

**After.** Any act in `acts` may carry `effects`, such as a withdrawal that revokes the application it is about. `when` reads a boolean the item holds: an output it lists, or a non-nullable boolean parameter it lists.

```yaml
# algemene_wet_bestuursrecht, article 7:11
- kind: BESLUIT
  outputs: [bezwaar_ontvankelijk, heroverweging_geeft_aanleiding,
            bestreden_besluit_herroepen, nieuw_besluit]
  effects:
    - revokes: bestreden_besluit
      when: bestreden_besluit_herroepen
```

**Why.** A withdrawal changes what counts as much as a decision does, and it carries no outputs of its own ([What a reference to a record means](/rfcs/rfc-062#what-a-reference-to-a-record-means)).

**Migrate.** Nothing breaks. An item without outputs that needs `when` lists the boolean as a non-nullable parameter.

## A required fact as an act

**Before.** A fact an article required was always recorded as an executogram.

**After.** `requires[].kind` names the kind of act the fact is. The cell records it as an act of that kind, fills its `act_date` field, and the hooks on that kind fire.

```yaml
# beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal, article 5
requires:
  - fact: kaart_uitgereikt
    kind: AFGIFTE
    when: $kaart_bestellen
    after: kaart_besteld
```

The issue of the card is in no procedure: no article places it after the decision, and BABW 51 only counts from its day. Because the fact is an AFGIFTE, BABW 51 fires on it and counts five years "vanaf de dag van afgifte".

**Why.** Some acts a law counts from happen outside any procedure, and their date is not the day of the decision ([section 3 of the RFC](/rfcs/rfc-062#3-the-cell-supplies-only-the-date-of-the-act)).

**Migrate.** Add `kind` only where a law names the date of that act. A fact without `kind`, such as a registration in the trade register, stays an executogram.

## Act identity

An act is one by its `kind`, its `variant` and its `procedure`. An article lists at most one act with the same three, so it may take two decisions of one kind under two labels or two variants. Before v0.10.0 an article listed at most one item per `type`.

## Behavior that changes with the version

These follow from the design rather than from a field, and hold for a rulework on v0.10.0:

- **A decision and its announcement are two records.** The cell records the BESLUIT when it is taken and the BEKENDMAKING when it is made known, and the announcement refers to the decision. The hooks on BEKENDMAKING, such as the last day of the period for objection from 3:45, put their outputs on the announcement record. That the decision counts only once announced (Awb 3:40) is a rule of the reductions that read it.
- **The date of an act is the day of recording by default.** Whoever records the act may give an earlier day, never a later one, and the record notes that it was given. An application received on Friday and recorded on Monday counts from Friday.
- **No hook fires outside a procedure.** A bare evaluation, a question for one value and a cross-law call perform no act, so they fire no hook. A scenario that reads a hook output performs the act first, as `vakantieverlof_besluit.feature` does with `When I perform the act "BESLUIT"`.
- **The cell records a second decision on one application, and a second replacement of a decision.** It refused both before. Which one stands is for whoever reads the chronicle to derive.

How the cell keeps these records is on [Chronolexography](/concepts/chronolexography/).

## What stays readable

A rulework on v0.9.0 or earlier keeps loading and runs as before. The engine reads the version from its `$schema` and translates the old forms where it uses them; the rulework itself is not rewritten:

- A hook without `act` is read as the act it comes to. `{legal_character: K, stage: S}` fires on the act stage S performs, with BESLUIT when no stage is named, and `{submission: K}` fires on that submission (`packages/engine/src/hook_act.rs`).
- A stage list under `procedure` is read as a chain of transitions, each stage after the one before. A stage that names no act performs the act its name says, and BESLUIT and UITSPRAAK perform the decision. A later stage that performs a submission, such as BEZWAAR after BEKENDMAKING, starts a run of its own.
- A kind BESCHIKKING is read as a BESLUIT with that legal character. A record kept as BESCHIKKING, and an address `<law>#<article>#BESCHIKKING` in a reduction, name BESLUIT records.
- `produces` and the `type` of its items are read onto the same model as `acts` and `kind`, in the object form and in the list form.
- `decision_type` counts as the variant. An application asks for the decision it names with `requests`, or else for the one beside it (`packages/engine/src/procedure_group.rs`).

The rest of the corpus is still on v0.9.0 and works unchanged. A rulework moves when it needs what this version adds. The translation is local to the engine and goes once the corpus and the demo corpus are on v0.10.0.

---
title: "Schema v0.10.0: Changes and Migration"
description: "What schema v0.10.0 changes against v0.9.0, construct by construct, with the old and the new form side by side and how to move a rulework across."
---

Schema v0.10.0 is a breaking version. Its design is [RFC-062](/rfcs/rfc-062): a hook fires on an act, and a template says which act each stage of a procedure performs. This page walks through every construct that changed, with the form a rulework took up to v0.9.0, the form it takes now, the reason in a sentence or two, and what to do when you move a rulework across. The one-line summary is in the version history on [Schema Reference](/reference/schema#version-history), and the field definitions are generated below it.

The new examples come from the ruleworks this version moved: the Algemene wet bestuursrecht (Awb), article 49 and 51 of the BABW, and article 13a of the Leerplichtwet 1969. An old example is the same article as it stood before.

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

**After.** `applies_to.act` is required and names the kind of act the hook fires on. `legal_character` and `variant` narrow it to an act that concerns a decision of that kind or variant. `basis` narrows it to the act performed in the run of one article.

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

`stage`, `submission`, `established_by` and `decision_type` are gone from a hook. For a submission, the narrowing by `legal_character` or `variant` looks at the decision its procedure ends in, also when that decision is taken in another article or another law.

**Why.** A stage name belongs to the template that defines it, so a hook that named one depended on how the Awb happened to call its stages. An article of law speaks of acts: 3:45 says what the announcement states, whatever the stage that performs it is called ([Hooks fire on acts](/rfcs/rfc-062#hooks-fire-on-acts)).

**Migrate.** Replace `{legal_character: K, stage: S}` with `{act: <the act S performs>}`, and keep `legal_character: K` only when the article limits itself to that kind. Replace `{submission: K}` with `{act: K}` and `established_by: X` with `basis: X`. A hook on a decision that named no stage fired at the decision: give it `act: BESCHIKKING`. Read the article again for each hook, because the mechanical rewrite keeps a filter the text may not have. 3:45 speaks of "een besluit", so it lost its `legal_character`; 4:2 is about the application for a beschikking, so it gained one.

The concept is explained on [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution#hooks-on-acts-schema-v0100).

## The rulework that defines a kind declares it

**Before.** The kinds of act were a fixed list in the schema (`legal_character` had an `enum`, and so did the `type` of a `produces` item), and which kinds were submissions was a list in the code.

**After.** An article declares the kinds of act its text defines under `act_kinds`, and their variants under `act_variants`. A kind carries the fields every record of it holds; the field that holds the date of the act carries `act_date: true`.

```yaml
# algemene_wet_bestuursrecht, article 1:3
act_kinds:
  - kind: BESLUIT_VAN_ALGEMENE_STREKKING
  - kind: BESCHIKKING                       # lid 2
  - kind: AANVRAAG                          # lid 3
    fields:
      - name: datum_ontvangst               # 4:13 counts from receipt
        type: date
        act_date: true
act_variants:
  - kind: BESLUIT_VAN_ALGEMENE_STREKKING
    variant: BELEIDSREGEL                   # lid 4
  - kind: BESCHIKKING
    variant: AFWIJZING                      # lid 2, "met inbegrip van de afwijzing"

# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 51
act_kinds:
  - kind: AFGIFTE
    fields:
      - name: dag_van_afgifte               # lid 1, "vanaf de dag van afgifte"
        type: date
        act_date: true
```

A kind belongs to the rulework that declares it. Its full name is `<$id>#<kind>`, such as `algemene_wet_bestuursrecht#BESCHIKKING`. The short name is enough as long as one rulework in force declares the kind; when two do, the short name is an error and the full name says which one is meant.

**Why.** The meaning of a kind comes from the statute that defines it, so the declaration sits with that statute. A special law that defines a kind of its own, such as the issue of a parking card, declares it without a change to the schema ([section 2 of the RFC](/rfcs/rfc-062#2-the-rulework-that-defines-a-kind-of-act-declares-it)).

**Migrate.** Declare a kind or a variant only in the article whose text defines it, and give it a field only where an article of the law names that value. AANVRAAG has `datum_ontvangst` because 4:13 counts from it; BESCHIKKING has no date field, because no article counts from the day a decision is taken. A rulework that uses the Awb's kinds declares nothing and names them. A variant the statute names but does not define, such as TOEKENNING in BABW 49 ("verstrekt"), is declared by the rulework that uses it, with a comment that says it is your own choice.

## Templates and the procedure label

**Before.** The top-level block was called `procedure`, its stages listed the dates they required, an item chose a list of stages with `procedure_id`, and an application named the decision it asked for with `requests`:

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

**After.** The block is `procedure_templates`. Each stage says which act it performs with `act`; a stage without `act`, such as the period for objection, performs none. An item chooses a template with `template` instead of `procedure_id`. Items join a procedure by a shared label, `procedure`, instead of pointing at each other.

```yaml
# algemene_wet_bestuursrecht
procedure_templates:
  - id: beschikking
    default: true
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: AANVRAAG
        act: AANVRAAG
      - name: BEHANDELING
      - name: BESLUIT
        act: BESCHIKKING
      - name: BEKENDMAKING
        act: BEKENDMAKING
      - name: BEZWAARTERMIJN

# algemene_wet_bestuursrecht, article 7:11
produces:
  - type: BEZWAAR
    parameters: [bestreden_besluit]
  - type: BESCHIKKING
    template: bezwaar
```

An item without a label belongs to the procedure of its own article, which is the common case: article 13a needs no label. A label groups items across articles, and `<law>#<label>` joins a procedure of another rulework.

What an item is to its procedure follows from the template. An item whose `type` is the template's `applies_to.legal_character` is a decision of the procedure; an item whose `type` is the act of another stage fills that stage, as the BEZWAAR above fills the stage BEZWAAR of `bezwaar`; any other item stands on its own. A template may live in any rulework, not only in the Awb, and is named by its `id` or in full as `<$id>#<id>`.

**Why.** `requests` built the Awb's notion of an application into the format, while the first step of a procedure can also be an advice or an assessment. What remains once the word is gone is a group of acts in an order the template sets, and a group needs only a name ([The items of a procedure](/rfcs/rfc-062#the-items-of-a-procedure)). The stage dates go because the date of an act now belongs to its kind.

**Migrate.** Rename `procedure:` to `procedure_templates:` and `procedure_id` to `template`. Give every stage that performs an act its `act`, and drop the date `requires` that `act_date` now covers. Drop a `requests` that names its own article; for one that names another article, put the same `procedure` label on both items. The administrative procedure itself is explained on [Administrative Procedures](/concepts/administrative-procedures).

## `requests` and `produces.moment` are gone

`requests` is covered above. `produces.moment` named the parameter that took the moment of the act. Its place is `act_date` on the field of the kind: the date of the act fills that field wherever the act is performed, so the article no longer says which of its parameters it is.

**Migrate.** Remove `moment` and make sure the kind of the item declares the field with `act_date: true`. A parameter the article reads under that name then gets the date of the act.

## Free kinds, and `variant` in place of `decision_type`

**Before.** `legal_character`, the `type` of an item and the kind of a submission were enums, and a decision carried a fixed `decision_type`.

**After.** They are free strings. A value that a loaded rulework declares under `act_kinds` is a kind the engine acts on; any other value is a label. `variant` takes the place of `decision_type`. It is a name, or it follows from an output of the article: `{output, cases}` maps each value of the output to a variant, and `$<output>` names a string output that holds the variant.

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49
produces:
  - type: AANVRAAG
    parameters: [bsn_aanvrager, kaart_als_bestuurder, kaart_als_passagier]
  - type: BESCHIKKING
    variant:
      output: gehandicaptenparkeerkaart_verstrekt
      cases: {'true': TOEKENNING, 'false': AFWIJZING}
```

A variant that follows from an output is known once the article's actions ran. A hook narrowed by `variant` fires only on a decision of that variant, and not before, such as on the application.

**Why.** One article often decides both ways: BABW 49 grants a card or refuses it, and a fixed `TOEKENNING` called the refusal a grant. The enum is gone because kinds are now declared by ruleworks ([section 2 of the RFC](/rfcs/rfc-062#2-the-rulework-that-defines-a-kind-of-act-declares-it)).

**Migrate.** Rename `decision_type` to `variant`. Where the decision can go either way, read the variant from the boolean or string output that says which way it went. Leerplichtwet 13a reads it from `verlof_verleend`, and the parking ordinance of the chronolexography casus reads it from `bedrijfsparkeervergunning_verleend`.

## Several decisions in one template

A stage takes a `variant` next to its `act`. A template may then have more than one stage whose act is its legal character, each its own decision with its own announcement, such as an advance and a final decision under the Awir:

```yaml
# a template with two decisions (sketch from RFC-062, section 6)
stages:
  - name: VOORSCHOT
    act: algemene_wet_bestuursrecht#BESCHIKKING
    variant: VOORSCHOT
  - name: TOEKENNING
    act: algemene_wet_bestuursrecht#BESCHIKKING
    variant: TOEKENNING
```

The item for each decision stage carries the same `variant`. The schema holds this design, but the engine does not run such a procedure yet: it loads the template and refuses to execute it, with a message that says so ([section 6 of the RFC](/rfcs/rfc-062#6-several-decisions-on-one-application)).

## `effects` on any item

**Before.** Only a decision could revoke an earlier record, and its `when` read one of the decision's outputs.

**After.** Any `produces` item may carry `effects`, such as a withdrawal that revokes the application it is about. `when` reads a boolean the item holds: on a decision one of its outputs, on any other item a non-nullable boolean parameter it lists.

```yaml
# algemene_wet_bestuursrecht, article 7:11
- type: BESCHIKKING
  template: bezwaar
  effects:
    - revokes: bestreden_besluit
      when: bestreden_besluit_herroepen
```

**Why.** A withdrawal changes what counts as much as a decision does, and it carries no outputs of its own ([What a reference to a record means](/rfcs/rfc-062#what-a-reference-to-a-record-means)).

**Migrate.** Nothing breaks. An item that is not a decision and needs `when` lists the boolean as a non-nullable parameter.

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

The issue of the card is no stage of the Awb procedure: the procedure ends with the beschikking, and the issue follows. Because the fact is an AFGIFTE, BABW 51 fires on it and counts five years "vanaf de dag van afgifte".

**Why.** Some acts a law counts from happen outside any procedure, and their date is not the day of the decision ([section 3 of the RFC](/rfcs/rfc-062#3-the-cell-supplies-only-the-date-of-the-act)).

**Migrate.** Add `kind` only where a law names the date of that act. A fact without `kind`, such as a registration in the trade register, stays an executogram.

## Item identity

An item is one by its `type`, its `variant` and its `procedure`. An article lists at most one item with the same three, so it may take two decisions of one kind under two labels or two variants. Before v0.10.0 an article listed at most one item per `type`.

## Behavior that changes with the version

These follow from the design rather than from a field, and hold for a rulework on v0.10.0:

- **A decision and its announcement are two records.** The cell records the BESCHIKKING when it is taken and the BEKENDMAKING when it is made known, and the announcement refers to the decision. The hooks on BEKENDMAKING, such as the last day of the period for objection from 3:45, put their outputs on the announcement record. That the decision counts only once announced (Awb 3:40) is a rule of the reductions that read it.
- **The date of an act is the day of recording by default.** Whoever records the act may give an earlier day, never a later one, and the record notes that it was given. An application received on Friday and recorded on Monday counts from Friday.
- **No hook fires outside a procedure.** A bare evaluation, a question for one value and a cross-law call perform no act, so they fire no hook. A scenario that reads a hook output performs the act first, as `vakantieverlof_besluit.feature` does with `When I perform the act "BESCHIKKING"`.

How the cell keeps these records is on [Chronolexography](/concepts/chronolexography/).

## What stays readable

A rulework on v0.9.0 or earlier keeps loading and runs as before. The engine reads the version from its `$schema` and translates the old forms where it uses them; the rulework itself is not rewritten:

- A hook without `act` is read as the act it comes to. `{legal_character: K, stage: S}` fires on the act stage S performs, with BESLUIT when no stage is named, and `{submission: K}` fires on that submission (`packages/engine/src/hook_act.rs`).
- In a template whose stages name no act, a stage performs the act its name says, and BESLUIT and UITSPRAAK perform the decision of the procedure.
- `decision_type` counts as the variant and `procedure_id` as the template. An item with `requests` that names another article joins the procedure of that article (`packages/engine/src/procedure_group.rs`).

The design of this translation is in [Migration](/rfcs/rfc-062#migration) in the RFC.

The rest of the corpus is still on v0.9.0 and works unchanged. A rulework moves when it needs what this version adds. The translation goes once the corpus and the demo corpus are on v0.10.0.

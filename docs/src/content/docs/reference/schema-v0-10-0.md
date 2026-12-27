---
title: "What's New in Schema v0.10.0"
description: "What schema v0.10.0 makes possible against v0.9.0, change by change, with the v0.9.0 form above the v0.10.0 form and how to move a rulework across."
---

Schema v0.10.0 is a breaking version, designed in [RFC-062](/rfcs/rfc-062). A hook fires on an act that is recorded, such as an application that comes in or an announcement that goes out. The procedure is no longer a block in the schema: the articles that place one act after another compose it, and any rulework can declare a kind of act of its own. The one-line summary is in the version history on [Schema Reference](/reference/schema#version-history), with the field definitions below it.

Each section says what a change makes possible and why, shows the v0.9.0 form above the v0.10.0 form, and ends with how to move a rulework across. The examples come from the Algemene wet bestuursrecht (Awb) and from the chain around the gehandicaptenparkeerkaart: articles 49 and 51 of the BABW and a municipal policy on issuing the card. A v0.9.0 example is the same article as it stood before this version.

For now the engine reads v0.9.0 and earlier as well; see [What stays readable](#what-stays-readable) at the end. [RFC-063](/rfcs/rfc-063) proposes to end that: older ruleworks would then run on a fixed engine release.

`just migrate-schema` carries out the **Migrate** paragraphs below as far as they have one answer, and lists what is left; see [Migrate with `just migrate-schema`](#migrate-with-just-migrate-schema).

## `acts` in place of `produces`

An article lists the acts performed under it in `execution.acts`, always as a list, and each act names its `kind`. The same word now names a kind everywhere: an act says `kind: BEZWAAR`, a hook `applies_to: {kind: BEZWAAR}`, a transition `from: {kind: BEZWAAR}`. An article does not produce an act. It is the ground on which the act is performed, and an address and `$act.article` name the act by that `article`.

```yaml
# algemene_wet_bestuursrecht, article 7:11 (v0.9.0)
produces:
  - type: BEZWAAR
    requests: algemene_wet_bestuursrecht#7:11
    parameters:
      - bestreden_besluit
  - type: BESCHIKKING
    outputs:
      - bezwaar_ontvankelijk
      - heroverweging_geeft_aanleiding
      - bestreden_besluit_herroepen
      - nieuw_besluit
```

```yaml
# algemene_wet_bestuursrecht, article 7:11 (v0.10.0)
acts:
  - kind: BEZWAAR
    parameters:
      - bestreden_besluit
  - kind: BESLUIT
    outputs:
      - bezwaar_ontvankelijk
      - heroverweging_geeft_aanleiding
      - bestreden_besluit_herroepen
      - nieuw_besluit
```

The object form of `produces` is gone, and with it the fields a list item lacked. The acts of an article are one procedure, so an article lists at most one act of a kind, as it listed at most one item per `type` before; a `variant` does not tell two apart.

**Migrate.** Rename `produces` to `acts` and `type` to `kind`, and write an object form as a list of one act. The loader refuses `produces` in a rulework on v0.10.0 and `acts` in one on an earlier version, so the key changes together with `$schema`.

## Hooks fire on an act

`applies_to` names the act the hook fires on as an object, the address of an act (`actPattern`), which a transition also uses for `from` and `to`. There is no short form as a string. `kind` is required. It is the act as it is recorded, not the way the statute describes the decision. Every other key narrows the hook, and only where the article limits itself to it:

- `article` is the article under which the act is performed: the article of its item, or for an act without an item the article that declares its kind. Left out, every article matches.
- `legal_character` and `variant` narrow the act itself, as on a decision.
- `refers_to` narrows the record the act is about: the decision an announcement makes known or an objection contests.
- `leads_to` narrows an item the act leads to through the transitions, such as the decision an application asks for.

`refers_to` and `leads_to` take `kind`, `article`, `legal_character` and `variant`, and nothing further down. Article 3:45 speaks of "een besluit", so it lost its `legal_character`; 4:2 is about the application for a beschikking, so it narrows the decision the application leads to ([Hooks fire on acts](/rfcs/rfc-062#hooks-fire-on-acts)).

```yaml
# algemene_wet_bestuursrecht (v0.9.0)
# article 3:45
applies_to:
  legal_character: BESCHIKKING
  stage: BEKENDMAKING
# article 4:2
applies_to:
  submission: AANVRAAG
# article 7:12
applies_to:
  legal_character: BESCHIKKING
  stage: BEKENDMAKING
  basis: algemene_wet_bestuursrecht#7:11
```

```yaml
# algemene_wet_bestuursrecht (v0.10.0)
# article 3:45
applies_to: {kind: BEKENDMAKING}
# article 4:2
applies_to:
  kind: AANVRAAG
  leads_to:
    kind: BESLUIT
    legal_character: BESCHIKKING
# article 7:12
applies_to:
  kind: BEKENDMAKING
  refers_to:
    kind: BESLUIT
    article: '7:11'
```

An application refers to nothing yet, so `leads_to` narrows the decision its transitions lead to, also when that decision is taken in another article or law: 4:2 fires on the application of BABW 49 because the decision of that article is a beschikking.

**A short name is one of the own rulework.** A kind, an article and a variant are written short when they belong to the rulework that writes them, and in full otherwise. A short article is always an article of the writing rulework, also beside a kind of another rulework: `{kind: algemene_wet_bestuursrecht#BESLUIT, article: '49'}` in the BABW names its own article 49. The loader refuses a short article that is no article of the rulework.

A hook fires only when an act is performed. A bare evaluation, a question for one value and a cross-law call perform none, so they fire no hook. A scenario that reads a hook output performs the act first, as `vakantieverlof_besluit.feature` does with `When I perform the act "BESLUIT"`.

**Migrate.** Replace `{legal_character: K, stage: S}` with `{kind: <the act S performs>}`, `{submission: K}` with `{kind: K}` and `established_by: X` with `article: X`. A hook on a decision without a stage gets `applies_to: {kind: BESLUIT}`. A `legal_character` or `variant` on an application moves under `leads_to`, and on an announcement, objection or fact under `refers_to`; on a decision or a ruling it stays on the act. Read the article again for each hook, because the mechanical rewrite keeps a filter the text may not have.

## A hook reads its act as `$act`

A hook reads the act it fires on as `$act`, as a step of a reduction reads its record as `$record`. `$act.<field>` is a field of the act: one its kind declares, or a parameter of the article that performs it. `$act.kind` and `$act.article` are the act's kind and the article under which it is performed. `$act.variant` is the variant of a decision by its full name, `<$id>#<VARIANT>`, so the value says which rulework declares it. `$act.refers_to` is the one record the act refers to: the decision an announcement makes known, the submission a decision is taken on, or the record a submission or a fact refers to. It says what the act is about, not which procedure it belongs to. `$act.refers_to.<name>` is what is established about that record, which in v0.10.0 means the record itself and its announcement. A hook on an announcement reads a field of the decision announced. A hook on a submission or a fact reads a field or output of the record it refers to, or of that record's announcement, such as `$act.refers_to.termijn_einddatum` in Awb 6:9 and 7:10. The path goes no further: the schema and the loader refuse `$act.refers_to.refers_to`. An act that concerns a second record names it in a field of its own, one its kind declares or a parameter of the article that performs it, such as `bestreden_besluit`. A field the act does not carry is unknown, and so is a name the record does not hold. The trace says so, also when the act was recorded without `refers_to`. In v0.9.0 a hook declared each field it read as a parameter of its own, under the name the act gave it, and a parameter of type `decision` was filled with the decision.

```yaml
# algemene_wet_bestuursrecht, article 3:45 (v0.9.0)
execution:
  parameters:
    - name: besluit
      type: decision
      required: false
      nullable: true
    - name: bekendmaking_datum
      type: date
  input:
    - name: bezwaar_gaat_voor
      type: boolean
      nullable: true
      source:
        regulation: algemene_wet_bestuursrecht
        output: bezwaar_gaat_voor
        parameters:
          besluit: $besluit
```

```yaml
# algemene_wet_bestuursrecht, article 3:45 (v0.10.0)
execution:
  input:
    - name: bezwaar_gaat_voor
      type: boolean
      nullable: true
      source:
        regulation: algemene_wet_bestuursrecht
        output: bezwaar_gaat_voor
        parameters:
          besluit: $act.refers_to
```

What a hook asks of the act beyond its fields stays a parameter of its own, such as the contents of an application under 4:2: the cell records it with the act. An override of a hook's output and a filling of one of its open terms read the same `$act`.

**Migrate.** Drop a hook parameter that repeats a field of the act's kind or a parameter of the article that performs the act, and read it as `$act.<field>`. Replace a parameter of type `decision` that the host did not pass with `$act.refers_to`, and `$besluit.taken_on` on a decision with `$act.refers_to.article`. A hook on an objection that took a value of the contested decision under the same name, such as `termijn_einddatum`, reads it as `$act.refers_to.<name>`. On v0.10.0 the cell no longer fills a field of the submission by name. A scenario that evaluates such a hook directly passes the act as the parameter `act`, with the referred record under `refers_to`. The step `I perform the act` passes that object on as the record the act refers to. The issue refers to the decision, so article 2 of the Regeling gehandicaptenparkeerkaart reads the applicant as `$act.refers_to.bsn_aanvrager`. A hook does not read a record further back: what it needs from there is a field of the record the act refers to, or a field of the act itself.

## A beschikking is a BESLUIT with a `legal_character`

Awb 1:3 defines the besluit and then says which besluiten are beschikkingen (lid 2), so there is one kind BESLUIT and `legal_character: BESCHIKKING` sits beside it. A hook on every besluit, such as 3:46, needs one entry instead of one per kind. The decision on an objection under 7:11 is a BESLUIT without `legal_character`, because the article speaks of a "beslissing op het bezwaar".

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49 (v0.9.0)
- type: BESCHIKKING
  decision_type: TOEKENNING
```

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49 (v0.10.0)
- kind: algemene_wet_bestuursrecht#BESLUIT
  legal_character: BESCHIKKING
```

A narrowing on `legal_character` compares strings; kinds have no hierarchy. A value nothing narrows on, such as TOETS, is a label.

**Migrate.** Write `type: BESCHIKKING` as `kind: BESLUIT` with `legal_character: BESCHIKKING`. A record address in a reduction, `<law>#<article>#BESCHIKKING`, becomes `#BESLUIT`.

## `variant` follows from an output

One article often decides both ways. BABW 49 grants the card or refuses it, and a fixed `decision_type: TOEKENNING` called the refusal a grant. `variant` takes its place and may follow from an output of the article, so a hook or a transition can apply to the grant alone: `$<output>` names a string output that holds it, and an `IF` in the article sets that output from the case. The variant is then known once the actions ran, so a `pre_actions` hook narrowed by `variant` is refused there.

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49 (v0.9.0)
- type: BESCHIKKING
  decision_type: TOEKENNING
  outputs:
    - gehandicaptenparkeerkaart_verstrekt
    - kaart_vermeldt_bestuurder
    - kaart_vermeldt_passagier
```

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49 (v0.10.0)
- kind: algemene_wet_bestuursrecht#BESLUIT
  legal_character: BESCHIKKING
  variant: $soort_besluit   # an IF gives TOEKENNING or algemene_wet_bestuursrecht#AFWIJZING
  outputs:
    - gehandicaptenparkeerkaart_verstrekt
    - soort_besluit
    - kaart_vermeldt_bestuurder
    - kaart_vermeldt_passagier

# beleid_verstrekte_gehandicaptenparkeerkaarten_fictief, article 5 (v0.10.0)
procedure_transitions:
  - from:
      kind: algemene_wet_bestuursrecht#BESLUIT
      article: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49
      variant: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#TOEKENNING
    to: {kind: BESTELLING}
```

A variant that follows from an output is known once the article's actions ran, so a hook narrowed by `variant` fires on the decision and not before. The transition says that the card can be ordered after a grant, and after no refusal. The procedure keeps that variant as a condition on the transition and still records an order after a refusal ([Transitions in place of a procedure block](#transitions-in-place-of-a-procedure-block)). A variant is declared with its kind, as the next section shows: AFWIJZING in Awb 1:3, and TOEKENNING in BABW 49 itself, because the Awb does not name it.

A reduction reads the same variant. In a step, `$record.variant` is the variant the article of the record gives it, by the rule a hook narrows on; it is null for a fact and for an act without a variant. Like `$act.variant` it gives the full name, so the filter below compares with the TOEKENNING of BABW 49 by its full name. The municipality's reduction keeps it per decision and lists the granted cards that are not ordered yet:

```yaml
# reductie_openstaande_gehandicaptenparkeerkaarten, article procedure (v0.10.0)
steps:
  - record:
      kind: algemene_wet_bestuursrecht#BESLUIT
      article: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49
    actions:
      - output: variant
        value: $record.variant

# reductie_openstaande_gehandicaptenparkeerkaarten, article te_bestellen (v0.10.0)
filter:
  operation: AND
  conditions:
    - operation: EQUALS
      subject: $procedure.variant
      value: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#TOEKENNING
    - operation: EQUALS
      subject: $procedure.bestelling
      value: null
```

Before this version a reduction read the output the variant follows from, here `gehandicaptenparkeerkaart_verstrekt`, and so repeated how the article maps it.

A step and `per` name their record as the address of an act, with full names only: the kind and the article under which it is performed. An act without an item of its own, such as an announcement, is named by the record it refers to:

```yaml
# reductie_bedrijfsparkeervergunning, article vergunning (v0.10.0)
steps:
  - record:
      kind: algemene_wet_bestuursrecht#BEKENDMAKING
      refers_to:
        kind: algemene_wet_bestuursrecht#BESLUIT
        article: parkeerverordening_fictief#2
```

Such a step takes only an act that refers to a record of that article and of that kind. The step compares the short name of the kind together with the article. The article names the rulework, so a BESLUIT under an article of another rulework is not this one. Two steps on the same kind of act may therefore name records of different kinds under one article, such as the notice of an application and the notice of the decision on it.

Up to v0.9.0 the record was a string, `<law>#<article>#<KIND>`; the loader refuses the string on v0.10.0.

**Migrate.** Rename `decision_type` to `variant`. Where the decision can go either way, read the variant from the output that says which way it went, as Leerplichtwet 13a does with `variant: $soort_besluit`, an output that is TOEKENNING when `verlof_verleend` holds and AFWIJZING otherwise. In a reduction, read `$record.variant` rather than that output, and write `record: <law>#<article>#<KIND>` as `{kind: <full kind>, article: <law>#<article>}`.

## A rulework declares the kinds of act it defines

A kind of act need not come from the Awb or be fixed in the schema. Any rulework declares the kinds its text defines under `act_kinds`, with the fields every record of the kind holds, and marks the date of the act with `act_date: true`. Other articles can then hook on the kind or require it as a fact. BABW 51 counts the validity of the card "vanaf de dag van afgifte", so it declares AFGIFTE, and the day of issue becomes the date of an act that any rulework can use ([section 2 of the RFC](/rfcs/rfc-062#2-the-rulework-that-defines-a-kind-of-act-declares-it)).

In v0.9.0 the kinds were a fixed list in the schema, and a kind such as AFGIFTE could not be written:

```jsonc
// schema v0.9.0, producedItem.type
"enum": ["AANVRAAG", "BEZWAAR", "BEROEP", "BESCHIKKING", "TOETS", "WAARDEBEPALING", "BESLUIT_VAN_ALGEMENE_STREKKING", "INFORMATIEF", "RECHTSPOSITIE", "UITSPRAAK"]
```

The other values of that list were labels the engine acted on only through a stage list. BESCHIKKING becomes a `legal_character` of BESLUIT (see [A beschikking is a BESLUIT with a `legal_character`](#a-beschikking-is-a-besluit-with-a-legal_character)), and AANVRAAG, BEZWAAR and BEROEP are kinds the Awb declares. TOETS, WAARDEBEPALING and INFORMATIEF named what an article computes, not an act anyone performs: in the corpus the asset test of the zorgtoeslag (article 3, `TOETS`), the norm of article 21 of the Participatiewet (`WAARDEBEPALING`) and its kostendelersnorm (article 22a, `INFORMATIEF`). On v0.10.0 such an article lists no act. Where its text does describe an act, the rulework declares a kind for it under `act_kinds`, as BABW 51 does for AFGIFTE. BESLUIT_VAN_ALGEMENE_STREKKING, RECHTSPOSITIE and UITSPRAAK go the same way: a BESLUIT with a `legal_character`, or a kind of the rulework that defines it.

```yaml
# algemene_wet_bestuursrecht, article 1:3 (v0.10.0)
act_kinds:
  - kind: BESLUIT
    variants:
      - BELEIDSREGEL   # lid 4
      - AFWIJZING      # lid 2
  - kind: AANVRAAG
    fields:
      - name: datum_ontvangst
        type: date
        act_date: true

# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 51 (v0.10.0)
act_kinds:
  - kind: AFGIFTE
    fields:
      - name: dag_van_afgifte
        type: date
        act_date: true
hooks:
  - hook_point: post_actions
    applies_to:
      kind: AFGIFTE
```

Article 51 fires on every AFGIFTE and reads the day of issue from its record. Article 51 places the issue in no procedure and only counts from its day; the municipal policy places it after the order of the card.

**`just validate` checks the names across the corpus.** The schema sees one file and cannot know what another rulework declares. `just validate` holds every rulework on v0.10.0 against the set it runs in and refuses a kind no rulework declares, a short name the rulework does not declare itself, a variant no rulework declares under `act_kinds[].variants` of that kind, a narrowing on a legal character no act gives, `$act.<field>` where the act holds no such field, and a name read as `$act.refers_to.<name>` that no record of the set can hold. A variant belongs to the kind it is declared under, by the full name of that kind: when two ruleworks each declare a BESLUIT with a variant TOEKENNING, the one's TOEKENNING is not a variant of the other's BESLUIT. Without this check, a hook on a misspelled kind loads and never fires. The loader refuses, per rulework, a second field marked `act_date` on a kind, a field or parameter named `kind`, `variant`, `article`, `refers_to` or `act`, which `$act` would hide, a read down `$act.refers_to.refers_to`, and a top-level `procedure`.

**The loader holds a full name to the rulework it names.** When that rulework is loaded, the loader reads the version in force on the `valid_from` of the rulework that writes the name, and refuses a kind, a variant or an article that version does not have. That holds wherever a full name stands: `applies_to` with its `refers_to` and `leads_to`, the `from` and `to` of a transition with their variants, `extends`, the kind and a fixed variant of an item, and `per` and `record` in a reduction. A typo such as `algemene_wet_bestuursrecht#BESLUTI` in a transition now fails at load. Without this check it would go unnoticed: the procedure keeps the variant, `refers_to` and `leads_to` of a transition as a condition on the edge and reports it with the ground of an act, but does not yet evaluate it when it runs. A record that does not meet it is still recorded ([#2303](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2303)). A name of a rulework that is not loaded yet loads. When that rulework loads later, the loader checks the ruleworks that name it again, and while one of them names something it does not have, the loader refuses the named rulework, not the one that writes the name ([issue #2335](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2335)). A typo is found whatever the order of loading.

The date of an act is the day it is recorded, unless whoever records it gives an earlier day, never a later one, and the record notes that it was given ([section 3 of the RFC](/rfcs/rfc-062#3-the-cell-supplies-only-the-date-of-the-act)). An application received on Friday and recorded on Monday counts from Friday.

**Migrate.** Declare a kind or a variant only in the article whose text defines it, and give it a field only where an article of the law names that value. AANVRAAG has `datum_ontvangst` because 4:13 counts from it; BESLUIT has none, because no article counts from the day a decision is taken. A rulework that uses the Awb's kinds names them in full. It declares only the variants it adds to them ([A variant is listed with its kind](#a-variant-is-listed-with-its-kind)). A variant no statute defines, such as TOEKENNING, is declared by each rulework that grants with it, in the article that grants, with a comment that says it is our own choice. BABW 49 and Leerplichtwet 13a each declare TOEKENNING. The two do not clash: the ground of a grant is the declaration in its own rulework.

A reduction declares none of these. The engine takes kinds, variants and transitions from every rulework it loads, so one declared in a reduction would change every procedure. The schema and the loader refuse `act_kinds` and `procedure_transitions` in a `REDUCTIE`, as they already refused `hooks`, `overrides`, `acts` and `open_terms` there.

## A name from another rulework is written in full

A kind or a variant belongs to the rulework that declares it, with the full name `<$id>#<NAME>`. A rulework writes the kinds and variants it declares itself by the short name, and those of another rulework by the full name, always:

```yaml
# leerplichtwet_1969, article 13a (v0.10.0)
act_kinds:
  - extends: algemene_wet_bestuursrecht#BESLUIT
    variants:
      - TOEKENNING               # declared here, so short
execution:
  acts:
    - kind: algemene_wet_bestuursrecht#AANVRAAG
    - kind: algemene_wet_bestuursrecht#BESLUIT
      variant: $soort_besluit
  actions:
    - output: soort_besluit
      value:
        operation: IF
        cases:
          - when: $verlof_verleend
            then: TOEKENNING
        default: algemene_wet_bestuursrecht#AFWIJZING
```

The rule holds wherever a kind or variant is named:

- a hook's `applies_to` and a transition;
- the `extends` of an entry under `act_kinds` that adds variants to a kind;
- an item under `acts` and its `variant`;
- the names an action gives a variant that follows from an output.

The Awb writes its own kinds short, in its hooks and transitions as well.

A short name the rulework does not declare is an error, even when exactly one other rulework declares it. Read short, the name would mean whichever rulework happens to declare it today: a third rulework that declares the same name, or a change to the one that does, would change what Leerplichtwet 13a refers to without anyone touching it. Written in full, the reference holds whatever else is loaded. The loader refuses such a short name per rulework. When the rulework that declares the name is loaded, the error names it and the full name to write:

```text
law 'leerplichtwet_1969' article 13a: names the kind of act BESLUIT, which leerplichtwet_1969 does not declare itself: algemene_wet_bestuursrecht declares it. A name of another regelwerk is written in full, as `algemene_wet_bestuursrecht#BESLUIT` (RFC-062)
```

A record keeps the short name of its kind, as its address does (`<law>#<article>#<KIND>`), and `$act.kind` gives that short name. A variant read as a value is a full name: `$act.variant`, `$act.refers_to.variant` and `$record.variant` all give `besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#TOEKENNING` for a card BABW 49 grants. Read as a value, a short name would lose the rulework it belongs to. A hook or a reduction that compares one of them with a string writes the full name; for a decision of a rulework below v0.10.0 the value stays the short name. A string output that gives the variant, such as `soort_besluit`, holds the name as the action writes it. For a variant of another rulework that is the full name. The rulework that performs the act says which rulework owns the kind, by naming it in full. A hook compares two variants by their full names where both are known; a short name without an owner matches any variant with that short part: one below v0.10.0, or an output value its own rulework does not declare. A hook in the Awb on `variant: AFWIJZING` fires on a decision of BABW 49 whose output gives `algemene_wet_bestuursrecht#AFWIJZING`. It does not fire on an AFWIJZING that another rulework declares. A transition from `besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#TOEKENNING` names the TOEKENNING of BABW and not that of the Leerplichtwet, and the loader holds that name to BABW. The procedure does not yet evaluate the variant of a transition when it runs (see above).

**Migrate.** Write every kind and variant your rulework does not declare itself as `<$id>#<NAME>`, with the `$id` of the rulework that declares it. That includes the string literals an action gives a variant output. A rulework below v0.10.0 keeps its short names, read as before.

## A variant is listed with its kind

A kind's variants are listed under `variants` of its entry in `act_kinds`, as short names. Awb 1:3 above lists BELEIDSREGEL and AFWIJZING with BESLUIT. An entry that adds variants to a kind names it with `extends` and declares no kind of its own: it holds `variants` and nothing else. `extends` names a kind of the own rulework short, as Awb 10:25 does with `extends: BESLUIT` for GOEDKEURING, and a kind of another rulework in full.

```yaml
# besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article 49 (v0.10.0)
act_kinds:
  # Eigen keuze: het artikel spreekt van verstrekken; die variant heet TOEKENNING.
  - extends: algemene_wet_bestuursrecht#BESLUIT
    variants:
      - TOEKENNING
```

`kind` declares the kind by its short name, with its `fields`, who performs it (`competent_authority`) and its variants. `extends` adds variants to the kind and says nothing else about it. Its fields and who performs it belong to the rulework that declares it. The loader refuses a full name in `kind`, an `extends` without `variants` or with `fields` or `competent_authority`, and an `extends` of a short name the rulework does not declare. It also refuses a full name of the rulework's own kind, which is written short. A rulework declares a kind once, in one entry with `kind`, and lists each variant of a kind once across all its entries, so the loader refuses a second `kind: X` in any article and a variant listed under `kind: X` and again under `extends: X`. The rulework that lists a variant owns it, and the ground of an act of that variant is the article that lists it.

**Migrate.** Write each variant under `variants` of the entry of its kind in the article that defines it. For a kind of another rulework, write `extends: <law>#<KIND>` with only `variants`.

## A fact is an act

An entry under `requires` declared a fact: something someone records and the engine cannot compute, such as a medical examination or the order of a card at the printer. Version 0.10.0 drops `requires`. A fact is an act of a declared kind, and what an entry said moves to the kind or to an item under `acts` ([A fact is an act in the RFC](/rfcs/rfc-062#a-fact-is-an-act)):

| An entry of `requires` | v0.10.0 |
| --- | --- |
| `fact`, a name unique in its article | the `kind` of the act; the address `<law>#<article>#<fact>` becomes `<law>#<article>#<KIND>` |
| `parameters` | the `fields` of the kind, and `parameters` on an item for what an act under that article holds beyond them |
| `competent_authority` | `competent_authority` on the kind, or on an item where the act under that article has a body the kind does not name |
| `when` | `required_when` on an item |
| `after` | nothing; the order of acts is written in `procedure_transitions` |
| `effects` with `revokes: refers_to` | `effects` on the item, with `revokes` as `refers_to` or `$x`, and `when` as `$x` |
| an entry that names another provision | nothing; an article uses another through `source` on an input |

The regeling declares the medical examination by the GGD as a kind, with who performs it. The GGD records it in its own chronicle and answers from there whether the examination took place:

```yaml
# regeling_gehandicaptenparkeerkaart, article 3 (v0.9.0)
requires:
  - fact: geneeskundig_onderzoek_verricht
    competent_authority:
      - name: Gemeentelijke Gezondheidsdienst
        type: CATEGORY
    parameters: [bsn_aanvrager, datum_onderzoek, verricht_door]
```

```yaml
# regeling_gehandicaptenparkeerkaart, article 3 (v0.10.0)
act_kinds:
  - kind: GENEESKUNDIG_ONDERZOEK
    competent_authority:
      - name: Gemeentelijke Gezondheidsdienst
        type: CATEGORY
execution:
  acts:
    - kind: GENEESKUNDIG_ONDERZOEK
      parameters: [bsn_aanvrager, datum_onderzoek, verricht_door]
```

**What an act computes.** An act computes exactly the outputs it lists under `outputs`. An act without `outputs` computes nothing. It records what is given: the fields of its kind and the parameters it lists. That holds in an article with outputs as well, such as article 3 above. Recording the examination computes nothing, and article 2 asks for `geneeskundig_onderzoek_heeft_plaatsgehad` through `source`, which the GGD answers. An output that no act lists is an ordinary output of the article. A call computes it when it asks for it, and recording an act never does. The loader refuses two acts that list the same output, and a call to the decision of an article as a whole whose act lists no `outputs`, since that decision would be empty. `competent_authority` says who performs an act, and `required_when` says when it is pending work. Neither decides whether the act is computed. One gap remains in v0.10.0: an item with both `outputs` and `required_when` is computed and does not yet show as pending work, because the cell derives pending work only from acts it records. Issue [#2303](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2303) brings it back.

**Migrate.** Under `produces`, an item without `outputs` yielded every output that no other item listed, unless it was a submission. Under `acts` it yields none, so list the outputs of each decision under `outputs`. A version on an older schema keeps its old reading.

**A duty or a possibility.** An item with `required_when` is a duty: on an article that fires as a hook, when the output it names is true, an act of the item's kind is required for the record the hook fired on, and it stands open until it is recorded. An item without `required_when` is a possibility: whoever performs the act may record it, and nothing waits for it. A municipal policy on the card asks the GGD for its advice once an application comes in ([RFC-060](/rfcs/rfc-060)). On v0.8.27 such a policy writes `requires` with `when`; on v0.10.0 the item reads:

```yaml
# beleid_gehandicaptenparkeerkaart_fictief, article 9 (v0.10.0)
act_kinds:
  - kind: GENEESKUNDIG_ADVIES
execution:
  acts:
    - kind: GENEESKUNDIG_ADVIES
      required_when: $geneeskundig_advies_vragen
```

**A kind declares its fields once.** An article that performs an act of a kind does not declare the fields of that kind again, and its item does not list them. The municipal policy declares the order of the card and names the college that issues it; the day of the order belongs to the kind, and the day of issue to AFGIFTE, which BABW 51 declares:

```yaml
# beleid_verstrekte_gehandicaptenparkeerkaarten_fictief, article 5 (v0.10.0)
act_kinds:
  - kind: BESTELLING
    competent_authority:
      - name: college van burgemeester en wethouders
        type: CATEGORY
    fields:
      - name: dag_van_bestelling
        type: date
        act_date: true
execution:
  acts:
    - kind: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#AFGIFTE
      competent_authority:
        - name: college van burgemeester en wethouders
          type: CATEGORY
```

**An act is recorded by its kind.** A kind declared under `act_kinds` can be recorded without an item anywhere, such as a hearing (7:2) or a mededeling (7:12). The record holds the fields of the kind, its article (`$act.article`) is the article that declares the kind, and the hooks on its kind fire. The order above is recorded that way. A kind that some regelwerk performs as a decision or a submission, such as BESLUIT or AANVRAAG, is not recorded by its kind alone: it takes the path of that decision or submission.

**An executogram gets a kind.** The article that describes a fact without a kind declares one now: the withdrawal of an objection or appeal under 6:21 is an INTREKKING, and the copies of a judgment under 8:79, 8:84 and 8:87 are TOEZENDING records, each article with an item for what its copy holds.

**Migrate.** Give each fact a kind, declared under `act_kinds` in the article that describes it, with `competent_authority` for who performs it and `fields` for what every act of the kind holds. Where an article holds more than the kind, or names another body, add an item under `acts` with `parameters` or `competent_authority`. Write `when` as `required_when` on that item. Rename the address in a reduction from the name of the fact to its kind. A fact name in lower case, `<law>#<article>#<fact>`, can no longer be addressed on v0.10.0: the address names the kind of the act. An entry that names another provision goes; write the dependency as an input with `source`. The loader refuses `requires` on v0.10.0 and `facts` on every version.

## Transitions in place of a procedure block

No article of the Awb lists the stages of a procedure. Each says that one act follows another, so the article whose text does so carries the step in `procedure_transitions`, with the lid it comes from. A special law or a policy adds its own steps the same way ([section 1 of the RFC](/rfcs/rfc-062#1-a-transition-lives-in-the-article-that-grounds-it)).

```yaml
# algemene_wet_bestuursrecht (v0.9.0)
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
      - name: BEHANDELING
        requires:
          - name: beslistermijn_start
            type: date
      - name: BESLUIT
        requires:
          - name: besluit_datum
            type: date
      - name: BEKENDMAKING
        requires:
          - name: bekendmaking_datum
            type: date
      - name: BEZWAAR
```

```yaml
# algemene_wet_bestuursrecht, article 1:3 (v0.10.0)
procedure_transitions:
  - from: {kind: AANVRAAG}
    to: {kind: BESLUIT}

# algemene_wet_bestuursrecht, article 3:41 (v0.10.0)
procedure_transitions:
  - from: {kind: BESLUIT}
    to: {kind: BEKENDMAKING}
```

`from` and `to` take the address of an act, one object or a list. Its `kind`, `article` and `legal_character` pick the acts the transition orders. A `variant`, `refers_to` or `leads_to` is a condition on the transition: it picks no act and refuses none. One exception: for an act without an item, such as an announcement, the `kind`, `article` and `legal_character` under `refers_to` decide whether the transition exists, while its `variant` and `leads_to` stay conditions.

The engine composes a procedure from the transitions in force when it runs. Its start is the item no transition leads to: for BABW 49 the AANVRAAG, followed by the BESLUIT and then the BEKENDMAKING. A transition is a possibility, not a duty, and has no `when`. A period is no act, so a deadline stays an output of a hook on the act it counts from; the stage BEHANDELING is gone for that reason. A node is an item, known by its kind and its article, so one procedure can hold two decisions of one kind in two articles, such as an advance and a final settlement (`packages/engine/tests/schema_conformance/valid/v0_10_0_acts.yaml`).

One article cannot hold two acts of one kind; the loader refuses them, also when their variants differ. A transition whose `from` and `to` each name an article joins the items there in one procedure, so the advance and the settlement there are one procedure through the transition of article 10; an item no such transition joins belongs to the procedure of its own article. Two starts, a cycle or a transition to an undeclared kind are errors when the procedure runs. Loading does not check the first two. It refuses a transition to a kind written in full that the loaded rulework it names does not declare. It also refuses a transition whose `from` and `to` name the same item by kind and article, since a node has any number of records and an edge to itself orders nothing. A broad `to` without an `article` that also matches the item of `from` gives no edge back to that item; its other edges stay. How items join a procedure and fill its nodes is on [Applications, Decisions and Objections](/concepts/administrative-procedures#acts-of-one-procedure-in-several-articles).

**Migrate.** Remove `procedure`, `procedure_id` and `requests`. Drop a `requests` that names its own article. For one that names another article, add a transition from the submission to the decision that names both articles, `{from: {kind: AANVRAAG, article: '4'}, to: {kind: BESLUIT, article: '6'}}`, with the other article in full, `<law>#<article>`, when it is in another rulework. The loader refuses the label `procedure` on an act. A rulework that uses the Awb's acts adds no transitions, and one that defines an order of its own adds them in the article that grounds it.

## A decision and its announcement are two acts

BEKENDMAKING is a kind of 3:41, and its `bekendmaking_datum` is the date of the act. The cell records the BESLUIT when it is taken and the BEKENDMAKING when it is made known, with a reference to the decision. The hooks on the announcement, such as 3:45 with the last day for objection, put their outputs on the announcement's record. In v0.9.0 the announcement was a stage inside the decision's record, and its day was an open term that each executing body filled per article.

```yaml
# algemene_wet_bestuursrecht, article 3:41 (v0.9.0)
hooks:
  - hook_point: post_actions
    applies_to:
      legal_character: BESCHIKKING
      stage: BESLUIT
execution:
  output:
    - name: bekendmaking_datum
      type: date
      nullable: true
  actions:
    - output: bekendmaking_datum
      value: $dag_van_bekendmaking
```

```yaml
# algemene_wet_bestuursrecht, article 3:41 (v0.10.0)
act_kinds:
  - kind: BEKENDMAKING
    fields:
      - name: bekendmaking_datum
        type: date
        act_date: true
```

That a decision has no effect before it is announced (Awb 3:40) is a rule of the reductions that read the chronicle, not of the cell.

**Migrate.** Remove an implementation of `dag_van_bekendmaking`: the day of announcement is the day the announcement is recorded, or an earlier day given with it.

## The objection path in transitions

The objection starts a procedure of its own ([What a reference to a record means](/rfcs/rfc-062#what-a-reference-to-a-record-means)). 7:11 places the decision on the objection after the BEZWAAR, 7:2 puts the hearing in between, and 7:12 places the notice after the announcement of that decision. Because a transition is a possibility, the decision also follows when the hearing is left out under 7:3. In v0.9.0 the objection was the last stage of the beschikking, with no hearing and no notice.

```yaml
# algemene_wet_bestuursrecht, article 7:2 (v0.10.0)
act_kinds:
  - kind: HOREN
procedure_transitions:
  - from: {kind: BEZWAAR}
    to: {kind: HOREN}
  - from: {kind: HOREN}
    to:
      kind: BESLUIT
      article: '7:11'

# algemene_wet_bestuursrecht, article 7:11 (v0.10.0)
procedure_transitions:
  - from: {kind: BEZWAAR}
    to:
      kind: BESLUIT
      article: '7:11'

# algemene_wet_bestuursrecht, article 7:12 (v0.10.0)
act_kinds:
  - kind: MEDEDELING
procedure_transitions:
  - from:
      kind: BEKENDMAKING
      refers_to:
        kind: BESLUIT
        article: '7:11'
    to: {kind: MEDEDELING}
```

Lid 3 of 7:12 places the notice after the announcement of the decision on the objection. The transition names that announcement by the decision it refers to. The notice follows the announcement in the procedure of the objection, and the announcement of any other decision has none.

When the decision on the objection revokes the contested decision and takes a new one in its place (7:11 lid 2), the cell records the new decision as a BESLUIT of its own under the article it rests on, referring to the decision on the objection. Its act fires the hooks like any decision, and it is announced with the decision that took it. In v0.9.0 the new decision lived only inside the output `nieuw_besluit`, and a reduction had to read it from there. The cell also records a second decision on one application and a second replacement of a decision, which it refused before; which one stands is for whoever reads the chronicle to derive ([The refusals of the cell](/rfcs/rfc-062#the-refusals-of-the-cell)).

Any act may carry `effects`, not only a decision, such as a withdrawal that revokes the application it is about. `when` reads a boolean the act holds: an output it lists, or a non-nullable boolean parameter it lists ([A fact is an act](/rfcs/rfc-062#a-fact-is-an-act)). `when` writes the boolean as a reference, `$herroepen`, as every value an article reads; before v0.10.0 it was the bare name, `herroepen`, and the loader refuses the other form on each side. An act without outputs that needs `when` lists the boolean as a parameter.

`revokes` takes the same form. It is the keyword `refers_to`, the record the act refers to, or a reference to the parameter that holds the record. Before v0.10.0 that parameter was written bare:

```yaml
# algemene_wet_bestuursrecht, article 7:11 (v0.9.0)
effects:
  - revokes: bestreden_besluit
    when: bestreden_besluit_herroepen

# algemene_wet_bestuursrecht, article 7:11 (v0.10.0)
effects:
  - revokes: $bestreden_besluit
    when: $bestreden_besluit_herroepen
```

The schema and the loader refuse a bare parameter name on v0.10.0. The loader also refuses `$refers_to`, because `refers_to` is a keyword and not a parameter. Before v0.10.0 the loader refuses the `$`.

## What is gone

| v0.9.0 | v0.10.0 |
| --- | --- |
| `produces`, `type` | `acts`, `kind` |
| `requires`; its entries that name another provision | acts of a declared kind, with `competent_authority` and `required_when`; `source` on an input |
| `applies_to.stage`, `submission`, `established_by` | `applies_to` as the address of an act: `kind`, narrowed by `article`, `legal_character`, `variant`, `refers_to` or `leads_to` |
| `decision_type` | `variant` |
| `procedure` with `stages`, `default` and `applies_to`; `procedure_id` | `procedure_transitions` in the article that grounds the step |
| `requests` | a transition from the submission to the decision that names both articles |
| `produces.moment` | `act_date` on a field of the kind |
| a hook parameter that repeats a field of the act; a parameter of type `decision` filled with the decision | `$act.<field>`; `$act.refers_to` |
| the enums of `legal_character`, `type` and `submission` | kinds and their variants declared in `act_kinds` |

`produces.moment` named the parameter that took the moment of the act. The date belongs to the kind now, so the article no longer says which parameter it is, and the loader refuses a `moment` in `acts`:

```yaml
# algemene_wet_bestuursrecht, article 4:13 (v0.9.0)
produces:
  moment:
    parameter: datum_ontvangst
```

```yaml
# algemene_wet_bestuursrecht, article 4:13 (v0.10.0)
hooks:
  - hook_point: post_actions
    applies_to:
      kind: AANVRAAG
      leads_to:
        kind: BESLUIT
        legal_character: BESCHIKKING
```

Article 4:13 reads `datum_ontvangst`, the field 1:3 declares on AANVRAAG, as `$act.datum_ontvangst`.

## One application in the chronicle

The records an application for a beschikking can lead to on v0.10.0, with what puts each one there:

```text
AANVRAAG       start of the procedure
BESLUIT        after AANVRAAG (Awb 1:3)
BEKENDMAKING   after BESLUIT (Awb 3:41), refers to the decision
BESTELLING     a kind a policy declares, after a granting BESLUIT
AFGIFTE        an act a policy lists, after BESTELLING

BEZWAAR        start of a procedure of its own (Awb 1:5, 7:11)
HOREN          after BEZWAAR (Awb 7:2), may be left out (7:3)
BESLUIT        after BEZWAAR or HOREN (Awb 7:11)
BEKENDMAKING   after that BESLUIT (Awb 3:41)
MEDEDELING     after that BEKENDMAKING (Awb 7:12)
```

How the cell keeps these records is on [Chronolexography](/concepts/chronolexography/).

## Migrate with `just migrate-schema`

The recipe takes files and directories, also outside this repository, and moves every rulework in them to v0.10.0, from any older version. It is a dry run: it prints what would change and writes nothing.

```bash
# What would happen to the demo corpus
just migrate-schema corpus/demo

# A corpus of your own, with the Awb of this repository as the set around it
just migrate-schema --set corpus/regulation ../my-corpus/regulation

# Write the files that came out clean
just migrate-schema --write --set corpus/regulation ../my-corpus/regulation
```

`--set` names ruleworks that are read and never written. A BESLUIT belongs to the rulework that declares it, so without a version of the Awb on v0.10.0 in the set the tool cannot write `algemene_wet_bestuursrecht#BESLUIT`, and says so.

The tool edits the text in place. Comments, order, layout and statutory text stay as they are, so the diff of a file holds the migration and nothing else. A comment inside a block that goes stays where the block stood, or moves above the act that replaces it.

Per file the report has these lines:

| Line | Meaning |
| --- | --- |
| `keys` | How many keys and values were kept, converted and dropped. Together they are the whole original |
| `dropped` | A value left out on purpose, with what it said and why v0.10.0 has no place for it: a unit of money, a label such as TOETS, a `requests` that names its own article |
| `review` | Converted as written, and worth reading again. A fixed `TOEKENNING` calls a refusal under the same article a grant, and a hook keeps a `legal_character` its text may not have |
| `blocker` | Left for you, with the article, the field, the reason and the decision to take |

Every key of the original has to turn up in one of the first two lines or stay in the file. The tool checks this by reading the original and the result again, and gives no result for a file where a key or a comment is unaccounted for.

A blocker says who can settle it. A `legal judgement` needs someone who reads the statute, such as whether an article marked `ALGEMEEN_VERBINDEND_VOORSCHRIFT` describes a besluit. A `modelling choice` concerns the new form: which act carries the date that `moment` held. `missing from the set` means that the ruleworks around the file do not settle which of them the name belongs to: none declares it, or more than one does. What is blocked stays in the text, so the file does not validate until someone settles it. Where v0.10.0 accepts what stands there, such as a parameter of a hook, the tool puts a comment above it that starts with `# OPEN (migrate-schema):`, and every later run reports the place until you take the comment out. `--write` skips such a file; add `--with-blockers` to write it anyway and finish it by hand. Some blockers keep a file from being written even then, because a file on v0.10.0 is not converted again. The report marks them with `then: run the migration again`: a name `missing from the set`, a block in flow style (`{...}`), and a `produces` with an item the tool cannot place. Settle those in the old file first. A second run over written files changes nothing.

Two things fall outside the tool. It does not touch scenarios, and on v0.10.0 a scenario that reads the output of a hook performs the act first ([Hooks fire on an act](#hooks-fire-on-an-act)). It also leaves alone any code that reads `produces` from the YAML. After writing, run `just validate` over the whole set. For the corpora of this repository that also checks the names of acts across ruleworks; elsewhere it warns that it does not.

## What stays readable

Schema v0.10.0 does not stop a rulework on v0.9.0 or earlier from loading. Such a rulework does have to pass the type checks of [RFC-055](/rfcs/rfc-055), which since December 2026 refuse a rulework on any version. The engine reads the version from its `$schema` and translates the old forms where it uses them; the rulework itself is not rewritten:

- A hook whose `applies_to` names no `kind` is read as the act it comes to. `{legal_character: K, stage: S}` fires on the act stage S performs, with BESLUIT when no stage is named, and `{submission: K}` fires on that submission (`packages/engine/src/hook_act.rs`).
- A stage list under `procedure` is read as a chain of transitions, each stage after the one before. A stage that names no act performs the act its name says, and BESLUIT and UITSPRAAK perform the decision. A later stage that performs a submission, such as BEZWAAR after BEKENDMAKING, starts a run of its own.
- A kind BESCHIKKING is read as a BESLUIT with that legal character. A record kept as BESCHIKKING, and an address `<law>#<article>#BESCHIKKING` in a reduction, name BESLUIT records.
- `produces`, as one object or as a list whose items name their kind in `type`, is read onto the same model as `acts`.
- `requires` is read onto the same facts the acts of v0.10.0 give, and its entries that name another provision still load. An executogram stays an executogram.
- `decision_type` counts as the variant. An application asks for the decision it names with `requests`, or else for the one beside it (`packages/engine/src/procedure_group.rs`).

The rest of the corpus is on versions v0.5.0 to v0.8.27 and works unchanged; no rulework in it is on v0.9.0. A rulework moves when it needs what this version adds. The translation is local to the engine and goes once the corpus and the demo corpus are on v0.10.0.

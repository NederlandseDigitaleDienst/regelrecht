---
title: "Hooks and Reactive Execution"
description: "How cross-cutting laws like the Awb apply to decisions automatically, without being called explicitly."
---

Some laws apply to every government decision without being called explicitly. The General Administrative Law Act (Algemene wet bestuursrecht, Awb) is the main example: whenever any government body issues a formal decision (*beschikking*), Awb rules about reasoning requirements, objection periods, and notification deadlines kick in automatically.

The law that triggers these rules does not know about the Awb. The Awb does not know about that specific law. They are decoupled by design.

## How hooks work

An article can declare a `hooks` block. This tells the engine: "fire this article whenever the conditions in `applies_to` match."

```yaml
# Awb 6:7 - sets the objection period to 6 weeks
machine_readable:
  hooks:
    - hook_point: post_actions
      applies_to:
        kind: BESLUIT
  execution:
    output:
      - name: termijn_weken
        type: number
    actions:
      - output: termijn_weken
        value: 6
```

When the Zorgtoeslagwet calculates a healthcare allowance and produces a *beschikking*, this Awb hook fires and adds `termijn_weken: 6` to the result. The Zorgtoeslagwet does not mention the Awb or objection periods.

## Hooks on acts (schema v0.10.0)

From schema v0.10.0 a hook names the kind of act it fires on, and no stage ([RFC-062](/rfcs/rfc-062)). `applies_to` names that act by its address, the object a transition also uses for `from` and `to`: `kind`, such as `applies_to: {kind: BESLUIT}`, and its narrowings. A kind, article or variant of another rulework is written in full, `<$id>#<NAME>`; the Awb names its own short ([What's New in Schema v0.10.0](/reference/schema-v0-10-0#a-name-from-another-rulework-is-written-in-full)). Every hook on that kind fires wherever such an act is performed: when a run through a procedure reaches the node of that kind, and when a cell records the act. The procedure itself follows from the transitions in the articles of the ruleworks in force ([Applications, Decisions and Objections](/concepts/administrative-procedures#stages)).

```yaml
# Awb 7:12, on the announcement of the decision on an objection
hooks:
  - hook_point: pre_actions
    applies_to:
      kind: BEKENDMAKING
      refers_to:
        kind: BESLUIT
        article: '7:11'
```

Every narrowing is optional:

- `article` limits the hook to the act performed under one article: the article of its item, or for an act without an item the article that declares its kind.
- `legal_character` and `variant` limit it to an act with that characteristic and variant, such as a BESLUIT with `legal_character: BESCHIKKING`.
- `refers_to` limits it by the record the act is about, with the same keys. For an announcement that is the decision announced. For a submission such as an objection it is the decision contested, as the caller names it (`Call::refers_to`). For a decision it is the submission it is taken on, as the caller names its article (`Call::taken_on`). These are the records `$act.refers_to` reads.
- `leads_to` limits it by an item the act leads to through the transitions, with the same keys. For a submission that is the decision it asks for, also when another article that a transition joins to it takes it ([Applications, Decisions and Objections](/concepts/administrative-procedures#acts-of-one-procedure-in-several-articles)). When no loaded rulework takes that item, the narrowed hook cannot be matched and the run fails with that error.

An act in no procedure, such as the issue of a parking card, is recorded as an act of its kind (an item under `acts`, or the kind alone), and the hooks on that kind fire when the cell records it. Such an act concerns the record it refers to: the issue of a card concerns the beschikking that granted it, so a hook on AFGIFTE can narrow by that decision's variant with `refers_to: {kind: algemene_wet_bestuursrecht#BESLUIT, variant: ...}`. `article` still names the article under which the act is performed, which for such an act is the article that lists its item or declares its kind, not the article of the decision.

A hook reads the act it fires on as `$act`, in the same form as a reduction reads a record as `$record`:

- `$act.<field>` is a field of the act: a field its kind declares under `act_kinds`, such as `bekendmaking_datum`, or a parameter of the article that performs it. A field the act does not carry is unknown.
- `$act.kind` is the kind of the act, `$act.article` the article under which it is performed, and `$act.variant` the variant of a decision by its full name (`<$id>#<VARIANT>`), or null.
- `$act.refers_to` is the record the act refers to. For an announcement that is the decision announced, with `article`, `kind`, `variant`, `fields`, `findings` and `outputs`. Each field of the decision is also there under its own name. For a decision it is the submission it is taken on, `{article}`, when the caller named it (`Call::taken_on`). For a submission or a fact of a kind, it is the record the act refers to, with its `article`, `variant` and `outputs`. The variant is null when the record has none. It is unknown when the article the record rests on is not loaded, or when the variant follows from an output that the record does not hold, for example because the item does not list it under `outputs`. Each field and output of that record and of its announcement is also there under its own name. A submission gets the record from `Call::refers_to`. Awb 6:9 reads the end of the objection period this way, as `$act.refers_to.termijn_einddatum`: Awb 3:45 gives it on the announcement of the contested decision. Otherwise it is null, and a value read through it is unknown, as is a name the record does not hold; the trace says which. `$act.refers_to` names the article as `article` only, never as `basis`. It is one record and says what the act is about, not which procedure it belongs to. A hook reads no record behind it: the loader refuses `$act.refers_to.refers_to`, and an act that concerns a second record names it in a field of its own, such as the parameter `bestreden_besluit`.

A hook does not declare a field of the act as a parameter of its own, and a parameter of type `decision` is not filled with the decision the act concerns. What a hook asks of the act beyond its fields, such as what Awb 4:2 says an application contains, it declares as a parameter; the cell then records that parameter with the act. An override of the hook's output and a filling of one of its open terms run on the same act and read the same `$act`.

An article that reads a decision with `source.article` runs it outside the procedure, so no hook fires on it there. A rulework below schema v0.10.0 that runs outside a procedure still stands at BESLUIT, as before.

A rulework that declares schema v0.10.0 or later must give every hook the kind of act it fires on; the loader refuses one without it. A hook in a rulework on an earlier version keeps firing as it did; the sections below describe that form. The engine reads its filter as the act its stage comes to: BESLUIT and UITSPRAAK perform the decision, any other stage the act it is named after. A stage list written before v0.10.0 is read as a chain of acts by the same rule, so a hook on an act also fires in such a procedure.

## Hook points

Hooks can fire at two moments during article execution:

- **`pre_actions`** - after open term resolution, before the article's own logic runs. Used for prerequisites like the Awb reasoning requirement (3:46): the decision must include a motivation. Also used for what the announcement of a decision states (3:45, 3:47).
- **`post_actions`** - after the article's logic completes. Used for consequences like the objection period (6:7).

## The `acts` annotation

For hooks to fire, the target article must declare the acts performed under it, each by its `kind`:

```yaml
# leerplichtwet_1969, article 13a
execution:
  acts:
    - kind: algemene_wet_bestuursrecht#AANVRAAG
      parameters: [bsn_jongere, eerste_verlofdag, laatste_verlofdag]
    - kind: algemene_wet_bestuursrecht#BESLUIT
      legal_character: BESCHIKKING
      variant: $soort_besluit
      outputs: [verlofdagen, verlof_raakt_eerste_twee_lesweken, verlof_verleend, soort_besluit]
```

`acts` is from schema v0.10.0 and is always a list, also with one act. A rulework on an earlier version writes `produces`, as one object or as a list of items that name their kind in `type`, and a beschikking there is `type: BESCHIKKING`. The engine reads both onto the same model.

The engine builds a hook index at load time. When it encounters an article with acts, it checks the index for matching hooks and fires them.

A hook on a decision can be narrowed. `applies_to.variant` limits it to one variant, such as TOEKENNING; below schema v0.10.0 the field is `decision_type`. `applies_to.article` limits the hook to the decision one article takes; schema v0.8.25 to v0.9.0 write it `basis`, as `<regulation>#<article>`. A hook with `article: '7:11'` in the Awb fires on the decision on an objection and leaves the primary decision alone, although both are a BESLUIT. Because the filter sits in `applies_to`, the coupling check at load time sees which decision a hook fires on. On v0.10.0 the loader refuses a short article the rulework does not have; it does not check that the article takes such a decision.

A hook in a rulework below schema v0.10.0 reads the decision it fires on differently. Give the hook a parameter of type `decision` that the host does not pass by name, and the engine fills it with a decision value: the deciding article as `basis`, the values of the parameters that article declares as `fields`, and as `taken_on` the article of the submission the decision is taken on. The engine knows the deciding article but not the submission, so `taken_on` comes from the caller (`Call::taken_on`). When the caller leaves it out, a `nullable` parameter is null and so is everything the hook reads from it; a parameter that is not `nullable` stays unknown. A hook filed under a submission gets no decision value, also when its article declares a hook on a decision as well, so what it reads from the parameter is unknown. A hook on an article the engine reaches below the top of the call, such as through a cross-law reference, gets null: the caller's submission belongs to the decision of the call, not to that article. The cell in `packages/cel` sets `taken_on` when it takes a decision ([Chronolexography](/concepts/chronolexography#recording-and-deciding)).

A hook can also apply to an application instead of a decision: `applies_to: {kind: AANVRAAG}` fires on every application. Below schema v0.10.0 the filter is `applies_to.submission: AANVRAAG`, which fires on every article whose `produces` says it establishes one ([RFC-045](/rfcs/rfc-045)). When that article also decides on the application, `acts` (or `produces` before v0.10.0) lists the two, and a hook matches the act of the kind it names. In a stage list written before v0.10.0, a staged run fires the hooks on the application at the stage named after the kind, AANVRAAG, and the hooks on the decision at their own stages ([RFC-045](/rfcs/rfc-045)).

## A fact the hook requires

An article that fires as a hook can require that something happens because of the record it fires on: ask another body for advice, send a card to the printer. It does so with `required_when` on an item under `acts` (from schema v0.10.0, [RFC-062](/rfcs/rfc-062#a-fact-is-an-act); before it `when` on a fact in `requires`, since v0.8.26, [RFC-060](/rfcs/rfc-060)), a `$`-reference to a boolean output of the article.

```yaml
machine_readable:
  hooks:
    - hook_point: post_actions
      applies_to:
        kind: algemene_wet_bestuursrecht#AANVRAAG
        article: 'besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49'
  act_kinds:
    - kind: VERZOEK_OM_ONDERZOEK
  execution:
    acts:
      - kind: VERZOEK_OM_ONDERZOEK
        parameters: [bsn_aanvrager]
        required_when: $onderzoek_nodig
```

The article records nothing. Whoever does the work, a person or a system the cell couples, records the act once it has succeeded, referring to the record the hook fired on. Until then the cell shows the fact as pending. Because the fact names that record, it is recorded once per record. A pending fact lapses when that record is revoked, or when the record it refers to is revoked by another record. An item without `required_when` is a possibility, never pending. Who records which fact is configuration of the cell, not of the rulework ([Chronolexography](/concepts/chronolexography)).

An act whose kind or item names another body in `competent_authority` is not this cell's work. It is pending at the cell of that authority, which finds it among its requests and records it in its own chronicle, holding the record it answers as `received`. The cell that holds the record waits for it and reads it there ([RFC-061](/rfcs/rfc-061)). Such a kind is often declared by another regulation, which says what the act holds and who performs it. The hook article then requires it with an item that names only the kind and when:

```yaml
acts:
  - kind: regeling_onderzoek_fictief#ONDERZOEK
    required_when: $onderzoek_vragen
```

Before v0.10.0 a fact in `requires` could wait for another with `after` (schema v0.8.27): it was required for a record only once the fact it named was recorded for that record. Version 0.10.0 drops `after`; the order of acts is written in `procedure_transitions`.

A hook on an act can declare a parameter named after the field its kind of act marks with `act_date`, such as `datum_ontvangst` of the AANVRAAG (Awb 1:3). The cell fills it with the day it records the act, unless whoever records the act gives an earlier day. Awb 4:13 and 6:9 read the day of receipt this way.

## When two hooks give one output

Several hooks can fire on one decision and set the same output. The engine fires them highest priority first: lex superior (a WET before an AMVB), then lex posterior (the latest `valid_from`; a rulework without one comes last in its layer). The first value an output gets is the winner's, and its provenance and trace name that rulework, also when the index lists a lower hook first. A lower hook still runs, so its other outputs and its errors stay visible, but it cannot replace the winner's value, and a void it declares does not mark that value as voided. A void takes no part in the ranking: when a higher hook voids an output and a lower one gives it a value, the value stands.

Two hooks that give the same value agree, also when their priority is equal, as with two articles of one regulation that both require the same notice on a decision. A different value is an error when the two hooks have equal priority, or when they share a layer and one of them has no `valid_from`. No rule then picks a winner.

## The objection-deadline chain

Awb hooks compose into a chain:

1. **Awb 3:46** (pre_actions hook on the BESLUIT) - sets `motivering_vereist: true`
2. The target law's article runs and produces the decision
3. **Awb 6:7** (post_actions hook on the BESLUIT) - sets `termijn_weken: 6`
4. Later, the decision is announced, an act of kind BEKENDMAKING:
5. **Awb 3:45** (pre_actions hook on the BEKENDMAKING) - states the remedy and the last day of the period (`termijn_einddatum`), which it takes from Awb 6:8. 6:8 is not a hook: it counts the weeks of 6:7 from the notification date

```yaml
# Awb 3:45 - the announcement states the last day of the period
machine_readable:
  hooks:
    - hook_point: pre_actions
      applies_to:
        kind: BEKENDMAKING
  execution:
    input:
      - name: einde_termijn
        type: date
        nullable: true
        source:
          regulation: algemene_wet_bestuursrecht
          output: laatste_dag_termijn   # Awb 6:8
          parameters:
            bekendmaking_datum: $act.bekendmaking_datum
    output:
      - name: termijn_einddatum
        type: date
        nullable: true
    actions:
      - output: termijn_einddatum
        value: $einde_termijn
```

The day of the announcement is a field of the act (`$act.bekendmaking_datum`). The hook also reads the decision announced (`$act.refers_to`) and asks Awb 7:1 whether objection comes first ([What the announcement states](/concepts/administrative-procedures#what-the-announcement-states)).

## Overrides (lex specialis)

Sometimes a specific law overrides a general Awb rule. The Aliens Act (*Vreemdelingenwet*) article 69 says: *"in afwijking van artikel 6:7 Awb bedraagt de termijn vier weken"* ("departing from Awb article 6:7, the period is four weeks").

This is modeled with `overrides`:

```yaml
# Vreemdelingenwet, article 69
machine_readable:
  overrides:
    - law: algemene_wet_bestuursrecht
      article: '6:7'
      output: termijn_weken
  execution:
    output:
      - name: termijn_weken
        type: number
    actions:
      - output: termijn_weken
        value: 4
```

The Awb does not know it is being overridden. The Vreemdelingenwet unilaterally replaces the value. This only applies when the Vreemdelingenwet is part of the execution chain (a Participatiewet case is not affected by this override).

### Voiding an output

An override can also say that the output does not arise at all, rather than being replaced by another value:

```yaml
machine_readable:
  overrides:
    - law: algemene_wet_bestuursrecht
      article: '6:7'
      output: termijn_weken
      voids: true
      legal_text_excerpt: "geen bezwaar mogelijk"
```

This distinction is legal, not technical. *"Bestaat geen aanspraak"* is not an entitlement of zero: an entitlement of zero is still a decision, so it carries legal remedies and a ground for recovery, and no entitlement carries neither. Writing a void as `value: 0` would erase that difference. The engine reads the flag and needs no knowledge of administrative law to act on it.

An override of another law's output applies only inside an execution that the overriding law started, as above. An article overriding an output of **its own** law is a different claim: there is no other law to protect from, so it applies whenever that law runs. Without that, the outcome would depend on the route in, and an amount the statute says does not arise would still be handed out when a third law read the output directly. `voids` is what exposed this, but the rule is about same-law versus cross-law and holds for a replacement too. See [RFC-041](/rfcs/rfc-041) for the amendment it makes to the contextual-law rule.

### Reading the value an override departs from

A special rule often states its departure in terms of the general rule. Take an (illustrative) article saying *"in afwijking van artikel 2 van de Wet op de zorgtoeslag wordt de zorgtoeslag met tien procent verhoogd"*. The overriding article reads the very output it replaces:

```yaml
overrides:
  - law: wet_op_de_zorgtoeslag
    article: '2'
    output: hoogte_zorgtoeslag
execution:
  input:
    - name: zorgtoeslag_volgens_wet
      source:
        regulation: wet_op_de_zorgtoeslag
        output: hoogte_zorgtoeslag
  actions:
    - output: hoogte_zorgtoeslag
      value:
        operation: MULTIPLY
        values: [$zorgtoeslag_volgens_wet, 1.1]
```

That read is the general rule's value, computed with this override held back, and the override applies once. The same holds for an article that `implements` an open term of a law and reads that law: it reads the law without its own filling, which is the next implementation or the `default`. A `voids` override is not included: reading a voided output still yields the void.

A replacing override takes effect where the overridden article sets the output, so the article's own actions that read it see the replaced value, like every other reader: a monthly amount derived from `hoogte_zorgtoeslag` in the same article follows the raised amount. The article runs its actions in dependency order, so where an action stands in the file never changes which value it reads; only the assignments of an output that is set more than once keep their order among themselves. An override may read the inputs of the article it overrides, but not its other outputs: the engine refuses that, because which of them were already set would depend on the order of the actions in the file. A name that is both an input and an output of that article is the input to the override, except the replaced output itself, which the override receives as the article computed it.

### How overrides differ from IoC

| | IoC (`open_terms` + `implements`) | Overrides |
|---|---|---|
| General law | Knows it delegates, declares `open_terms` | Does not know, declares nothing |
| Specific law | Declares `implements` | Declares `overrides` |
| Legal text | *"Gelet op artikel..."* | *"In afwijking van artikel..."* |
| Relationship | Bilateral (both sides participate) | Unilateral (only the overrider declares) |

## Administrative procedure stages

A *beschikking* takes shape over time, as one act after another: the application, the decision, its announcement. From schema v0.10.0 the articles that place one act after another say so in `procedure_transitions`, and a hook on an act fires at the node that performs it (see [Hooks on acts](#hooks-on-acts-schema-v0100)); a hook written before schema v0.10.0 binds to a stage name with `applies_to.stage`. The transitions of the Awb, and the hooks that fire on each act, are in [Applications, Decisions and Objections](/concepts/administrative-procedures#stages).

The engine yields between the nodes of a procedure, returning accumulated outputs and indicating what inputs are needed for the next node. The engine itself stays stateless; the procedure state is managed externally.

## Further reading

- [Cross-Law References](./cross-law-references) - how laws reference each other explicitly
- [Inversion of Control](./inversion-of-control) - how a law leaves a value to another regulation
- [Traceability](./traceability) - how hook and override nodes appear in an execution trace
- [Temporal Validity and Dates](./temporal-and-dates) - the date arithmetic behind the objection-deadline chain
- [RFC-007: Cross-Law Execution](/rfcs/rfc-007) - hooks and overrides specification
- [Applications, Decisions and Objections](./administrative-procedures) - an Awb procedure in the law format
- [RFC-008: Bestuursrecht/Awb](/rfcs/rfc-008) - the administrative procedure model
- [Rules as Executed, section 4.9](/research/rules-as-executed#sec:modes) - the position paper's four execution modes, with the hook as the declared trigger of the reactive one

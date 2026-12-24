---
title: "Applications, Decisions and Objections"
description: "How the law format models an Awb procedure: what an article establishes, the hooks on an application, the acts that follow one another, an objection that takes a decision again, and the appeal to the court."
---

A specific law says that someone may apply for something. The procedure around that application comes from the Algemene wet bestuursrecht (Awb), from what the application must contain up to the objection against the decision. The rulework of the specific law does not have to name the Awb. The Awb articles attach themselves to the application and the decision through hooks.

[RFC-045](/rfcs/rfc-045) gives the design and its reasons. [Chronolexography](/concepts/chronolexography) shows how a cell, the organization that keeps a chronicle of its legal facts, records the procedure.

## What an article establishes

An article that establishes an application and decides on it lists both under `acts` (schema v0.10.0; before it, `produces` with `type`):

```yaml
acts:
  - kind: algemene_wet_bestuursrecht#AANVRAAG
    parameters: [bsn_aanvrager, gevraagde_datum]
  - kind: algemene_wet_bestuursrecht#BESLUIT
    legal_character: BESCHIKKING
    outputs: [vergunning_verleend]
    derived: [vergunning_geldig_tot]
```

- The application lists what it contains. Both acts belong to the procedure of their article, and Awb 1:3 lid 3 leads from an application to a besluit, so the application asks for the decision beside it (Awb 4:2 lid 1 onder c).
- The decision is a BESLUIT, the one kind of besluit Awb 1:3 declares. A rulework other than the Awb names the Awb's kinds in full, as here. That it is a beschikking (lid 2) is its `legal_character`, beside its `kind`.
- The decision lists its `outputs`. `derived` holds values that follow from the decision but are not part of it, such as the end date of a permit.
- [Law Format](/concepts/law-format#what-the-article-produces) gives the rules for the list. An article with one act lists that one act; `acts` has no object form.

### Acts of one procedure in several articles

When a law puts the application in one article and the decision in another, a transition that names both articles joins them in one procedure (schema v0.10.0, [RFC-062](/rfcs/rfc-062)):

```yaml
# article 4
acts:
  - kind: algemene_wet_bestuursrecht#AANVRAAG
    parameters: [adres]
# article 6
procedure_transitions:
  - from: {kind: algemene_wet_bestuursrecht#AANVRAAG, article: '4'}
    to: {kind: algemene_wet_bestuursrecht#BESLUIT, article: '6'}
acts:
  - kind: algemene_wet_bestuursrecht#BESLUIT
    legal_character: BESCHIKKING
    outputs: [vergunning_verleend]
```

A procedure is the items the transitions in force join. A transition whose `from` and `to` each name an `article` joins the item there on the one side to the item on the other, and an article of another rulework is named in full, `<law>#<article>`. Which rulework declares the transition does not matter. Items join only through their articles. A transition that names one side by its kind alone joins nothing. The transition of Awb 1:3 lid 3, from any application to any besluit, only orders items a procedure already holds. An act that no transition joins belongs to the procedure of its own article. The acts of one article are always one procedure, so an article holds at most one act of a kind, even when their variants differ. A law with two beschikkingen puts each in its own article, with its own transition from its application. The engine finds the articles a transition joins through an index of the transitions by the articles they name, so composing a procedure reads its own articles and not the whole corpus.

A draft of schema v0.10.0 grouped acts of several articles with a label `procedure` on each act. The released schema has no such label, and the loader refuses it.

What an item is to its procedure follows from the transitions of the ruleworks in force (see [Stages](#stages)), and from no list of kinds. The start is the item that no transition from another item leads to; several items of the same kind that nothing leads to, such as two applications in two ruleworks, fill it together. The nodes are the acts the transitions reach from the start. A node is an item, known by its kind and the article it is in. An act that no item performs, such as an announcement, is a node known by its kind and the article that declares the kind: 3:41 for BEKENDMAKING. Any other item of the procedure stands on its own. A withdrawal of an application needs no item: its article declares the kind INTREKKING, and the cell records it by that kind with `refers_to` naming the application, as it records an announcement. When the procedure runs, a node can have any number of records.

An item that leads on to an item of another kind is a submission, as an application leads on to the decision. An advance that leads on to the decision settling it stays a decision; when one article holds both, that article concludes with the settlement. What an article concludes with is the one item that fills a node and from which the transitions lead to no item of another kind, and to no later item of its own kind in the same article. An item alone in its procedure, with no transition to another item, still fills its one node.

These places follow from the transitions that are loaded when an article runs, so the checks on them run then and not when a rulework loads. Two starts, a kind no rulework in force declares and a cycle are errors, with a message that names the articles. Two starts are two items of different kinds that each lead on and that no transition orders, such as an application and an objection that both lead to one decision. A procedure is named by `<law>#<article>` of its start, whichever of its articles is asked. When several items of one kind start it, the procedure takes its name from the first of them, ordered by law id and then by the order of the articles in that law. An article that holds only an application runs through the AANVRAAG node of its procedure: the application gets its date (`act_date`), and the hooks on the application fire.

A procedure may hold several decisions of one kind, each in an article of its own. A transition orders them by `article`, as an advance under article 8 followed by a settlement under article 9: `{from: {kind: BESLUIT, article: '8'}, to: {kind: BESLUIT, article: '9'}}`. The stage of each is named after its kind and article, as `BESLUIT/wet_subsidie#8`. A stage whose kind is the only one of its kind in the procedure keeps the bare kind, as `BEKENDMAKING`. An article that holds two acts of one kind fails to load. A name of its own on an act would tell the two apart, and the schema does not have one yet.

In a transition, `kind`, `article` and `legal_character` pick the acts. A `variant`, `refers_to` or `leads_to` is a condition on the transition. A policy that places an order after a grant writes `{from: {kind: BESLUIT, variant: TOEKENNING}, to: {kind: BESTELLING}}`. The order is a node after the decision whatever its variant turns out to be, and the stage of the order lists the condition in `ProcedureStage::grounds.conditions`. The run records an act even when it does not meet a condition, so an order after a refusal is recorded too; whether the records meet it is for a view of the procedure to show. What is known before the run does count. The record an announcement refers to is the decision before it, so the announcement of the decision under 7:11 is followed by the notice of 7:12, and the announcement of another decision is not.

A rulework on schema v0.9.0 or earlier keeps `requests`: an application asks for the decision it names with it, or else for the one beside it, and joins that procedure. Its kind BESCHIKKING is read as a BESLUIT with that legal character.

## The Awb hooks onto the application

```yaml
# Awb 4:2
hooks:
  - hook_point: pre_actions
    applies_to:
      kind: AANVRAAG
      leads_to:
        kind: BESLUIT
        legal_character: BESCHIKKING
```

- A hook names the act it fires on (`kind`, [RFC-062](/rfcs/rfc-062)). Awb 4:2 and 4:13 narrow it to an application for a *beschikking*, which is what titel 4.1 covers: `leads_to` narrows the decision the transitions lead to from the application. Such an application gets the requirements of 4:2 (name, address, date, signature) and the decision period of 4:13.
- `article` limits a hook to the act performed under one article, and `refers_to` to an act about a record of that kind, such as the announcement of the decision under 7:11.
- Awb 4:13 counts the period from the day of receipt. That day is the field `datum_ontvangst` of the application, which Awb 1:3 marks as the date of the act (`act_date: true`). The cell fills it with the day it records the application, unless whoever records it gives an earlier day, such as the Friday the application came in. Before v0.10.0, 4:13 named it with `produces.moment`.

[Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution) covers hooks in general.

## Stages

Up to schema v0.9.0 a procedure was a list of stages that the Awb held in one block ([RFC-008](/rfcs/rfc-008)). From v0.10.0 no rulework holds a procedure as a whole ([RFC-062](/rfcs/rfc-062)). The article whose text places one act after another says so in `procedure_transitions`, with a comment that names the lid, and the engine composes the procedure from those transitions. A transition orders two acts only when both happen; it does not require the second. It runs from act to act, so a period is no step; a deadline stays an output of a hook on the act it counts from. A policy or a special law adds transitions through its own articles.

The Awb holds these:

| Article | From | To |
|---|---|---|
| 1:3 lid 3 | AANVRAAG | BESLUIT |
| 3:41 | BESLUIT | BEKENDMAKING |
| 7:2 | BEZWAAR | HOREN |
| 7:2 | HOREN | BESLUIT with `article: '7:11'` |
| 7:11 lid 1 | BEZWAAR | BESLUIT with `article: '7:11'` |
| 7:12 lid 3 | BEKENDMAKING with `refers_to: {kind: BESLUIT, article: '7:11'}` | MEDEDELING |
| 8:70 | BEROEP | UITSPRAAK |
| 8:79 | UITSPRAAK | TOEZENDING |

So an application is followed by the decision, with Awb 3:46 and 6:7 on it, and the decision by its announcement, where 3:45, 3:47 and 10:10 say what the announcement states. A decision nobody applied for, such as a subsidy the authority sets of its own accord (Awb 4:44 lid 4, 4:47), starts its own procedure at the decision, so no hook on an application fires in its run. An objection starts a procedure as well. 7:2 puts the hearing before the decision on it, and 7:11 lets that decision follow without one, since 7:3 allows the hearing to be left out. The hooks of 6:5, 6:9 and 7:10 fire on the objection, and at the announcement of the decision on it 6:23 and 7:12 add to 3:45 and 3:47. The appeal is followed by the judgment and by making a copy of it available to the parties (Awb 8:79).

The Awb declares these kinds under `act_kinds`: BESLUIT and AANVRAAG in 1:3, BEZWAAR in 1:5, HOREN in 7:2, MEDEDELING in 7:12, BEROEP in 8:1, BEKENDMAKING in 3:41, UITSPRAAK in 8:70 and TOEZENDING in 8:79. A beschikking is no kind of its own: it is a BESLUIT with `legal_character: BESCHIKKING` (1:3 lid 2), and a hook or a transition narrows on it by comparing that string. Where an article does not define its kind, as 8:1 and 8:70 do not, a comment says where the term comes from. A kind carries a date field only where an article counts from that date, and that field is marked `act_date: true`: `datum_ontvangst` of the application (4:13), the objection and the appeal (6:9), `bekendmaking_datum` (6:8) and the `dagtekening` of the judgment (8:79). The marked field defaults to the day the cell records an act of the kind; whoever records it may give an earlier day, never a later one, and the record notes that. The variants are listed under `variants` of their kind's entry in `act_kinds`, all on BESLUIT: BELEIDSREGEL and AFWIJZING in 1:3, GOEDKEURING in 10:25. The Awb does not name a grant, so it declares no TOEKENNING. A rulework that grants declares that variant itself, in the article that grants, as BABW 49 and Leerplichtwet 13a each do. The rulework's entry for it names the Awb's kind in full with `extends: algemene_wet_bestuursrecht#BESLUIT` and holds only `variants`; Awb 10:25 adds GOEDKEURING to its own kind with `extends: BESLUIT`. The ground of a grant is the article that lists the variant in its own rulework. An article that both grants and refuses takes its variant from an output: `variant: $<output>` names a string output that holds it, and an `IF` sets that output, as BABW article 49 does with TOEKENNING and AFWIJZING. A hook narrowed by `variant` then fires only on a decision of that variant, and a transition narrowed by it carries that variant as its condition. Some acts are recorded apart: a duty with `required_when`, and an act whose item or kind names its performer with `competent_authority`. Such an act is recorded on the article that lists or declares it, its `article`, and is no stage of the run of the decision it follows, and neither is an act that follows only such acts. For now it is these fields, and not what the act computes, that decide whether a node no item fills is a step of the run: `competent_authority` on the item or its kind, and `required_when`. The engine reads them as the `competent_authority`, `when` and `after` of a fact, and a fact under `requires` below v0.10.0 is always recorded apart ([issue #2336](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2336)). A rulework on schema v0.9.0 or earlier keeps its stage lists and its old hooks; [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution#hooks-on-acts-schema-v0100) says how they are read.

As with everything else in a rulework, the ground of an act is the article that declares it. No separate field records it. A stage names those articles in `ProcedureStage::grounds`. The article that declares the act's kind is one of them, and so is each article that declares its variant. An article that declares a transition leading to the stage is one as well. The start of a procedure has no such transition. The trace of a run at a stage has a node for each of these articles, anchored at its text. For a decision on an objection, 1:3 declares BESLUIT, 7:11 declares the transition from the objection, and 7:2 declares the transition from the hearing. A stage list on schema v0.9.0 or earlier declares none of these in an article, and names none.

Outside a procedure, as in a bare evaluation in a scenario or the editor, or a cross-law call, no act is performed and no hook fires.

An act need not be part of a procedure. From schema v0.10.0 a fact is an act of a declared kind ([RFC-062](/rfcs/rfc-062#a-fact-is-an-act)): issuing a disabled parking card is an act of the kind AFGIFTE, which BABW 51 declares, and a municipal policy lists it under `acts` with the college as `competent_authority`. A kind can also be recorded without an item anywhere, such as a hearing (7:2) or a mededeling (7:12). The cell records the act with its kind. It fills the field of the kind marked `act_date` with the day it records the act, so the form does not ask it, and the hooks on that kind fire. BABW 51 hooks on AFGIFTE and computes the end of the card's validity from the day of issue, so that date is on the record of the issue and not on the decision that grants the card. Article 2 of the Regeling gehandicaptenparkeerkaart hooks on AFGIFTE as well: whether the card may be issued without a medical examination is checked at the issue. It reads the applicant and the date of the application from the decision the issue refers to (`$act.refers_to`). An issue refers to the decision that grants the card, and so does the order of the card that the municipal policy places before it. Whoever records the act supplies the other fields of its kind and the parameters its item lists; the decision does not ask them. A hook on the act may ask a finding of the deciding authority (`decided_per_case_by`); whoever records the act gives it, as for a decision, and the record holds it with its fields. A value that is no field of the act and no finding a hook asks is refused. A fact without `kind` in a rulework on schema v0.9.0 or earlier stays an executogram. Whether the kind is declared somewhere is checked over the corpus by `just validate`, not when a rulework loads, because a rulework loads before the ones it refers to.

### The day a decision is made known

Awb 3:41 says how a decision is made known (by sending or handing it to those concerned), not on which day. It declares the kind BEKENDMAKING with the field `bekendmaking_datum`, marked as the date of the act (`act_date: true`). A decision and its announcement are two acts, and a cell records them as two records. `Cell::decide` records the decision; `Cell::announce` records the announcement, of kind BEKENDMAKING, with the same `basis` and with `refers_to` the decision. The announcement is a node of its own, so the hooks on BEKENDMAKING (3:45, 3:47, 6:23, 7:12, 10:10) fire on it and their outputs are on its record. Its day is the day the cell records it; whoever records it may give an earlier day, never a later one. The chronolexografie PoC and RegelHet announce a decision on the day they record it. In a run without a cell, the caller gives the date, as for any input a node of the procedure requires. A decision in a rulework below schema v0.10.0 whose stage list names no acts keeps its announcement inside the decision.

Neither the engine nor the cell decides what an unannounced decision is worth. Awb 3:40 says a decision takes effect only once it is announced, and that rule is in the reductions that count decisions: a step on the decision keeps what it decided, and a step on its announcement makes that count (`reductie_geldige_gehandicaptenparkeerkaart` in the chronolexografie PoC). An objection lodged before the period starts is likewise recorded and not refused: Awb 6:10 makes it admissible if the decision existed by then, and that belongs in the regelwerk.

3:41 says nothing about the channel. Its first paragraph fixes the manner (sending or handing over) and names no channel. A policy that chooses one gives it as its own output. Electronic sending is allowed only within Awb 2:8.

### What the announcement states

Every output of a hook on the act BEKENDMAKING is something the announcement of a decision states. Awb 3:45 gives the remedy that is open (`rechtsmiddel`), by whom (`rechtsmiddel_door`), with which body (`rechtsmiddel_bij`), and the last day of the period (`termijn_einddatum`), which it takes from 6:8 with `source`, counting from the day of the announcement (`$act.bekendmaking_datum`). The hook reads the decision announced (`$act.refers_to`) and asks Awb 7:1 whether objection comes first. If it does not, the remedy, by whom and with which body are `null`. Whether appeal is open follows from 8:1 with the exceptions in 8:3, 8:4 and 8:5, which are not modeled. Against a besluit van algemene strekking that holds a generally binding rule or a policy rule, 8:3 opens no appeal, and the hook still states objection.

3:47 gives the article the decision was taken on (`wettelijk_voorschrift`). 10:10 gives on whose behalf a decision under mandate is taken (`namens_bestuursorgaan`), an open term a mandate decision fills.

On a decision on an objection (the decision under 7:11 the announcement `refers_to`), 7:12 adds the ground for not hearing the objector (7:3), and 6:23 gives the last day of the period for appeal under the same names as 3:45. Like 3:45 on that decision, 6:23 states no appeal. Both hooks give the same values under the same names; if they ever differed, the run would fail, because neither has priority.

Whether the decision announced was taken on an objection, which 7:1 asks, follows from its `taken_on`: the submission it was taken on, which the caller names (`Call::taken_on`, see [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution#hooks-on-acts-schema-v0100)). The cell names it for every decision it records.

## What the decision needs

The law says what the decision needs. The process supplies it from three places:

- the application, by field name;
- policy, through `implements` ([Inversion of Control](/concepts/inversion-of-control)). A policy may use the answer that a cell gives from its own records ([Chronolexography](/concepts/chronolexography#answering-from-the-chronicle));
- the authority, for a term with `decided_per_case_by`. The authority gives a finding: what it decides itself on an open norm in a single case. The finding is keyed by the term's id.

When a policy fills an open term, the term gets the policy's value. The engine does not ask the authority for a finding. If the policy wants the authority to judge a case itself, the policy says so with an open term of its own ([Inversion of Control](/concepts/inversion-of-control#policy-that-fills-an-open-term-with-a-cells-answer)). [Cross-Law References](/concepts/cross-law-references#calling-the-decision-of-an-article) says when the engine refuses a finding.

## Objection

An objection is a second submission. Awb 7:11 establishes it and also decides on it. The objection holds the contested decision. To decide on the objection, Awb 7:11 takes the contested decision again:

```yaml
# Awb 7:11
acts:
  - kind: BEZWAAR
    parameters: [bestreden_besluit]
  - kind: BESLUIT
    outputs: [bezwaar_ontvankelijk, heroverweging_geeft_aanleiding,
              bestreden_besluit_herroepen, nieuw_besluit]
input:
  - name: heroverweging
    type: decision
    nullable: true
    source:
      article: $bestreden_besluit
```

The decision on the objection is a BESLUIT without `legal_character`: the article speaks of a "beslissing op het bezwaar", not of a beschikking. The objection is in the same procedure, the one of 7:11, and starts it; the transitions of 7:2 and 7:11 lead from it to the decision. This call runs on the day of the decision on the objection. It uses the fields and findings of the contested decision, plus any new findings of the authority. [Cross-Law References](/concepts/cross-law-references#calling-the-decision-of-an-article) describes the decision value.

The authority judges two questions of admissibility case by case, as open terms of 7:11 with `decided_per_case_by`. Is the objector an interested party (Awb 7:1 lid 1 with 8:1 and 1:2)? And for an objection that came in late, can the objector reasonably not be held at fault (Awb 6:11)? 7:11 tests the period first, then the contested decision, then the interested party, and the engine stops at the first test that fails. The cell still refuses a decision without a required finding of the deciding article, also one the engine would not reach. So the authority gives both findings on every objection, and the one under 6:11 only counts when the objection is late.

| Situation | Result |
|---|---|
| Late (Awb 6:9), and the authority finds the objector at fault | Not admissible; no reconsideration |
| Late, but the authority finds the objector not at fault (Awb 6:11) | Admissible as far as the period goes |
| Against a decision on objection (Awb 7:1 lid 1 onder a) | Not admissible. The engine sees this because the contested decision's `taken_on` is 7:11 |
| The authority finds the objector no interested party (Awb 7:1 lid 1 with 8:1) | Not admissible; no reconsideration |
| Admissible, and the outputs are the same | Unfounded; the decision stands |
| Admissible, and an output differs | The decision is revoked; `nieuw_besluit` holds the new decision, which the cell also records as a decision of its own |

Only `outputs` count. A `derived` end date that shifts because the day is later does not make the objection founded.

In the Awb in `corpus/regulation`, 7:11 declares the effect `revokes: $bestreden_besluit` when `bestreden_besluit_herroepen` is true. A reduction that plays the chronicle then no longer counts the contested decision ([Which records count](/concepts/chronolexography#which-records-count)).

The new decision is a decision of its own. The cell records it with the kind its article takes and the variant its outputs give, with `basis` the article whose power it rests on (BABW 49 for a disabled parking card) and with `refers_to` the decision on the objection. Its act fires the hooks on that kind like any decision, so a policy that orders and issues a granted card does so for a card granted on objection too. It is made known with the decision on the objection (Awb 7:12): when the cell records that announcement, it records one for the new decision on the same day.

## Appeal

Against the decision on the objection, an interested party (*belanghebbende*) can go to court (Awb 8:1). Awb 8:70 establishes the appeal and decides on it, as 7:11 does for the objection.

The judgment has the kind `UITSPRAAK`. A court is not an administrative body (Awb 1:1 lid 2 onder c), so what it decides is not a *besluit*. The appeal starts a procedure of its own, in which 8:70 leads from the appeal to the judgment and 8:79 from the judgment to the copy for the parties (TOEZENDING).

```yaml
# Awb 8:70
acts:
  - kind: BEROEP
    parameters: [bestreden_besluit]
  - kind: UITSPRAAK
    outputs: [beroep_ontvankelijk, beroep_gegrond, uitspraak_strekt_tot,
              geschonden_geoordeelde_rechtsregel, bestreden_besluit_vernietigd,
              rechtsgevolgen_vernietigd, opdracht_nieuw_besluit,
              termijn_nieuw_besluit_einddatum]
```

- Awb 6:5 and 6:9 hook onto the appeal just as onto the objection. Their text speaks of the "bezwaar- of beroepschrift", and their output names follow that text: `termijn_einddatum`, `bezwaar_of_beroepschrift_tijdig_ingediend`. On a decision on objection, `termijn_einddatum` is the last day for lodging the appeal. 6:9 and 7:10 read it from the announcement of the contested decision, as `$act.refers_to.termijn_einddatum`.
- An appeal is admissible when all of these hold:
  - it came in on time, or the court finds that the appellant can reasonably not be held at fault for the delay (6:11);
  - the contested decision was taken on objection (`taken_on` is 7:11, Awb 7:1 lid 1);
  - the court finds the appellant an interested party (8:1).
- Whether the appeal is well founded is for the court to judge. The court finds whether the decision breaches a rule of law, and which rule (8:77 lid 2). These are open terms with `decided_per_case_by`, and the court gives them as findings.
- When the appeal is well founded, 8:70 reads 8:72. The court annuls the decision. Its legal effects go with it, unless the court keeps them in force (lid 3 onder a).
- The court may also decide the case itself (lid 3 onder b). 8:72 then takes the contested decision again with the court's findings, as 7:11 does. 8:70 gives the result as `uitspraak_in_de_plaats`.
- If the court neither keeps the legal effects nor decides the case itself, it orders a new decision, within a period if it sets one (lid 4).

| Situation | Result |
|---|---|
| Late (Awb 6:9), and the court finds the appellant at fault | Not admissible; the court judges nothing |
| Late, but the court finds the appellant not at fault (Awb 6:11) | Admissible as far as the period goes |
| Against a decision on an application, without objection (Awb 7:1 lid 1) | Not admissible |
| No rule breached | Unfounded; the decision stands |
| A rule breached, legal effects not kept | Well founded: the decision is annulled, with an order for a new decision |
| A rule breached, legal effects kept | Well founded: the decision is annulled, and no new decision is needed |
| A rule breached, and the court decides the case itself | Well founded: the decision is annulled, and the judgment holds the decision in its place. There is no order |

A party records the receipt of the copy of the judgment (8:79) as a fact (`Cell::record_receipt`). In the Awb in `corpus/regulation` that fact revokes the decision it refers to when the court annulled it with its legal effects (`rechtsgevolgen_vernietigd`). A judgment that keeps the legal effects revokes nothing. When the court decides the case itself, the copy holds the decision in its place (`uitspraak_in_de_plaats`) as an `object`, not a `decision`: the receiving cell reads it and does not take it anew. When the decision in place is a decision on an objection, 8:72 gives the new decision it took on the application (7:11 lid 2) as `in_de_plaats_gesteld_primair_besluit`, and the copy holds it as `primair_besluit_in_de_plaats`. If that decision on the objection revokes nothing, both are `null` and the original decision on the application stands.

A provisional measure of the voorzieningenrechter lapses as soon as the objection, or the appeal against the decision on it, is withdrawn (8:85 lid 2 onder b). The Awb in `corpus/regulation` records the withdrawal as a fact of 6:21 that refers to the objection or to the decision on it, so a reduction finds it beside the decision. The reduction that lets the measure lapse is the PoC's; `corpus/regulation` has none. Under a, where the period for appeal passes unused, the measure does not lapse yet in the PoC ([open questions](/concepts/chronolexography/open-questions)).

[RFC-053](/rfcs/rfc-053) gives the design. `scenarios/beroep.feature` next to the Awb in `corpus/regulation` plays the admissibility of an appeal. The vakantieverlof case of the chronolexografie PoC plays the rest of these cases on that Awb, in `packages/poc-chronolexografie/corpus/casussen/vakantieverlof/regulation/nl/wet/algemene_wet_bestuursrecht/scenarios/beroep.feature`.

## Open questions

A question is listed only when a choice is still to be made, when it needs investigation first, or when it needs a large refactor or a breaking change to the schema. [Open Questions in Chronolexography](/concepts/chronolexography/open-questions) gives the rule.

| Question | Why open |
|---|---|
| Awb 8:72 lid 4 says the court "kan" (may) order a new decision. The model always orders one when the court annuls, does not keep the legal effects and does not decide the case itself. It does not model the court's instructions. Should the order be a finding of the court instead? | Choice |
| The court can decide the case itself and grant a parking card. The municipality's reduction then counts that card as an earlier card. But the reduction is silent on whether the card is still valid, so the college judges that. The row of the decision the court set in place holds no end of validity, because that runs from the issue of the card, and only the municipality records an issue. Should the court's decision value carry the derived data too? | Choice |
| An appeal against the judgment (*hoger beroep*, Awb 8:104 and 8:105) is recorded as text only. How the judgment of a higher court would reach the cells of the lower court and the administrative body is not designed yet. | Investigation |
| Which article 7:11 calls is known only at run time. So the dependency graph, the editor and the type checker do not see that link. | Large refactor |
| Of the motivation requirements in Awb 3:46 to 3:50, 3:46 is modeled as a flag that the decision needs a motivation, and 3:47 as a hook that gives the statutory basis when the decision is made known ([What the announcement states](#what-the-announcement-states)). That the motivation itself is stated is a duty without an output. These are not modeled: 3:48 (when the motivation may be omitted), 3:49 and 3:50 (referring to an advice and departing from one). The engine already knows much of a motivation: the legal basis, who filled each open term, and the trace. Should that go into the decision record? The answer bears on the Awb 4:84 question in [Open Questions in Chronolexography](/concepts/chronolexography/open-questions), because a departure from policy must be motivated. | Choice |
| Each substantive article establishes its own application (an act of kind AANVRAAG in its `acts`). Awb 4:1 says that an application for a *beschikking* goes to the competent body. So 4:1 could establish every such application once, and the substantive article would only say what is decided. The Awb would then say in one place what an application is. Awb 4:5 (not processing an incomplete application) would hook onto that one article. | Choice; breaking schema change |

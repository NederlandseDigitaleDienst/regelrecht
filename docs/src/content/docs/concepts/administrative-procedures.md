---
title: "Applications, Decisions and Objections"
description: "How the law format models an Awb procedure: what an article establishes, the hooks on an application, the stages of a decision, an objection that takes a decision again, and the appeal to the court."
---

A specific law says that someone may apply for something. The procedure around that application comes from the Algemene wet bestuursrecht (Awb), from what the application must contain up to the objection against the decision. The rulework of the specific law does not have to name the Awb. The Awb articles attach themselves to every application through hooks.

[RFC-045](/rfcs/rfc-045) gives the design and its reasons. [Chronolexography](/concepts/chronolexography) shows how a cell, the organization that keeps a chronicle of its legal facts, records the procedure.

The Awb is in the corpus in full, as harvested, in `corpus/regulation/nl/wet/algemene_wet_bestuursrecht`, from its state of 1 April 2002 on. A decision dated earlier finds no procedure in force ([Temporal Validity and Dates](/concepts/temporal-and-dates#declarations-follow-the-version-in-force)).

## What an article establishes

An article that establishes an application and decides on it lists both under `produces`:

```yaml
produces:
  - type: AANVRAAG
    requests: wet_voorbeeld#3          # the decision this application asks for
    parameters: [bsn_aanvrager, gevraagde_datum]
  - type: BESCHIKKING
    outputs: [vergunning_verleend]
    derived: [vergunning_geldig_tot]
```

- The application lists what it contains and names the decision it asks for (Awb 4:2 lid 1 onder c).
- The decision lists its `outputs`. `derived` holds values that follow from the decision but are not part of it, such as the end date of a permit.
- [Law Format](/concepts/law-format#what-the-article-produces) gives the rules for the list. An article that produces only one thing keeps the single-object form.

## The Awb hooks onto every application

```yaml
# Awb 4:2
hooks:
  - hook_point: pre_actions
    applies_to:
      submission: AANVRAAG
```

- Every application gets the requirements of Awb 4:2 (name, address, date, signature) and the decision period of Awb 4:13.
- `established_by` limits a hook to the application of one article.
- Awb 4:13 marks the day of receipt as the moment the period counts from (`produces.moment`).

[Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution) covers hooks in general.

## Stages

A procedure has stages ([RFC-008](/rfcs/rfc-008)). When the engine runs an article at one stage, it computes only that stage:

| Stage | What runs |
|---|---|
| AANVRAAG, BEZWAAR, BEROEP | The hooks on that kind of submission: Awb 4:2 and 4:13 on an application, 6:5 and 6:9 on an objection and an appeal, and 7:10 on an objection. The decision computes no output yet |
| BESLUIT | The decision, with Awb 3:46 and 6:7, and Awb 3:41, which gives the day the decision is made known |
| BEKENDMAKING | The decision is made known on that day and the period for objection or appeal starts: 3:45, 3:47 and 10:10 say what the announcement states, and on a decision on an objection 6:23 and 7:12 too. 3:45 and 6:23 fetch the end of the period from 6:8 |
| UITSPRAAK, TOEZENDING | In the procedure `beroep`: the judgment on an appeal, and sending a copy of it to the parties (Awb 8:79) |

Without a procedure, as in a scenario or the editor, every hook fires at once.

### The day a decision is made known

Awb 3:41 says how a decision is made known (by sending or handing it to those concerned), not on which day. The day is the executor's: an open term of 3:41 (`dag_van_bekendmaking`), which the executor's policy fills for the decisions of its own articles, each named as the `host` of the filling ([RFC-058](/rfcs/rfc-058)). The Wilgendaal policy says a decision is made known on the day it is taken:

```yaml
# beleid_bekendmaking_gemeente_wilgendaal, article 1
implements:
  - law: algemene_wet_bestuursrecht
    article: '3:41'
    open_term: dag_van_bekendmaking
    host: {law: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw, article: '49'}
execution:
  parameters: [{name: besluit_datum, type: date, required: false}]
  output: [{name: dag_van_bekendmaking, type: date}]
  actions: [{output: dag_van_bekendmaking, value: $besluit_datum}]
```

The hook on 3:41 fires at stage `BESLUIT` and gives `bekendmaking_datum`. The cell runs stage `BEKENDMAKING` with that date: a date a later stage requires comes from what an earlier stage gave by that name. Without such a policy the term has no value and the cell refuses the decision; it does not pick the day itself. A version without the hook, such as the Awb of 2002 or of 2021 in `corpus/regulation`, still leaves the day to the cell.

Which way the authority sends the decision is no term of 3:41. The first paragraph settles the manner itself ("door toezending of uitreiking") and names no channel, so paper or a portal is a choice of the policy. The same policies give it as an output of their own, `wijze_van_toezending`, from a hook that fires after the decisions they cover. They send on paper: Awb 2:8 allows electronic sending only to someone who made known explicitly that they can be reached that way, and the application does not record that fact. Article 2:8 is executable and has its own scenarios.

### What the announcement states

Every output of a hook at stage `BEKENDMAKING` is something the announcement of a *beschikking* states. Awb 3:45 gives the remedy that is open (`rechtsmiddel`), by whom (`rechtsmiddel_door`), with which body (`rechtsmiddel_bij`), and the last day of the period (`termijn_einddatum`), which it takes from 6:8 with `source`. The hook reads the decision it fires on and asks Awb 7:1 whether objection comes first. If it does not, the remedy, by whom and with which body are `null`. Whether appeal is open follows from 8:1 with the exceptions in 8:4 and 8:5, which are not modeled.

3:47 gives the article the decision was taken on (`wettelijk_voorschrift`). 10:10 gives on whose behalf a decision under mandate is taken (`namens_bestuursorgaan`), an open term a mandate decision fills.

On a decision on an objection (`basis: algemene_wet_bestuursrecht#7:11`), 7:12 adds the ground for not hearing the objector (7:3), and 6:23 gives the last day of the period for appeal under the same names as 3:45. Like 3:45 on that decision, 6:23 states no appeal. Both hooks give the same values under the same names; if they ever differed, the run would fail, because neither has priority.

The statement of reasons that 3:47 and 7:12 require is a duty, not an output: the template of every decision shows the chain of the decision in its place.

A hook gets the decision it fires on only when the caller says which submission it was taken on (`Call::taken_on`, see [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution)). The cell says so for every decision it records, so the hooks of 3:45 and 3:47 read the decision.

Awb 6:8 is no hook in the Awb of 2026. The hooks index spans the versions of a regelwerk, so on a date the Awb of 2021 is in force, its 6:8 still fires as a hook.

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
produces:
  - type: BEZWAAR
    requests: algemene_wet_bestuursrecht#7:11
    parameters: [bestreden_besluit]
  - type: BESCHIKKING
    outputs: [bezwaar_ontvankelijk, heroverweging_geeft_aanleiding,
              bestreden_besluit_herroepen, nieuw_besluit]
input:
  - name: heroverweging
    type: decision
    nullable: true
    source:
      article: $bestreden_besluit
```

This call runs on the day of the decision on the objection. It uses the fields and findings of the contested decision, plus any new findings of the authority. [Cross-Law References](/concepts/cross-law-references#calling-the-decision-of-an-article) describes the decision value.

The authority judges two questions of admissibility case by case, as open terms of 7:11 with `decided_per_case_by`. Is the objector an interested party (Awb 7:1 lid 1 with 8:1 and 1:2)? And for an objection that came in late, can the objector reasonably not be held at fault (Awb 6:11)? 7:11 tests the period first, then the contested decision, then the interested party, and the engine stops at the first test that fails. The cell still refuses a decision without a required finding of the deciding article, also one the engine would not reach. So the authority gives both findings on every objection, and the one under 6:11 only counts when the objection is late.

| Situation | Result |
|---|---|
| Late (Awb 6:9), and the authority finds the objector at fault | Not admissible; no reconsideration |
| Late, but the authority finds the objector not at fault (Awb 6:11) | Admissible as far as the period goes |
| Against a decision on objection (Awb 7:1 lid 1 onder a) | Not admissible. The engine sees this because the contested decision's `taken_on` is 7:11 |
| The authority finds the objector no interested party (Awb 7:1 lid 1 with 8:1) | Not admissible; no reconsideration |
| Admissible, and the outputs are the same | Unfounded; the decision stands |
| Admissible, and an output differs | The decision is revoked; `nieuw_besluit` holds the new decision, which is part of the decision on the objection and has no record of its own |

Only `outputs` count. A `derived` end date that shifts because the day is later does not make the objection founded.

In the Awb in `corpus/regulation`, 7:11 declares the effect `revokes: bestreden_besluit` when `bestreden_besluit_herroepen` is true. A reduction that plays the chronicle then no longer counts the contested decision ([Which records count](/concepts/chronolexography#which-records-count)).

## Appeal

Against the decision on the objection, an interested party (*belanghebbende*) can go to court (Awb 8:1). Awb 8:70 establishes the appeal and decides on it, as 7:11 does for the objection.

The judgment has the kind `UITSPRAAK`. A court is not an administrative body (Awb 1:1 lid 2 onder c), so what it decides is not a *besluit*. The appeal follows a procedure of its own, `beroep`, with the stages BEROEP, UITSPRAAK and TOEZENDING.

```yaml
# Awb 8:70
produces:
  - type: BEROEP
    requests: algemene_wet_bestuursrecht#8:70
    parameters: [bestreden_besluit]
  - type: UITSPRAAK
    outputs: [beroep_ontvankelijk, beroep_gegrond, uitspraak_strekt_tot,
              geschonden_geoordeelde_rechtsregel, bestreden_besluit_vernietigd,
              rechtsgevolgen_vernietigd, opdracht_nieuw_besluit,
              termijn_nieuw_besluit_einddatum]
```

- Awb 6:5 and 6:9 hook onto the appeal just as onto the objection. Their text speaks of the "bezwaar- of beroepschrift", and their output names follow that text: `termijn_einddatum`, `bezwaar_of_beroepschrift_tijdig_ingediend`. On a decision on objection, `termijn_einddatum` is the last day for lodging the appeal.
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

A party records the receipt of the copy of the judgment (8:79) as a fact (`Cell::record_receipt`). In the Awb of 2021 and of 2026 in `corpus/regulation` that fact revokes the decision it refers to when the court annulled it with its legal effects (`rechtsgevolgen_vernietigd`). A judgment that keeps the legal effects revokes nothing. When the court decides the case itself, the copy holds the decision in its place (`uitspraak_in_de_plaats`) as an `object`, not a `decision`: the receiving cell reads it and does not take it anew.

A provisional measure of the voorzieningenrechter lapses as soon as the objection, or the appeal against the decision on it, is withdrawn (8:85 lid 2 onder b). The PoC records the withdrawal as a fact of 6:21 that refers to the objection or to the decision on it, so a reduction finds it beside the decision. Under a, where the period for appeal passes unused, the measure does not lapse yet in the PoC ([open questions](/concepts/chronolexography/open-questions)).

[RFC-053](/rfcs/rfc-053) gives the design. The PoC plays these cases on the Awb in `corpus/regulation`, in `packages/poc-chronolexografie/corpus/regulation/nl/wet/algemene_wet_bestuursrecht/scenarios/beroep.feature`.

## Open questions

A question is listed only when a choice is still to be made, when it needs investigation first, or when it needs a large refactor or a breaking change to the schema. [Open Questions in Chronolexography](/concepts/chronolexography/open-questions) gives the rule.

| Question | Why open |
|---|---|
| Stages are an Awb detail built into the format. The schema calls `procedure` Awb-defined, and the `stage` of a hook defaults to `BESLUIT`. The engine uses `BESLUIT` and the submission kinds (`AANVRAAG`, `BEZWAAR`, `BEROEP`) as stages. The cell runs two pairs of stages by name: `BESLUIT` and `BEKENDMAKING`, or `UITSPRAAK` and `TOEZENDING` ([RFC-053](/rfcs/rfc-053)). Should stages stay, as a free field whose values come from the law that defines the procedure? A run without a stage, such as a scenario, counts as `BESLUIT`. A procedure without that stage, such as `beroep` (UITSPRAAK, TOEZENDING), then fires no stage hooks. No such hooks exist yet. | Choice; breaking schema change |
| `decision_type` is fixed per article, while one article can both grant and refuse. The value says nothing about the outcome, and no hook in the corpus filters on it. [RFC-022](/rfcs/rfc-022) proposes an open vocabulary. Should the field go, be derived from the outcome, or stay as a free field? | Choice; breaking schema change |
| Awb 8:72 lid 4 says the court "kan" (may) order a new decision. The model always orders one when the court annuls, does not keep the legal effects and does not decide the case itself. It does not model the court's instructions. Should the order be a finding of the court instead? | Choice |
| The court can decide the case itself and grant a parking card. The municipality's reduction then counts that card as an earlier card. But the reduction is silent on whether the card is still valid, so the college judges that. The row of the decision the court set in place holds `kaart_geldig_tot` as null, because only the college derives that date when it decides. Should the court's decision value carry the derived data too? | Choice |
| An appeal against the judgment (*hoger beroep*, Awb 8:104 and 8:105) is recorded as text only. How the judgment of a higher court would reach the cells of the lower court and the administrative body is not designed yet. | Investigation |
| Which article 7:11 calls is known only at run time. So the dependency graph, the editor and the type checker do not see that link. | Large refactor |
| Of the motivation requirements in Awb 3:46 to 3:50, 3:46 is modeled as a flag that the decision needs a motivation, and 3:47 as a hook that gives the statutory basis when the decision is made known ([What the announcement states](#what-the-announcement-states)). That the motivation itself is stated is a duty without an output. These are not modeled: 3:48 (when the motivation may be omitted), 3:49 and 3:50 (referring to an advice and departing from one). The engine already knows much of a motivation: the legal basis, who filled each open term, and the trace. Should that go into the decision record? The answer bears on the Awb 4:84 question in [Open Questions in Chronolexography](/concepts/chronolexography/open-questions), because a departure from policy must be motivated. | Choice |
| Each substantive article establishes its own application (`produces: AANVRAAG`). Awb 4:1 says that an application for a *beschikking* goes to the competent body. So 4:1 could establish every such application once, and the substantive article would only say what is decided. The Awb would then say in one place what an application is. Awb 4:5 (not processing an incomplete application) would hook onto that one article. | Choice; breaking schema change |

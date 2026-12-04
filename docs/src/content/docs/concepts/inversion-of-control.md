---
title: "Inversion of Control"
description: "How a law leaves a value to another regulation, by delegation or co-government, and how that regulation declares that it fills it."
---

A *wet* (formal law) often leaves specifics to someone else. The Healthcare Allowance Act delegates setting the standard premium to the minister, whose ministerial regulation sits below the act. The Participation Act leaves the reduction of social assistance to municipal ordinances, but that is co-government (*medebewind*): the act calls on the municipality to execute it through its own ordinance. The municipality is not administratively subordinate to the state, but its ordinance is still bound by the act and yields to it (Gemeentewet art. 121-122).

In RegelRecht, both relationships are modeled through the same two constructs: the law declares an **open term** (a value it needs but does not define), and the regulation that fills it declares that it **implements** that term.

## The legal pattern

A Dutch ministerial regulation typically opens with a preamble: *"Gelet op artikel 4 van de Wet op de zorgtoeslag"* ("In consideration of article 4 of the Healthcare Allowance Act"). The preamble records which article the regulation rests on; the power itself comes from that article of the law, not from the preamble. Consolidated texts on wetten.overheid.nl show only the preamble of the original regulation, so a later amendment on a new basis does not show there.

RegelRecht mirrors the direction. The law does not need to know which regulation fills its open term. The implementing regulation registers itself.

## How it works

### The law declares an open term

```yaml
# Zorgtoeslagwet, article 4
machine_readable:
  open_terms:
    - id: standaardpremie
      type: amount
      required: true
      delegated_to: minister
      delegation_type: MINISTERIELE_REGELING
      legal_basis: artikel 4 Wet op de zorgtoeslag
      default:
        actions:
          - output: standaardpremie
            value: 211200
```

This says: "I need a value called `standaardpremie`. The minister should set it via a ministerial regulation. If nobody has set it, use 211200 (EUR 2,112.00)."

Two optional fields say more about who fills the term, and both are properties of the law rather than of the corpus:

- **`expected_source`** names the regulation the article itself points at, such as `Regeling zorgverzekering`, with a BWB id when the text carries one. Whether that regulation is currently in the corpus is a separate question, because that changes without the law changing.
- **`decided_per_case_by`** marks a norm that an authority fills in the individual case while no general specification exists. Its text says in words who that authority is, and which article makes it competent. That judgement needs a motivation under Awb 3:46. It forms part of the *besluit* rather than a ground for it, and that separates a discretionary power from a value that is merely missing. The engine does not read the authority from those words: the term's own `competent_authority` names it, or else it is the authority that carries out the article ([Competent Authority](/concepts/competent-authority#who-gives-a-finding)).

### The implementing regulation fills it

```yaml
# Regeling standaardpremie, article 1
# regulatory_layer: MINISTERIELE_REGELING
# valid_from: 2025-01-01
machine_readable:
  implements:
    - law: wet_op_de_zorgtoeslag
      article: '4'
      open_term: standaardpremie
      gelet_op: Gelet op artikel 4 van de Wet op de zorgtoeslag
  execution:
    output:
      - name: standaardpremie
        type: amount
        type_spec:
          unit: eurocent
    actions:
      - output: standaardpremie
        value: 211200
```

The `gelet_op` field matches the real legal preamble text. The `implements` block tells the engine: "I fill in the `standaardpremie` open term from Zorgtoeslagwet article 4."

### The engine connects them at load time

When the engine loads all ruleworks, it builds an index of all `implements` declarations. When it encounters an `open_term` during execution, it looks up the index, finds the implementing regulation, and executes it to get the value.

## Municipal ordinances (co-government)

The Participation Act leaves the reduction of social assistance to municipal ordinances, in co-government. The schema records this with `delegated_to` and `delegation_type`, the same fields it uses for delegation, although legally it is not delegation. Each municipality can set different reduction percentages. The engine uses `gemeente_code` in the execution parameters to select the right municipal ordinance.

### The national law declares open terms with defaults

```yaml
# Participatiewet, article 8
machine_readable:
  open_terms:
    - id: verlaging_percentage
      type: number
      required: true
      delegated_to: gemeenteraad
      delegation_type: GEMEENTELIJKE_VERORDENING
      legal_basis: artikel 8 lid 1 onderdeel a Participatiewet
      default:
        actions:
          - output: verlaging_percentage
            value: 0
```

The default of 0 follows the legal logic: article 18(2) says "reduces in accordance with the ordinance." No ordinance means no reduction.

### A municipality implements the open term

```yaml
# Afstemmingsverordening Participatiewet Diemen, article 9
# regulatory_layer: GEMEENTELIJKE_VERORDENING
# gemeente_code: GM0384
machine_readable:
  implements:
    - law: participatiewet
      article: '8'
      open_term: verlaging_percentage
      gelet_op: Gelet op artikel 8, eerste lid, onderdeel a van de Participatiewet
```

When executing for a person in Diemen (parameters include `gemeente_code: GM0384`), the engine uses Diemen's percentages. For a municipality without an ordinance, the Participation Act's default applies.

The scope selects among other regulations, with two exceptions. First, an ordinance can fill an open term of one of its own articles. A hardship clause that sets aside a refusal in the same ordinance does this. Such an article fills the term whatever the scope, because the ordinance that declares the term is already the one being applied.

Second, a regulation with the same scope fields as the declaring one, set to the same values, fills its terms whatever the scope as well. Further rules that the college lays down under an ordinance of its own municipality are the case in point. Two national regulations do not count as sharing a territory; for them the scope plays no part anyway.

## An implementation that reads the law it fills in

An implementation can state its value in terms of the law it fills in. A ministerial regulation indexing an amount is the common case: *"het in artikel 4 genoemde bedrag wordt met ingang van 1 januari verhoogd met 3,2 procent"*, where the law leaves the amount open with a `default`. The implementing article then reads an output of that law, which depends on the very term it fills. That read is the law without this filling: the next implementation, or the `default` when there is none. The filling then applies once, whether the law or the implementing regulation is asked.

## Policy that fills an open term with a cell's answer

A cell's reduction ([RFC-048](/rfcs/rfc-048)) reads the cell's own decisions back and gives a named answer. It sits with the cell, in `cells/<cell>/reductions/` of the corpus. It is no regulation and fills no open term; policy of the authority that decides does that: an article fills the term with `implements` and takes the answer as an input (`source.reduction`, schema v0.8.9). Art. 13a of the Leerplichtwet 1969 leaves `verlof_al_verleend_in_schooljaar` to the head per case (`decided_per_case_by`), and the head's policy binds it:

```yaml
# fictief_beleid_vakantieverlof_obs_de_klimop, article 2
# regulatory_layer: UITVOERINGSBELEID
machine_readable:
  implements:
    - law: leerplichtwet_1969
      article: 13a
      open_term: verlof_al_verleend_in_schooljaar
  execution:
    input:
      - name: antwoord_verlof_al_verleend
        nullable: true
        source:
          reduction: verlof_al_verleend_in_schooljaar
          parameters: {bsn_jongere: $bsn_jongere, eerste_verlofdag: $eerste_verlofdag}
```

The engine does not run the reduction. A caller can pass an answerer with the execution (`OpenTermAnswerer`, in a `Call`), and the engine asks it for the answer wherever the binding runs, at any depth. That includes an article called anew, as Awb 7:11 does on an objection. During a decision the cell is that answerer: it runs the reduction its catalogue names with the parameters the binding passes, and returns the value with where it came from. The engine records that provenance under `open_terms` (`filled_by: {answer: ...}`, with the binding's article) and as one node per answer in the trace. Each answer an input asked for and did not get is listed under `unanswered`, beside the answers that were given. When the execution traces, the request says so (`AnswerRequest::trace`), the cell returns the run of the reduction with its answer (`Answer::trace`), and the engine hangs that run under the node of the answer. The cell can also explain one answer on its own (`Cell::explain_answer`). A `REDUCTIE` is never in the engine's implements index, so loading one changes nothing by itself.

A binding fills the term like any other implementation: the term gets the binding's value. That is also true when the value is null, unless the term has a `default`; then the default applies ([RFC-036](/rfcs/rfc-036)). A finding is the authority's own judgement on the term in a single case. It never replaces the value of a policy, not even on a term that the law leaves to the authority per case. If a caller gives a finding for such a term, the engine refuses the execution, even when the case never reads the term. If the policy wants the authority to judge a case that the cell does not answer, it declares an open term of its own with `decided_per_case_by`, and uses that term when the answer is null ([RFC-048](/rfcs/rfc-048) §2). Outside a cell nobody gives answers, so a scenario gives the finding on the policy's own term.

## An open term on an article that fires as a hook

An article that fires as a [hook](./hooks-and-reactive-execution) can declare an open term as well. Awb 4:13 has this shape: a hook on every application (*aanvraag*) that leaves the decision period to the special law, with eight weeks as the default.

A filling of such a term can name the article the hook fires on, its `host`: the article that establishes the application or gives the decision. It then applies only while the hook fires on that article, and it receives the parameters it declares from that article's scope. So it can read case data the hook never sees, such as the subsidy year of a subsidy grant. Two articles of one law that fire the same hook can each have their own filling. Any regulation the term's `delegation_type` admits may name a host, a policy rule included.

```yaml
implements:
  - law: algemene_wet_voorbeeld
    article: '4:13'
    open_term: wettelijke_beslistermijn
    host:
      law: subsidiewet_voorbeeld
      article: '1'
```

A filling without a host fills the term wherever the article runs, under every hook and outside one, with the parameters of the hook article itself. A parameter only the host has is not there: a required one makes the implementation fail, and an optional one is unknown. It never quietly gets the host's value.

The article that fills the term often has outputs of its own. The decision article of a subsidy law, for instance, decides on the grant, computes the amount and sets its own decision period. When the article fills the term, under a hook or anywhere else, the engine computes only that output and what it reads. Of the `post_actions` hooks on the filling article, only those that produce the term fire, and what they read is computed with it. The others fire where the article runs as a decision. Every `pre_actions` hook on it still fires, because the actions may read what it produces.

A `host` that names the wrong article does not fail: the filling never applies and the default does. Where the law of the host and the law of the hook article are loaded, `just validate` and the loader's log warn about that. They warn when the law has no article with that number, or when the hook never fires on that article. They also warn when the filling asks for a required parameter the host does not hand the hook: not a parameter, input or open term of the host article, nor, for a hook that fires only after the actions, an output of that article or of a `pre_actions` hook on it. A host in a law that is not loaded gives no warning, since it may come from another corpus.

Under a hook, a filling that names the host goes before one that names none; within each group the [conflict rules](#conflict-resolution) apply. While the hook runs, a hook that reads another hook's output on the same decision gets that decision's fillings too. [RFC-058](/rfcs/rfc-058) has the reasoning and a worked example.

## Conflict resolution

When multiple regulations implement the same open term, the engine resolves conflicts using two rules from legal theory:

1. **Lex superior** (higher regulatory layer wins): a *wet* takes precedence over a *ministeriële regeling*, and an ordinance yields to the act it executes
2. **Lex posterior** (newer wins): between two regulations at the same level, the one with the later `valid_from` date takes precedence

Temporal filtering ensures the right version applies: only regulations where `valid_from <= calculation_date` are considered.

## Comparison with cross-law references

Cross-law references and IoC both let laws use values from other laws, but they serve different purposes:

| | Cross-law reference | Inversion of Control |
|---|---|---|
| Who knows whom? | The referencing law names the target law | The law does not know which regulation fills its open term |
| Direction | Top-down: "give me this value from that law" | Bottom-up: "I fill in this value for that law" |
| Use case | A law needs a specific value from a specific other law | A law leaves a value to whichever regulation fills it, by delegation or in co-government |
| YAML construct | `source: { regulation: ..., output: ... }` | `open_terms` + `implements` |

## Further reading

- [Cross-Law References](./cross-law-references) - the other pattern for inter-law values
- [Hooks and Reactive Execution](./hooks-and-reactive-execution) - yet another pattern: laws that fire automatically
- [Traceability](./traceability) - how an open-term delegation appears in an execution trace
- [RFC-003: Inversion of Control](/rfcs/rfc-003) - the full design specification

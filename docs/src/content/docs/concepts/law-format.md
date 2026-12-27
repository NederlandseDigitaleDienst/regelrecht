---
title: "Law Format"
description: "How a rulework is put together, walked through on one real article of the Wet op de zorgtoeslag."
---

Laws in RegelRecht are stored as YAML files that conform to the [law schema](/reference/schema). Each file holds one regulation as it reads at one point in time: the published text, article by article, and next to an article's text the logic that executes it. The files of one regulation together are its rulework (Dutch: *regelwerk*), and each file is a version of it.

This page explains how such a file is put together and why it looks the way it does, using one real article as the thread. It does not list fields. The [Schema Reference](/reference/schema) does that, generated from the released schema, so what you read there cannot fall behind the contract. Where this page mentions a field, it links to the entry that defines it.

## File organization

A file's place in the corpus says what kind of instrument it is and when its text took effect:

```
corpus/regulation/nl/
├── wet/                              # Formal laws (wetten)
│   ├── wet_op_de_zorgtoeslag/
│   │   └── 2025-01-01.yaml
│   ├── participatiewet/
│   │   └── 2022-03-15.yaml
│   └── burgerlijk_wetboek_boek_5/
│       └── 2024-01-01.yaml
├── ministeriele_regeling/            # Ministerial regulations
│   └── regeling_standaardpremie/
│       ├── 2024-01-01.yaml
│       └── 2025-01-01.yaml
└── gemeentelijke_verordening/        # Municipal ordinances
    ├── amsterdam/
    │   └── apv_erfgrens/
    │       └── 2024-01-01.yaml
    └── diemen/
        └── afstemmingsverordening_participatiewet/
            └── 2015-01-01.yaml
```

The directory name is the law's `$id`, and the file name is the date the version took effect. A law that changes gets a new file beside the old one rather than an edit to it, because a decision taken in 2024 has to be recomputable against the 2024 text. [Temporal Validity and Dates](/concepts/temporal-and-dates#which-version-is-in-force) explains how the engine picks the version in force on a given date.

## A worked example

The walkthrough follows article 3 of the Wet op de zorgtoeslag, from `corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml`. The article is short, yet it needs a value from another law before it can decide anything, which is where most of the format's machinery comes from. In plain terms, nobody is entitled to zorgtoeslag if their assets at the start of the year exceed € 141.896, or € 179.429 for someone with a partner.

### The header

A file opens with the metadata that identifies the regulation:

```yaml
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-vX.Y.Z/schema/vX.Y.Z/schema.json
$id: wet_op_de_zorgtoeslag
regulatory_layer: WET
publication_date: '2024-12-20'
valid_from: '2025-01-01'
bwb_id: BWBR0018451
url: https://wetten.overheid.nl/BWBR0018451/2025-01-01
name: '#wet_naam'
competent_authority: '#bevoegd_gezag'
```

`$schema` pins the schema version the file was written against, by an immutable git tag, so the rules a file was checked under can never change beneath it. The current version and the URL to copy are on the [Schema Reference](/reference/schema#current-version).

`$id` is the name other laws use to refer to this one. The schema does not require it, and a file without one still loads and runs, but nothing can then point at it. In the corpus every file carries one, equal to its directory name.

`regulatory_layer` decides more than it seems to. It fixes which official identifier the file must carry (a `bwb_id` for a national law, a `gemeente_code` for a municipal ordinance), and it ranks regulations when several of them fill the same delegated term. The rules per layer are in [Identifiers per regulatory layer](/reference/schema#identifiers-per-layer).

`name` and `competent_authority` start with `#`. That is an internal reference: the value is computed by an output of this same law. Article 8 of the Wet op de zorgtoeslag reads "Deze wet wordt aangehaald als: Wet op de zorgtoeslag", so the law's name is itself law text, and the file says where that text is instead of copying it. The schema accepts the same form for `valid_from`, for a law whose commencement is fixed elsewhere, but the engine does not resolve it yet. The loader accepts such a file; version selection then reports that whether the law was in force on the date cannot be determined, and when two regulations on the same layer fill one open term, lex posterior refuses to compare a `#` start date (`packages/engine/src/priority.rs`). A law that has to run needs a concrete date in `valid_from`. The full list of top-level keys, and which are required, is in [The rulework](/reference/schema#law-file). `competent_authority` is not among them: the schema declares it per `machine_readable` section, where it also accepts the `#` form, and at the top of a file it is tolerated but not checked. The article is the right place for it: a law grants authority article by article, not in its preamble or its title.

### Articles

Each entry under `articles` mirrors one article of the published law. It carries the article's `number`, its `text` verbatim, and the `url` of that article on wetten.overheid.nl. The text is not a paraphrase: it is what the logic below it will be checked against, by people and by [reverse validation](/concepts/validation-methodology).

An article may have a `machine_readable` section. Most do not. Article 6 of this law obliges the minister to send parliament a report every four years, which decides nothing about any citizen, and it is carried as text only. [Articles](/reference/schema#articles) in the reference lists the fields.

Article 3 does have one:

```yaml
- number: '3'
  text: >-
    1. In afwijking van artikel 7, derde lid, van de Algemene wet inkomensafhankelijke
    regelingen, bestaat geen aanspraak op een zorgtoeslag indien de rendementsgrondslag
    [...] meer bedraagt dan € 141.896 of, indien de verzekerde het gehele berekeningsjaar
    dezelfde partner heeft, de gezamenlijke rendementsgrondslag [...] meer bedraagt dan
    € 179.429. [...]
  url: https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel3
  machine_readable:
    definitions:
      vermogensgrens_verzekerde:
        value: 14189600
        type: amount
        type_spec:
          unit: eurocent
      vermogensgrens_gezamenlijk:
        value: 17942900
        type: amount
        type_spec:
          unit: eurocent
    execution:
      produces:
        legal_character: TOETS
        decision_type: GOEDKEURING
      parameters:
        - name: bsn
          type: string
          required: true
      input:
        - name: vermogen
          type: amount
          source:
            regulation: wet_inkomstenbelasting_2001
            output: rendementsgrondslag
            parameters:
              bsn: $bsn
          type_spec:
            unit: eurocent
        - name: heeft_toeslagpartner
          type: boolean
          source:
            regulation: algemene_wet_inkomensafhankelijke_regelingen
            output: heeft_toeslagpartner
            parameters:
              bsn: $bsn
        - name: bsn_toeslagpartner
          type: string
          nullable: true
          source:
            regulation: algemene_wet_inkomensafhankelijke_regelingen
            output: bsn_toeslagpartner
            parameters:
              bsn: $bsn
        - name: vermogen_toeslagpartner
          type: amount
          nullable: true
          source:
            regulation: wet_inkomstenbelasting_2001
            output: rendementsgrondslag
            parameters:
              bsn: $bsn_toeslagpartner
          type_spec:
            unit: eurocent
        - name: heeft_gehele_berekeningsjaar_dezelfde_partner
          type: boolean
          source: {}
      output:
        - name: vermogen_onder_grens
          type: boolean
      actions:
        - output: vermogen_onder_grens
          value:
            operation: AND
            conditions:
              - operation: LESS_THAN_OR_EQUAL
                subject: $vermogen
                value: $vermogensgrens_verzekerde
              - operation: IF
                cases:
                  - when:
                      operation: AND
                      conditions:
                        - operation: EQUALS
                          subject: $heeft_toeslagpartner
                          value: true
                        - operation: EQUALS
                          subject: $heeft_gehele_berekeningsjaar_dezelfde_partner
                          value: true
                        - operation: NOT
                          value:
                            operation: EQUALS
                            subject: $vermogen_toeslagpartner
                            value: null
                    then:
                      operation: LESS_THAN_OR_EQUAL
                      subject:
                        operation: ADD
                        values:
                          - $vermogen
                          - $vermogen_toeslagpartner
                      value: $vermogensgrens_gezamenlijk
                default: true
```

The rulework in the corpus also puts a `legal_basis` on the action, quoting the lid it carries out ([RFC-039](/rfcs/rfc-039)); it is left out here. The sections below take this apart in reading order. Everything the section can hold is listed under [The machine_readable section](/reference/schema#machine-readable).

### Definitions

`definitions` holds the constants the article states outright: here the two asset limits. The article names them in euros; the file stores them in eurocent, like every other amount in this law, and says so with a unit. The bare form, `vermogensgrens_verzekerde: 14189600`, is valid too, but it leaves the value without a unit, and an execution trace then reports it as a plain number.

A definition belongs to the article whose text states it. If a limit changes by ministerial regulation next year, the change lands in that article's new version and nowhere else.

### Parameters, inputs and outputs

The `execution` block separates three kinds of value by where they come from.

A **parameter** is what the caller supplies: here the `bsn` of the person the question is about. An **input** is a value the article needs but does not decide. Article 3 needs the person's assets, which the Wet inkomstenbelasting 2001 defines as the rendementsgrondslag, so the input names that law and output under `source` and passes the `bsn` along. The engine runs the other law and uses its answer; [Cross-Law References](/concepts/cross-law-references) covers how. An input with `source: {}` comes from outside the corpus altogether, from a register or the person themselves.

The partner takes three more inputs. Who the partner is follows from article 3 of the Awir, which yields the partner's `bsn` or `null` when there is none. The partner's rendementsgrondslag comes from the same provision of the Wet inkomstenbelasting 2001 as the applicant's, called with that `bsn`. Without a partner the `bsn` is `null`, the engine does not run the other law, and `vermogen_toeslagpartner` is `null` as well. Both inputs say so with `nullable: true`, and the action tests for the absence before it adds anything ([RFC-036](/rfcs/rfc-036)). That test has a cost. A partner who is registered as a partner but without a `bsn` passes it as if there were no partner, and the applicant is then tested on their own assets alone; the type checker requires the test, and a law has no way to fail on data it knows to be wrong ([issue #1563](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/1563)). The third input, whether the applicant had the same partner for the whole berekeningsjaar, is a fact about the year that no law in the corpus establishes, so it has `source: {}`.

A parameter or an input declares a `type`, and the engine holds every value against it when the value enters: a parameter when the article is called, an input when it is first read ([RFC-055](/rfcs/rfc-055)). A string does not pass for a `number`, and a decimal does not pass for a `string`; the error names the field and the law. Two values change form on the way in. A string in the form `YYYY-MM-DD` that enters a field declared `date` becomes a date there, and one that is no calendar day is an error. An integer or a date that enters a field declared `string` becomes its text, so a BSN written without quotes by whatever produced the data is still the code it denotes. A finding for an open term and a value set into the state of a projection enter in the same way. An absent value is not a type: whether it may enter is what `nullable` says.

What the law computes is held to its own declarations. An output has the type it declares, and so has an override that replaces it and an implementation or a default that fills an open term. There only a text in the form `YYYY-MM-DD` and `$referencedate` become a date: an integer in an output declared `string` is an error, because the law that computes it can declare the field as it is.

An **output** is what the article decides and offers to others. Its `name` is public: another law that needs this answer asks for `vermogen_onder_grens` by name, which makes renaming an output a change other laws can see. The reference lists the fields each kind carries under [Fields](/reference/schema#fields).

Values are referred to as `$name`, whether they are parameters, inputs, outputs or definitions. Dot notation reads a property, as in `$referencedate.iso`. A string that starts with `$` is always a reference, never a literal. The `#` form from the header is not: inside an operation, `'#wet_naam'` is the literal text `#wet_naam`.

### Operations

An action computes one output. The logic is a tree of operations, and article 3 follows the sentence of the law. Lid 1 names two grounds joined by "of": the applicant's own assets exceed the first limit, or, for someone with the same partner all year, the joint assets exceed the second. The test passes when neither ground holds, so the action is an `AND` of the first comparison and a conditional that applies the second only to a partner of the whole year. Dienst Toeslagen applies only the joint limit to a couple; the two readings differ when the applicant's own assets are above the first limit and the joint assets below the second. The model follows the letter, and a scenario in the corpus fixes that choice so it can be revisited on purpose.

The schema defines 30 operations: arithmetic, comparison, logic, a conditional, rounding, collections and dates. Each one, with the operands it takes, is in [Operations](/reference/schema#operations) in the reference. They share one shape ([RFC-004](/rfcs/rfc-004)): the operation names what happens, and named operands say what it happens to, so `subject` and `value` in a comparison read in the order the law states them.

Each operation accepts a closed list of operand types ([RFC-055](/rfcs/rfc-055)). Numbers add, strings and arrays join, and a number and a string do not: `ADD is not defined for (number, string)`. `AND`, `OR`, `NOT`, the condition of an `IF` and a `FOREACH` filter take a boolean, so a count is not a verdict and `0` is not `false`. `EQUALS` compares two values of one type, or tests for an absence with `null`; a number against a string is an error, where it used to be a quiet `false`. An ordering takes two numbers or two dates, and a date makes a date of a string in the form `YYYY-MM-DD` beside it. `IN` compares as `EQUALS` does and takes its list as `values` or as `value`, never both; a `value` that is no list is an error. A path such as `$a.b` leads through records only. The list is one table in `packages/engine/src/signatures.rs`, and the engine holds the operands of every operation against it when it executes them. [Operation Signatures](/reference/operation-signatures) renders that table: every operation with the operands it accepts and what it returns.

The type check holds the declared types against the same table when a rulework loads, as rule T6; what it does with amounts and units is under [Type Specifications](#type-specifications). It reports operands that fit no row whatever the values turn out to be: `AGE is not defined for (string, date)` for a `date_of_birth` declared `string`. An operand without a declared type, such as a field of a record or a `FOREACH` element, fits every row, so nothing is claimed about it. A string written in the rulework in the form `YYYY-MM-DD` is a date where an operation takes one, and text there that is no day is reported; a field declared `string` stays a string. Such operands refuse the rulework: a string in a `MULTIPLY`, a number as a condition, a date against a string, the operands of `IN` and of the date operations, and `IF` outcomes of two types. So does a string in a field declared `date` that is no day. An `IN` that gives both `value` and `values`, or neither, is refused at load as well, and so is a count of `DATE_ADD` or a part of `DATE` written out with a fraction, such as `months: 1.5`; a count that is computed is held at run time. A definition that holds a list holds elements of one type, with `null` allowed among them: `['1051', 1051]` is refused at the definition, and an `IN` that takes the definition as its `value` holds its subject against that type. The findings RFC-055 added were warnings until the corpora were fixed ([RFC-055](/rfcs/rfc-055#migration)). What stays a warning (rules U2 and P2, below) is printed by `just validate` as `WARN` and logged by the engine, and the rulework still loads; the editor marks the row it is about as a warning ([Errors](/components/frontend#errors)).

The engine also accepts the compat aliases `NOT_EQUALS`, `IS_NULL`, `NOT_NULL` and `NOT_IN`, and `SWITCH` as an alias of `IF`. The schema does not, so a law that uses one parses and then fails `just validate`. Write the positive operation wrapped in `NOT` instead.

The set is short on purpose. An operation earns its place when a real law needs it, not when an engine could plausibly offer it: `ROUND` because a law rounds to whole euros, `DATE_DIFF` because a deadline is measured in days, `FOREACH` because a norm counts medebewoners. What an engine *can* do is close to unbounded, and every operation added on that basis is a promise the schema, the editor, the conformance suite and every other engine have to keep. A law that cannot be expressed is the signal to extend the language; the absence of an operation someone imagined a use for is not. The position paper argues the same point in [section 9.2](/research/rules-as-executed#sec:opset).

### What the article produces

`produces` states what executing the article yields in legal terms; from schema v0.10.0 the field is `acts`, described below. Article 3 is a `TOETS`: it tests a condition, and its outcome feeds the decision article 2 takes. Article 2 declares a `BESCHIKKING`, and that difference matters to the engine. The legal character selects which procedural hooks fire, such as the objection period the Awb attaches to a beschikking, so an article's outcome and the procedure around it both depend on this declaration. [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution#the-acts-annotation) explains the mechanism, and the [glossary](/reference/glossary#legal-character) defines each value.

The Zorgtoeslagwet is on a schema before v0.10.0, where `produces` is one object or, from v0.8.1, a list with one item per thing the article yields, each naming its kind in `type`. From v0.10.0 the field is `acts`: always a list of the acts performed under the article, which have it as their `basis`, each naming its `kind`. Leerplichtwet 1969 art. 13a establishes the application for leave and decides on it:

```yaml
acts:
  - kind: algemene_wet_bestuursrecht#AANVRAAG
    parameters: [bsn_jongere, eerste_verlofdag, laatste_verlofdag]
  - kind: algemene_wet_bestuursrecht#BESLUIT
    legal_character: BESCHIKKING
    variant: $soort_besluit
    outputs: [verlofdagen, verlof_raakt_eerste_twee_lesweken, verlof_verleend, soort_besluit]
```

The application lists the parameters it contains under `parameters`; the decision lists the outputs it yields under `outputs`. The head grants or refuses, so the variant of the decision follows from the case. `$soort_besluit` names a string output, which an `IF` sets to TOEKENNING when `verlof_verleend` holds and to `algemene_wet_bestuursrecht#AFWIJZING` otherwise. The Leerplichtwet declares TOEKENNING itself, so it writes that name short; the kinds and AFWIJZING come from the Awb and are written in full. Which act is the decision follows from the transitions between kinds, and a transition that names the articles of two acts joins them in one procedure ([Applications, Decisions and Objections](/concepts/administrative-procedures#acts-of-one-procedure-in-several-articles)). [Schema v0.10.0](/reference/schema-v0-10-0#acts-in-place-of-produces) lists what changed against `produces`.

#### Derived data

Not every output of a deciding article is part of what it decides. The decision lists those under `derived` (schema v0.8.4). For example, a parking permit for a company, in a fictional municipal ordinance:

```yaml
acts:
  - kind: algemene_wet_bestuursrecht#BESLUIT
    legal_character: BESCHIKKING
    outputs: [bedrijfsparkeervergunning_verleend]       # what the college decides
    derived: [vergunning_geldig_tot, dag_van_verlening] # what follows from it (art. 3)
```

| | `outputs` | `derived` |
|---|---|---|
| Computed when the decision is taken | yes | yes |
| Recorded with the decision | yes | yes |
| Part of the decision value (`$x.outputs`) | yes | no |

The difference matters when a decision is compared with another, as on objection (Awb 7:11). The validity of the permit runs from the day it is granted. If the college takes the decision anew on another day, the end date differs, although the college decides the same thing. Only the outputs count.

Every output of an article belongs to at most one act, under `outputs` or `derived`. A submission without `outputs` yields none; a decision without `outputs` yields every output no other act lists. An output that belongs to no act is not part of the decision; another article reads it through `source.regulation` ([RFC-045](/rfcs/rfc-045)).

#### What the loader checks

- On schema v0.10.0, `acts` and no `produces`; on an earlier version, `produces` and no `acts`.
- On schema v0.10.0, at most one act with the same `kind`, `variant` and `procedure`; on an earlier version, one item per `type`.
- No parameter or output the article does not have, and no output given to two acts.
- On schema v0.10.0, no `requests`, `procedure_id` or `moment`: `procedure` takes the place of `requests`.
- On an earlier version, `requests` within the same law names an article that exists.

What an act is to its procedure follows from the transitions in force, and another rulework may hold those, so the checks on roles wait until the article runs. Whether a rulework loads therefore does not depend on which ruleworks were loaded before it. When the article runs, the engine composes the procedure of each act and refuses:

- A procedure with two starts, or whose transitions form a cycle.
- A transition that leads to a kind no rulework in force declares.
- `derived` on an act that leads on to another, such as an application: only a decision has derived data.
- An effect whose `when` names neither a parameter the act lists nor an output it holds.
- An output that no act yields, when the article concludes with no decision. A forgotten or misspelled output then fails instead of quietly becoming derived data.

## Type Specifications

A field's `type` says what kind of value it is; `type_spec.unit` says what a number that is not money is counted in. Units exist because a law mixes euros, eurocent, fractions, percentages and durations, and adding a number of days to an amount of money is a mistake a type system can catch ([RFC-023](/rfcs/rfc-023)).

A unit is a **label, never a computational constraint**: tagging a value never changes it. In particular, a `percentage` is not silently divided by 100. The division is written where the value is applied, as the operation `PERCENTAGE_OF` (schema v0.9.0), whose name says that it divides. `ratio` and `percentage` are distinct labels for the same dimension, and the corpus keeps both so that a law saying "1,896" and a law saying "30 procent" are each transcribed as written. The available units are listed under [unit](/reference/schema#unit).

The type check uses them when a rulework loads, as rule U1 of [RFC-055](/rfcs/rfc-055#amounts-and-units). Every number is an amount, a number in one unit, or a plain number, and each operation says which of those it combines. Money is `type: amount`, counted in eurocent. Adding an amount to a number of days is a unit mismatch, and so is adding `months` to `days`: `Unit mismatch in ADD: cannot combine months and days`. An amount times a `ratio` is an amount, and an amount divided by an amount is a plain number. A plain number does not pass for money in a sum, so a definition that holds money says so:

```yaml
definitions:
  drempelinkomen:
    value: 3749600
    type: amount
```

A percentage of an amount is `PERCENTAGE_OF`, and multiplying the two is a unit mismatch, so a product written by hand cannot come out a hundred times too large:

```yaml
operation: PERCENTAGE_OF
percentage: $tarief   # 21 for 21 percent
of: $grondslag
```

The result is `percentage × of ÷ 100`, exact, and has the kind of `of`: 21 percent of an amount of 10000 is an amount of 2100. `percentage` takes a number in the unit `percentage` or a plain number. A `ratio` there is refused, because `0.21` would be read as 0.21 percent.

The literal `0` is the exception, as in `MAX [0, $bedrag]`. A comparison does take a plain number beside an amount and reads it as eurocent. A number the type check has no declaration for, such as a field of a record, fits everywhere. What an operation makes of such a number is still one of the kinds its table gives. Days times such a field are in days, or an amount when the field is one, and neither adds to a number of months, so that sum is refused. A parameter declares its unit under `type_spec` as an input does.

The same check holds a value against the output it is assigned to. An amount does not go into an output declared `number`, and an output whose value has a known unit declares that unit: an `AGE` is in `years`, a `DATE_DIFF` in the unit it counts in. An input that reads an output of another article has that output's type and unit. Since schema v0.9.0 an open term and a property of a projection's state may declare `type_spec` too. An output that implements a term in a unit has that unit when it declares one, and a step fills a property in a unit from a source in that unit or in none. Without a unit on the term or the property, units are not compared. The `default` of a term that declares `type_spec` is checked at load as the value of an output is, against the parameters and open terms of its article, which is all a default reads.

A mismatch refuses the rulework: two different units added or compared, a bare number added to an amount, an output without the unit of its value, an amount in a `number` output, and the unit `euro`, which is no longer read. A unit on a field that is no number is refused as well, on every schema version: only a number has a unit, so `unit: days` on a `string` or an `object` is read by nothing. That holds for every declaration that takes a `type_spec`: an input, output, parameter or definition, an open term, a property of a projection's state and an input of one of its steps. An open term and a property of a state take a `type_spec` from schema v0.9.0 only, so a unit on an `amount` is refused there as well. An output that counts something else than its value is measured in takes a plain number: days divided by a number in days are a plain count, which times a number of hours per day is a number of hours. A ratio above `10` written in a rulework is probably a percentage and gets a warning that stays a warning (rule U2). Units are checked at load only. The engine cannot read from a value at run time whether it is an amount or in a unit.

`type_spec` also accepts `precision`, `min` and `max`. A `precision` is held against every value of the field and rounds nothing, as [Rounding and precision](#rounding-and-precision) describes. `min` and `max` are metadata the engine does not enforce.

## Rounding and precision

Rounding is an explicit instruction written where the law gives it. The engine never rounds a value implicitly, not even money, and intermediate values keep full precision ([RFC-024](/rfcs/rfc-024)). Three operations cover the ways Dutch law phrases it:

| Operation | Direction | Dutch |
|-----------|-----------|-------|
| `ROUND` | nearest, half-up (ties away from zero) | *rekenkundig afronden* |
| `CEIL` | up (toward +∞) | *naar boven afronden* |
| `FLOOR` | down (toward −∞) | *naar beneden afronden / afkappen* |

Half-up is the default because the Hoge Raad applies it where a law says "afronden" without a direction. Each takes one `value` and a `precision` in the value's own unit: `0` rounds to whole units, and `-2` rounds an amount in eurocent to whole euros.

```yaml
# Round the result of a SUBTRACT to whole eurocent, half-up
- output: tegemoetkoming
  value:
    operation: ROUND
    precision: 0
    value:
      operation: SUBTRACT
      values:
        - $normbedrag
        - $eigen_bijdrage
```

The operand rules are in [Rounding](/reference/schema#rounding) in the reference.

### A declared precision

`type_spec.precision` is the number of decimals a field holds, in the value's own unit: `0` on an `amount` is whole eurocent. It is a claim the rulework makes, and the engine holds every value against it ([RFC-055](/rfcs/rfc-055#precision)). A number with more decimals is a `PrecisionExceeded`, and is never rounded to fit:

```
output 'toeslag' of wet_toeslag declares precision 0 and received 83.33…
```

The engine refuses the value and the execution ends with that error.

That holds for a parameter and an input where the value enters, and for every output where it is computed, also one that only another action reads or that a hook fills in. A hook's value is held where it lands: under the name of an output of its host as what an action computes for that output is, type and precision, and under the name of an input as a value from a source is, with the same conversions. An input is checked when it is first read. An open term that declares a `precision` holds whatever fills it (an implementation, its default or a finding), and a property of a projection's state holds what a step sets. A field without a `precision` takes any number of decimals, so an output may be one third.

The rulework rounds where the legal text says how. Where the text prescribes no rounding, the field declares no `precision`.

The type check finds the same at load where the expression already shows it, as rule P1, and refuses the rulework. It follows the numbers a rulework writes out, in an operation or a definition, also through an output computed earlier in the article and an input that reads an output of another article. That lookup goes one article deep: what the other article's own inputs take from a third is not followed. A rounding in that earlier output counts for the one that reads it, and an output assigned more than once shows what its last assignment shows.

One excess is one finding, at the first declaration that is too small for what reaches it. An input that declares fewer decimals than the output it reads can have gets the finding itself. A field that declares a `precision` passes on no more decimals than that, so what reads it is not reported a second time. A division can have any number of decimals, and a product with `0.3693` four more than its other factors, unless a `ROUND`, `CEIL` or `FLOOR` comes after it:

```yaml
output:
  - name: toeslag
    type: amount
    type_spec:
      precision: 0
actions:
  # P1: the product can have 4 decimals
  - output: toeslag
    value:
      operation: MULTIPLY
      values:
        - $inkomen
        - 0.3693
```

A field such as `$inkomen` shows nothing about its decimals, so what it holds is checked when the rulework runs. Dividing by a written number whose reciprocal is a finite decimal, one with no prime factor but 2 and 5 such as `100` or `4`, keeps count: `DIVIDE [$centimeters, 100]` can have two decimals and fits `precision: 2`. A product with an unrounded division makes no claim, because twelve twelfths are the whole again. That gap is general: whenever a factor is a division the check cannot count, the product is left to the run-time check, whatever the other factors are.

An output that ends in a division with no rounding after it gets a warning, rule P2, whatever it declares, because the legal text usually prescribes a rounding there. Like U2 it stays a warning. A division by such a written number is left alone.

## Absent and unknown values

A register does not hold a value for everyone, and the engine keeps two cases apart ([RFC-036](/rfcs/rfc-036)).

An **absent** value, `null`, is a fact: the register says there is none (no partner, no rent). A field may hold it only when its declaration says `nullable: true`. A law tests it with `EQUALS … null` and may branch on it, but calculating, ordering or deciding on it is an error, because a legal text never treats "geen" as an amount or a verdict without saying so. `just validate` checks this before the law runs ([RFC-037](/rfcs/rfc-037)): a `null` test on a non-nullable field, a `null` reaching a sum without an absence test, or an `IF` without `default` on a non-nullable output is refused.

An **unknown** value is a fact nobody has yet: a `source: {}` input no data source could supply, or an optional parameter the caller did not pass. A law cannot write an unknown. It propagates through every operation (a definite `false` still decides an `AND`, a definite `true` an `OR`) and reaches the output carrying the names of the missing facts, so a portal can ask for them.

In a scenario's data table an empty cell is unknown and the word `null` is absence; the assertions read `is absent` and `is unknown`. This is the reverse of SQL, where `null` stands for the unknown. The RFC explains why the literal was kept for absence.

## Between laws

Article 3 reads from other laws through `source`. The other direction exists as well: a law can leave a value open for another regulation to fill. Article 4 of the same law does that with the standaardpremie, which the minister sets each year:

```yaml
- number: '4'
  machine_readable:
    open_terms:
      - id: standaardpremie
        type: amount
        required: true
        delegated_to: minister
        delegation_type: MINISTERIELE_REGELING
        legal_basis: artikel 4 Wet op de zorgtoeslag
```

The Regeling standaardpremie then declares under `implements` that it fills this term, citing the same article in its `gelet_op`. The law does not name the regulation, and the regulation does not change the law; the engine connects them when it loads the corpus. [Inversion of Control](/concepts/inversion-of-control) covers the pattern, including what happens when more than one regulation fills the same term.

A `machine_readable` section can hold more than a calculation. `hooks` let an article react to a decision another law produces, `overrides` let a special provision set aside a general one, and `markings` record where the logic could not follow the text exactly. Each has its own concept page: [Hooks and Reactive Execution](/concepts/hooks-and-reactive-execution) and [Markings](/concepts/markings).

Most examples on this page are written to schema v0.5.x. The corpus has since moved to v0.10.0, except the two versions of the Wet op de zorgtoeslag, so a rulework there can look different from its example here; [What's New in Schema v0.10.0](/reference/schema-v0-10-0) lists what changed. Schema v0.7.0 added `markings` (the new name for `untranslatables`), `declares`, `placement` and `voids`. Of these the corpus uses only `markings`; the [Schema Reference](/reference/schema) describes the others.

## Corpus contents

The corpus spans three regulatory layers: national law (`WET`) makes up most of it, with a few ministerial regulations and municipal by-laws that fill in national law at the local layer. It holds real legislation only. The fictional `test_*` ruleworks that the engine-conformance tests run on sit beside those tests, in `bdd/conformance/fixtures/` (see [Testing](/guide/testing#two-buckets-one-language)).

This page gives no counts, because they change with every harvest. The authoritative set is [`corpus/regulation/`](https://github.com/NederlandseDigitaleDienst/regelrecht/tree/main/corpus/regulation) itself. To count files per layer, run `grep -rh '^regulatory_layer:' corpus/regulation/ | sort | uniq -c` from the repository root. That counts versions, not laws: each version of a law is its own file, named after its `valid_from` date, in the law's directory.

## Next steps

- [Schema Reference](/reference/schema) - every field, operation and vocabulary, generated from the schema
- [Testing](/guide/testing) - writing BDD scenarios for laws
- [Engine](/components/engine) - how the engine executes laws
- [Rules as Executed, section 9.2](/research/rules-as-executed#sec:opset) - why the position paper restricts the operation set and demands termination

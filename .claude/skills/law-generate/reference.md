# Law Generate - Technical Reference

Based on the latest schema (`schema/latest/schema.json`). Validate with `just validate`.

## Complete Machine-Readable Section Structure

```yaml
machine_readable:
  endpoint: string              # Named endpoint, callable from other regulations
  competent_authority:          # Who has binding authority
    name: "Belastingdienst"
    type: "INSTANCE"            # INSTANCE (default) or CATEGORY
  # OR as internal reference:
  # competent_authority: "#bevoegd_gezag"

  # A fact (recorded by someone, not computed by the engine) is an act of a
  # declared kind from v0.10.0 (RFC-062); `requires` before it, and no
  # version has `facts`. See "Facts" below.
  # Another article is used through `source` on an input. Before v0.10.0
  # `requires` also listed such dependencies (`law`, `article`, `values`);
  # v0.10.0 dropped that form.

  definitions:                  # Constants (optional, arbitrary keys)
    standaardpremie_vast:       # Structured: value, type, and a unit for a quantity (RFC-023)
      value: 211200             # € 2.112, counted in eurocents
      type: amount              # string | number | boolean | amount | date | array; an amount has no unit
      description: "Description"
    termijn_rapportage:
      value: 4                  # "vier jaar"
      type: number
      type_spec:
        unit: years             # only on a number: ratio | percentage | years | months | weeks | days
    # A bare `simple_key: "simple value"` is valid but carries no type; write
    # the structured form.

  open_terms:                   # The law leaves the content open (optional)
    - id: standaardpremie
      type: amount              # string | number | boolean | amount | date
      required: true
      delegated_to: Onze Minister              # omit when the article names nobody
      delegation_type: MINISTERIELE_REGELING   # omit likewise
      expected_source: Regeling zorgverzekering  # when the text names the regulation
      decided_per_case_by: het college          # when the article appoints nobody
      legal_basis: artikel 4 Wet op de zorgtoeslag

  markings:                     # The format cannot express a construct (optional)
    - about: de week waarin de peildatum valt
      reason: >-                # why it does not fit, in terms of what the format has
        De motor leest jaar, maand en dag uit een datum, en kent geen weeknummer.
      resolution: operation     # operation | model
      resolved_by: Een weeknummer als waarde van `in` bij DATE_PART
      target: []                # values this article therefore does not produce
      legal_text_excerpt: de week waarin de aanvraag is ingediend
      accepted: false

  implements:                   # IoC fulfillment (optional)
    - law: wet_op_de_zorgtoeslag
      article: '4'
      open_term: standaardpremie
      gelet_op: Gelet op artikel 4 van de Wet op de zorgtoeslag

  hooks:                        # Reactive execution (optional, RFC-007)
    - hook_point: pre_actions   # pre_actions | post_actions
      applies_to:               # $schema v0.10.0 or later (RFC-062):
                                      # always an object, never a string
        kind: BESLUIT                 # required: the kind of act; without
                                      # narrowings `applies_to: {kind: BESLUIT}`.
                                      # Short only in the rulework that
                                      # declares it (here the Awb); elsewhere
                                      # `algemene_wet_bestuursrecht#BESLUIT`
        article: '1'                  # optional: the article it is performed
                                      # under; short = an article of this rulework
        legal_character: BESCHIKKING  # optional: of the act itself
        variant: TOEKENNING           # optional: of the act itself
        refers_to: {kind: BESLUIT}    # optional: the record the act is about
        leads_to: {kind: BESLUIT}     # optional: an item the act leads to
      # before v0.10.0 instead: legal_character (required),
      # decision_type (optional), stage (optional, default BESLUIT)

  overrides:                    # Lex specialis declarations (optional, RFC-007)
    - law: algemene_wet_bestuursrecht   # omit for an article of this same law
      article: '6:7'            # the producing entry's number as this file writes it
      output: termijn_weken
      voids: false              # true: the output does not arise at all
      legal_text_excerpt: In afwijking van artikel 6:7 ...

  execution:
    # From $schema v0.10.0 this is `acts`: a list, each act with `kind`
    # (such as `kind: algemene_wet_bestuursrecht#BESLUIT`, short only in
    # the rulework that declares the kind) beside the fields below.
    # Before v0.10.0 it is `produces`, shown here in its object form.
    produces:                   # Legal character (optional)
      legal_character: BESCHIKKING  # BESCHIKKING | TOETS | WAARDEBEPALING |
                                    # BESLUIT_VAN_ALGEMENE_STREKKING | INFORMATIEF
      variant: TOEKENNING           # $schema v0.10.0 or later, a free string,
                                    # or `$<output>`: a string output of the
                                    # article that holds it (set with IF);
                                    # before v0.10.0 `decision_type`, one of
                                    # TOEKENNING | AFWIJZING | GOEDKEURING |
                                    # GEEN_BESLUIT | ALGEMEEN_VERBINDEND_VOORSCHRIFT |
                                    # BELEIDSREGEL | VOORBEREIDINGSBESLUIT |
                                    # ANDERE_HANDELING | AANSLAG

    parameters:                 # Caller-provided inputs
      - name: "bsn"
        type: "string"          # string | number | boolean | date
        required: true
        description: "Burgerservicenummer"

    input:                      # Data from external sources
      - name: "toetsingsinkomen"
        type: "amount"          # string | number | boolean | amount | object | array | date
        source:
          regulation: "algemene_wet_inkomensafhankelijke_regelingen"
          output: "toetsingsinkomen"
          parameters:
            bsn: "$bsn"

    output:                     # What this article produces
      - name: "hoogte_zorgtoeslag"
        type: "amount"
        description: "Hoogte van de zorgtoeslag"

    actions:                    # Computation logic
      - output: "result_name"   # Required: which output to set
        value: <operationValue> # Value assignment (literal, $variable, or operation)
        legal_basis:            # Optional: traceability
          law: "Wet op de zorgtoeslag"
          article: "2"
```

## Kinds of act and transitions

From schema v0.10.0 there is no top-level `procedure` block and no template
(RFC-062). Each article carries what its own text says:

- `act_kinds`: the kinds of act the article defines, in the article whose
  text defines them (the Awb declares BESLUIT and AANVRAAG in 1:3, BEZWAAR in
  1:5, HOREN in 7:2, BEKENDMAKING in 3:41, and so on). A rulework that uses
  the Awb's kinds declares nothing and names them in full
  (`algemene_wet_bestuursrecht#AANVRAAG`).
- `variants` on an entry under `act_kinds`: the variants of the kind the
  article defines (AFWIJZING on BESLUIT in Awb 1:3). A variant the law names
  but does not define is declared by the rulework that uses it, with a
  comment that this is your own choice. To add variants to a kind, write
  an entry with `extends` and only `variants`
  (`- extends: algemene_wet_bestuursrecht#BESLUIT` with `variants:
  [TOEKENNING]`, or `extends: BESLUIT` for a kind of your own); `fields` or
  `competent_authority` there, a full name in `kind`, a full name of your
  own kind, or an entry without `variants` fail to load.
- `procedure_transitions`: that one act can follow another, in the article
  whose text says so, with the lid in a comment. `from` and `to` are the
  address of an act, one object or a list: `kind`, optionally narrowed by
  `article`, `legal_character`, `variant`, `refers_to` and `leads_to`
  (Awb 7:12 starts from the BEKENDMAKING that `refers_to` the BESLUIT under
  7:11). `kind`, `article` and `legal_character` pick the acts; `variant`,
  `refers_to` and `leads_to` are conditions on the transition.
- `execution.acts`: the acts performed under the article, each with `kind`;
  a decision adds `legal_character` and `variant` (a name, or `$<output>`
  when the decision can go either way).

A name of another rulework is always written in full, `<$id>#<NAME>`, for a
kind, an article and a variant: in `applies_to`, in a transition, in `act_kinds`,
in an item under `acts` and in the literals an action gives a variant output.
A name the rulework declares itself is written short. A short name the
rulework does not declare is a load error, also when one other rulework
declares it; the error names the full name to write.

```yaml
  - number: '1:3'
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants:
            - AFWIJZING               # lid 2: "de afwijzing van een aanvraag"
        - kind: AANVRAAG
          fields:
            - name: datum_ontvangst   # Awb 4:13 lid 1: "na ontvangst van de aanvraag"
              type: date
              act_date: true
      procedure_transitions:
        - from: {kind: AANVRAAG}
          to: {kind: BESLUIT}
```

A kind of act declares a date field only when an article of the law names that
date, such as the receipt of an application (Awb 4:13) or of an objection (Awb
6:9). Name it after the wording of the law (`datum_ontvangst`) and cite the
article in a comment. Do not add a field no article names, such as a
`besluit_datum`: a reader that needs the day of a decision uses the day the
record was made. At most one field of a kind carries `act_date`, and it is of
type `date`; the cell fills it with the day the act is recorded, unless the
recorder gives an earlier day. `act_date` replaces `produces.moment`.

When an application and its decision are in different articles, a transition
that names both articles joins them in one procedure, declared in the article
whose text grounds it:

```yaml
procedure_transitions:
  - from: {kind: algemene_wet_bestuursrecht#AANVRAAG, article: '4'}
    to: {kind: algemene_wet_bestuursrecht#BESLUIT, article: '6'}
```

Name an article of another law in full (`other_law#6`). The acts of one
article are always one procedure, so an article holds at most one act of a
kind. `requests`, `procedure_id` and the label `procedure` on an act are gone
from schema v0.10.0.

## Facts

A fact is an act of a declared kind (v0.10.0, RFC-062). Declare the kind under
`act_kinds` in the article whose text describes it, with `competent_authority`
for who performs it and `fields` for what every act of the kind holds. Do not
repeat those fields as parameters of an article or on an item; a run reads
them as `$act.<field>`. The cell can record a declared kind by itself, with no
item anywhere (a hearing, a mededeling).

Add an item under `execution.acts` where an article says more about the act:

- `parameters`: what an act under this article holds beyond the kind's fields;
- `competent_authority`: a body the kind leaves open or names otherwise;
- `required_when: $output`: on an article that fires as a hook, the act is a
  duty for the record the hook fired on when that boolean output is true.
  Without it the item is a possibility, and nothing waits for it.
- `effects`: the earlier record the act revokes from the start. `revokes` is
  the keyword `refers_to` (the record the act refers to) or a reference to the
  string or decision parameter that holds it, `revokes: $bestreden_besluit`
  (Awb 7:11); a bare parameter name fails to load. `when: $x` makes the effect
  depend on a boolean the act holds.

An item computes exactly the outputs it lists under `outputs`, so list them
on every decision. An item without `outputs` computes nothing and records what
is given, such as a medical examination. `competent_authority` says who
performs an act and `required_when` when it is pending work; neither decides
whether it is computed. An output no item lists is an ordinary output of the
article: a `source` that asks for it computes it. The order of acts goes in
`procedure_transitions`; v0.10.0 has no `after`.

A required act of a kind another regelwerk declares needs only `kind` (in
full, `<law>#<KIND>`) and `required_when`. The address of a fact is
`<law>#<article>#<KIND>`. Issuing a card is the kind AFGIFTE of BABW 51; the
policy that lets the college issue it lists
`{kind: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#AFGIFTE,
competent_authority: {name: college van burgemeester en wethouders, type:
CATEGORY}}` under `acts`, and the hooks on AFGIFTE fire when it is
recorded. The record keeps the short kind, `<law>#<article>#AFGIFTE`. A
nullable parameter of a hook on such an act is not asked at the decision:
whoever records the act supplies it.

```yaml
act_kinds:
  - kind: GENEESKUNDIG_ONDERZOEK
    competent_authority:
      - name: Gemeentelijke Gezondheidsdienst
        type: CATEGORY
execution:
  acts:
    - kind: GENEESKUNDIG_ONDERZOEK
      parameters: [bsn_aanvrager, datum_onderzoek]
```

## Markings and Open Terms

A **marking** says the format cannot express a construct. That is a language gap,
resolved by building an operation (`resolution: operation`, e.g. a weeknummer as a
value of `in` on `DATE_PART`) or by changing the format (`resolution: model`, e.g.
quantification over persons, a rule about a set rather than a value, a legal
fiction).

An **open term** says the law leaves the content open and another regulation or
implementing policy fills it. The language expresses it fine; the content sits
elsewhere. `delegated_to` and `delegation_type` say who may fill it and with what
kind of regulation, and `expected_source` names the filling regulation where the
text itself names it. `delegation_type` takes a value from the same closed list
as the document's own `regulatory_layer` (see Regulatory Layers below): the layer
the article requires of the implementation, and an implementation at another
layer does not fill the term. Where the article names nobody ("redelijkerwijs", "in
bijzondere gevallen"), those fields stay absent and `decided_per_case_by` names
the authority that fills the term in the individual case. One of the three is
always present; a check reports a term that names nobody.

A value another law produces is neither. It is an `input` with a `source`.

None of the three excludes the others inside one article. A marking answers one
construct and says nothing about the rest, so an article whose remaining words
are fully modelled still carries the marking those words do not cover.

Required on a marking: `about`, `reason`, `resolution`, `resolved_by`, `target`,
`legal_text_excerpt`. Required on an open term: `id`, `type`.

The three prose fields say different things and none of them substitutes for
another. `about` is the construct in the words of the article. `reason` is why
it does not fit, stated in terms of what the format does have: name the shape or
the operation that comes closest and say where it falls short. `resolved_by` is
the change that would close the gap, concrete enough to become work. The change
follows from the reading; the reading cannot be recovered from the change, which
is why the diagnosis has a field of its own. A reason that restates `about`, or
that is `resolved_by` said twice, or that says no more than "this does not fit",
is reported by a check.

`target` names the values in this article that cannot be produced because of the
marking. An empty list asserts the article stays executable, which is the normal
case. A name in the list is a value this article's model declares (input,
parameter, output, definition, open term) and is absent from its actions:
computing or calculating with a value you declared blocked is a contradiction,
and a check reports both, as it reports a name the model declares nowhere.

Do not record whether the filling regulation is currently in the corpus. That is
a state of the corpus, not a property of the law (RFC-031); the resolve step and
the work queue track it (RFC-026).

## Operation Types

### Arithmetic Operations, with a `values` array
```yaml
operation: ADD              # ADD | SUBTRACT | MULTIPLY | DIVIDE | MIN | MAX
values:
  - $operand_1              # Each item is an operationValue
  - $operand_2              # (literal, $variable, or nested operation)
```

### PERCENTAGE_OF, a percentage of a number (RFC-055)
```yaml
operation: PERCENTAGE_OF
percentage: $tarief         # 21 for 21 percent: a `percentage` or a plain number
of: $bedrag                 # the base; the result has its kind (an amount stays an amount)
```

The engine divides by 100, so the formula never does. `MULTIPLY` of an amount
and a `percentage` is an error (U1), and a ratio as `percentage` is one too
(a ratio of 0.21 would be read as 0.21 percent). `PERCENTAGE_OF` is an operation
value: write it under an action's `value:` or nested in another operation, not
as an action-level `operation:`. It needs `$schema` v0.9.0 or later: a file on
an older version keeps `MULTIPLY` with a `ratio`, or moves to v0.9.0 and then
drops `unit: eurocent` from its amounts. `type: amount` without a unit is right
on every version.

### Logical Operations, with a `conditions` array
```yaml
operation: AND              # AND | OR
conditions:
  - operation: EQUALS
    subject: $a
    value: true
  - operation: GREATER_THAN
    subject: $b
    value: 0
```

### NOT, negation, with `value`
```yaml
operation: NOT
value:                      # operationValue (literal, $var, or operation)
  operation: EQUALS
  subject: $is_verzekerd
  value: true
```

Can also negate compound conditions or simple variables:
```yaml
# Negate a compound ("tenzij zowel A als B") to NOT(A AND B)
operation: NOT
value:
  operation: AND
  conditions:
    - operation: EQUALS
      subject: $a
      value: true
    - operation: EQUALS
      subject: $b
      value: true

# Negate a variable directly, NOT($flag)
operation: NOT
value: $heeft_relatieve_weigeringsgrond
```

### Comparison Operations, with `subject` + `value`
```yaml
operation: EQUALS           # EQUALS | GREATER_THAN | LESS_THAN
                            # GREATER_THAN_OR_EQUAL | LESS_THAN_OR_EQUAL
subject: $variable          # MUST be a $variable reference
value: 18                   # operationValue (literal, $var, or operation)
```

### Conditional IF, with a `cases` array + `default`
```yaml
operation: IF
cases:
  - when:                   # Condition (operationValue evaluating to boolean)
      operation: EQUALS
      subject: $has_partner
      value: true
    then: $partner_amount   # Value when condition is true (operationValue)
  - when:
      operation: EQUALS
      subject: $categorie
      value: "B"
    then: 75000
default: $single_amount     # Value if no case matches (operationValue, optional)
```

Cases are evaluated in order; the first matching case wins.

### IN, membership test, with `subject` + `value` or `values`
```yaml
# With inline list:
operation: IN
subject: $status
values: ["ACTIEF", "GEPAUZEERD"]

# With single reference (e.g., a LIST output):
operation: IN
subject: $status
value: $allowed_statuses
```

### LIST, construct an array
```yaml
operation: LIST
items:
  - $item_1
  - $item_2
  - "literal_value"
```

### FOREACH — iterate over a collection (RFC-016, schema v0.5.7+)
Counting, which is what article 22a Participatiewet does:

```yaml
operation: FOREACH
collection: $medebewoners          # expression evaluating to an array
as: medebewoner                    # names the element; without `as` the element is `item` and its fields are also bound under their own names
body: 1                            # evaluated once per element
combine: ADD                       # optional: ADD | OR | AND | MIN | MAX
```

Use it when the law counts or totals over a group whose size is not fixed, so
the legal test stays in the law instead of in the data source. Without `combine`
the result is an array.

`filter` skips elements, and it belongs there only when the law restricts which
elements take part. Check which noun the restriction attaches to before writing
one: article 22a counts kostendelende medebewoners without a filter, because
both age limits of 21 in that sentence govern the belanghebbende and the
echtgenoot. A filter must also carry every condition the law states, not the one
that is easiest to express, and any per-element arithmetic the law applies
belongs in `body`.

`as` is bound only inside `filter` and `body`. With `as`, read a field as
`$medebewoner.leeftijd`: a bare `$leeftijd` is the variable outside the loop,
not the field (RFC-049). An explicit `as: item` counts as `as`: read its fields
as `$item.<field>`. In a nested FOREACH the inner
`collection` can read the outer binding; the inner `body` cannot. Empty
collections give `0` for ADD, `false` for OR, `true` for AND, and `null` for
MIN/MAX. See [Collections](../../../docs/src/content/docs/concepts/collections.md).

### AGE — calculate age in complete years
### AGE, age in complete years
```yaml
operation: AGE
date_of_birth: $geboortedatum     # Date (operationValue)
reference_date: $peildatum         # Date (operationValue)
```

### DATE_ADD, add a duration to a date
```yaml
operation: DATE_ADD
date: $bekendmaking_datum          # Base date (operationValue)
years: 1                           # optional (operationValue)
months: 3                          # optional (operationValue)
weeks: $termijn_weken              # optional (operationValue)
days: 1                            # optional (operationValue)
```

Applied coarsest-to-finest: years → months → weeks → days.
Month/year additions use the Dutch legal "corresponding numbered day" rule:
the day is clamped to the last day of the target month (e.g., Jan 31 + 1 month = Feb 28).

### DATE, construct a date from components
```yaml
operation: DATE
year: $jaar                        # Year (operationValue)
month: 1                           # Month 1-12 (operationValue)
day: 1                             # Day 1-31 (operationValue)
```

### DAY_OF_WEEK, weekday number
```yaml
operation: DAY_OF_WEEK
date: $datum                       # Date (operationValue)
# Returns 0=Monday, 1=Tuesday, ..., 6=Sunday
```

### DATE_DIFF, signed difference between two dates (RFC-021)
```yaml
operation: DATE_DIFF
from: $aanvraagdatum               # Start date (operationValue)
to: $besluitdatum                  # End date (operationValue)
in: months                         # days | months | years (or a $variable)
```

Positive when `to` is on or after `from`. Months and years count complete
calendar units.

### DATE_PART, read one component out of a date (RFC-032)
```yaml
operation: DATE_PART
date: $peildatum                   # Date (operationValue)
in: year                           # year | month | day, singular, no $variable
```

Returns an integer: the year number, the month number (1-12) or the day of the
month. It is the inverse of `DATE`, so `in` ranges over exactly the components
`DATE` takes. The weekday is not one of them and stays `DAY_OF_WEEK`.

The unit is singular here and plural in `DATE_DIFF`, because this reads a
component where `DATE_DIFF` counts units. `in: months` is an error.

A month number is only meaningful within one year. Comparing two month numbers
across a year boundary is almost always wrong; compare the dates themselves.

### START_OF, truncate a date to the start of its year or month (RFC-032)
```yaml
operation: START_OF
date: $peildatum                   # Date (operationValue)
in: month                          # year | month, singular, no $variable
```

Returns a date: 1 January of the year, or the first day of the month.

"De eerste dag van de kalendermaand volgende op" is one legal figure that runs
through the whole of social security law, and this is how it is written:

```yaml
operation: DATE_ADD
date:
  operation: START_OF
  date: $peildatum
  in: month
months: 1
```

Truncate first, add afterwards. In that order the result is exact for every
input date, including the first of the month and including 31 January, because
the truncated date is day 1 and the day-clamping of `DATE_ADD` never comes into
play. The reverse order lands on the same answer through the clamp, which is a
step a reviewer has to re-check each time. Do not write it that way.

When the law asks whether something happened *after* the first of the month
(Awir art. 49), test the day number rather than the date:
`GREATER_THAN(DATE_PART($d, in: day), 1)`. A change on the first counts in that
month itself.

### ROUND, CEIL and FLOOR, rounding (RFC-024)
```yaml
operation: ROUND                   # ROUND | CEIL | FLOOR
value: $bedrag                     # Operand (operationValue)
precision: -2                      # Required: decimals in the value's own unit
```

`ROUND` is half-up (rekenkundig, the Hoge Raad default), `CEIL` rounds up
("naar boven"), `FLOOR` rounds down ("naar beneden", afkapping). `precision`
counts decimals in the value's **own** unit (RFC-023), and an amount counts in
eurocents, so rounding an amount to whole euros is `precision: -2` and to whole tens of euros `-3`.

Rounding is never implicit. Model the rounding a law states and round nothing
where it states none.

## Variable References

Pattern: `$name` or `$name.property` (dot notation for nested access)

```yaml
# Parameter reference
subject: $bsn

# Input reference
subject: $toetsingsinkomen

# Definition/constant reference
value: $STANDAARDPREMIE

# Previous action output reference
subject: $intermediate_result
```

## Source Formats (for input fields)

### External Law Reference
```yaml
source:
  regulation: "regeling_standaardpremie"   # Law/regulation $id
  output: "standaardpremie"                # Output field to retrieve
  parameters:                              # Parameters to pass (optional)
    bsn: $bsn
```

### Internal Reference (same law)
```yaml
source:
  output: "vermogen_onder_grens"           # Output from another article
  # No regulation field = same law
```

### Open Terms (IoC, Inversion of Control)

When a law leaves a value to another regulation ("bij ministeriële regeling",
delegation; "bij gemeentelijke verordening", often co-government, where the
municipality executes the act through its own ordinance), use the `open_terms` +
`implements` pattern.
An open term whose article names no filler works the same way, with
`delegated_to` and `delegation_type` left out.

**The law** declares an open term:
```yaml
machine_readable:
  open_terms:
    - id: standaardpremie
      type: amount
      required: true
      delegated_to: Onze Minister
      delegation_type: MINISTERIELE_REGELING
      legal_basis: artikel 4 Wet op de zorgtoeslag
  execution:
    output:
      - name: standaardpremie
        type: amount
    actions:
      - output: standaardpremie
        value: $standaardpremie   # Engine resolves via implements_index
```

**The implementing regulation** registers as filling it:
```yaml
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
    actions:
      - output: standaardpremie
        value: 211200
```

The engine automatically resolves `$standaardpremie` by finding the regulation
that `implements` the open term, using lex superior / lex posterior priority rules.

## Hooks, Reactive Execution

Hooks allow articles to fire automatically when matching lifecycle events occur.
Used by the AWB for cross-cutting requirements (motivation, appeal deadlines).

```yaml
machine_readable:
  hooks:
    - hook_point: pre_actions      # Fires BEFORE the target article's actions
      applies_to:
        legal_character: BESCHIKKING   # Required: match articles producing this
        decision_type: TOEKENNING      # Optional: narrow to decision type
        stage: BESLUIT                 # Optional: lifecycle stage (default: BESLUIT)
    - hook_point: post_actions     # Fires AFTER the target article's actions
      applies_to:
        legal_character: BESCHIKKING
        stage: BEKENDMAKING
  execution:
    # Normal execution section, output, actions, etc.
```

That is the form before schema v0.10.0. From v0.10.0 (RFC-062) a hook names
the kind of act and no stage; a stage of the procedure says which act it
performs with `kind`, and the kind of act marks with `act_date: true` which of
its fields gets the day the act is recorded:

```yaml
machine_readable:
  hooks:
    - hook_point: pre_actions
      applies_to:
        kind: algemene_wet_bestuursrecht#BESLUIT  # Required; in full
                                       # outside the rulework that declares it
        legal_character: BESCHIKKING   # Optional
        variant: TOEKENNING            # Optional; on post_actions where the
                                       # variant follows from an output
    - hook_point: post_actions
      applies_to: {kind: algemene_wet_bestuursrecht#BEKENDMAKING}  # the kind alone
  execution:
    input:
      - name: einde_termijn
        type: date
        source:
          regulation: algemene_wet_bestuursrecht
          output: laatste_dag_termijn
          parameters:
            bekendmaking_datum: $act.bekendmaking_datum   # a field of the act
```

From v0.10.0 the hook reads the act it fires on as `$act`, the way a reduction
reads its record as `$record`:

- `$act.<field>`: a field of the act's kind (`act_kinds[].fields`) or a
  parameter of the article that performs the act. A field the act does not
  carry is unknown.
- `$act.kind`, `$act.variant`, `$act.article`: the kind, the variant of a
  decision, the article under which the act is performed. The kind is a short
  name (`BESLUIT`), as the record holds it; the variant is a full name
  (`algemene_wet_bestuursrecht#AFWIJZING`), so compare it with the full name.
  A decision of a rulework below v0.10.0 gives the short name.
- `$act.refers_to`: the record the act refers to, such as the decision an
  announcement makes known (a `decision` value) or the decision an
  objection contests, or null. `$act.refers_to.<name>` reads a field or
  output of that record or of its announcement, such as
  `$act.refers_to.termijn_einddatum` in Awb 6:9.
  That is one record and no further: the loader refuses
  `$act.refers_to.refers_to`. A record the act concerns beside it is a
  field of the act (of its kind or a parameter of the article), such as
  `bestreden_besluit`. A name the record
  does not hold is unknown, and the trace says so.

Do not declare a field of the act as a hook parameter, and do not add a
parameter of type `decision` to get the decision: read `$act.refers_to`. A
hook declares as a parameter only what it asks of the act beyond its fields,
such as the contents of an application under Awb 4:2. An override of the
hook's output and a filling of one of its open terms read the same `$act`.

Valid `hook_point` values: `pre_actions`, `post_actions`
Valid `legal_character` values: `BESCHIKKING`, `TOETS`, `WAARDEBEPALING`,
`BESLUIT_VAN_ALGEMENE_STREKKING`, `INFORMATIEF`

## Overrides, Lex Specialis

When a specific law needs to replace an output from a more general law:

```yaml
machine_readable:
  overrides:
    - law: algemene_wet_bestuursrecht   # $id of the law being overridden
      article: '6:7'                     # Article number being overridden
      output: termijn_weken              # Specific output being replaced
  execution:
    output:
      - name: termijn_weken
        type: number
    actions:
      - output: termijn_weken
        value: 4
```

The engine uses the override output instead of the original when the overriding
law is in scope (lex specialis principle).

## Regulatory Layers

```yaml
regulatory_layer: WET  # One of:
# GRONDWET | WET | AMVB | KONINKLIJK_BESLUIT | MINISTERIELE_REGELING |
# BELEIDSREGEL | EU_VERORDENING | EU_RICHTLIJN | VERDRAG |
# UITVOERINGSBELEID | GEMEENTELIJKE_VERORDENING | PROVINCIALE_VERORDENING
```

## Eurocent Conversion

In Dutch notation `.` is the thousands separator and `,` is the decimal
separator, the opposite of English. `€1.234,56` is one thousand two hundred
thirty-four euro and fifty-six cents, so `123456` eurocent. `€2.112` is two
thousand one hundred twelve euro, so `211200` eurocent, not `2112`.

Every monetary value in every file is `type: amount`, counted in eurocents, with
no unit. Schema v0.9.0 removed the units `euro` and `eurocent` (RFC-055): the
type is what tells money from a plain number, and the engine's type checker
refuses an addition of the two. Showing euros is the screen's job, never a division inside a rulework.

## Common Legal Phrases → Operations

| Dutch Legal Phrase | Operation Pattern |
|-------------------|------------------|
| "heeft bereikt de leeftijd van X jaar" | `AGE` + `GREATER_THAN_OR_EQUAL`, value: X |
| "ten minste X" | `GREATER_THAN_OR_EQUAL`, value: X |
| "niet meer dan X" | `LESS_THAN_OR_EQUAL`, value: X |
| "minder dan X" | `LESS_THAN`, value: X |
| "meer dan X" | `GREATER_THAN`, value: X |
| "gelijk aan X" | `EQUALS`, value: X |
| "vermenigvuldigd met" | `MULTIPLY`, values: [...] |
| "gedeeld door" | `DIVIDE`, values: [...] |
| "X procent van" / "X% van" | `PERCENTAGE_OF`, percentage: X, of: ... |
| "vermeerderd met" | `ADD`, values: [...] |
| "verminderd met" | `SUBTRACT`, values: [...] |
| "indien ... en ..." | `AND`, conditions: [...] |
| "indien ... of ..." | `OR`, conditions: [...] |
| "tenzij" / "niet" | `NOT`, value: ... |
| "ingevolge" | Cross-law reference via source.regulation |
| "bedoeld in artikel X" | Internal reference via source.output |
| "binnen X weken na" | `DATE_ADD`, date: ..., weeks: X |
| "het aantal maanden tussen X en Y" | `DATE_DIFF`, from: X, to: Y, in: months |
| "het kalenderjaar waarin" / "het berekeningsjaar" | `DATE_PART`, date: ..., in: year |
| "de eerste dag van de kalendermaand volgende op" | `DATE_ADD` over `START_OF`, in: month, months: 1 |
| "na de eerste dag van de maand" | `GREATER_THAN` on `DATE_PART`, in: day, value: 1 |
| "afgerond op hele euro's" | `ROUND` with `precision: -2` on an amount |
| "voor zover" | A bound on an amount: `MAX`/`MIN` around the qualifying part. A boolean here loses the partial case, and always in the citizen's disfavour |
| "dan wel" (two measures side by side) | `OR` over two comparisons, each with its own parameter. One parameter whose description covers both is not a model of the disjunction |
| "in afwijking van artikel X" | `overrides` declaration |
| "bij ministeriële regeling" | `open_terms` + `implements` IoC pattern |

Do not work from a stock list of input names and sources. Every binding goes to
an output that the target law in this corpus really produces, which you find by
reading that law. Writing down a plausible name instead is how hallucinated
dependencies get in.

## Debugging Tips

1. `just validate <file>` catches schema violations with exact paths
2. Action patterns: `value:` for assignments and operations; `operation:` with
   `values:` only for arithmetic
3. `IF` takes `cases`/`default`, never `when`/`then`/`else`
4. Arithmetic takes a `values` array, never `subject`/`value`
5. Logical operations take a `conditions` array, never `values`
6. Comparison takes `subject` (a `$variable`) plus `value`
7. `NOT` takes `value`, never `conditions` or `subject`
8. `source` takes `regulation` and `output`, never `url`
9. Monetary fields are `type: amount` without a unit; a percentage of one is
   `PERCENTAGE_OF`, never a `MULTIPLY` or a `DIVIDE` by 100
10. `AGE` takes `date_of_birth` and `reference_date`
11. `DATE_ADD` takes `date` plus optional `years`/`months`/`weeks`/`days`
12. `ROUND`, `CEIL` and `FLOOR` require `precision`
13. `DATE_PART` and `START_OF` take `date` plus a singular `in`; `DATE_DIFF`
    takes a plural one
14. `$referencedate` is not a built-in and must be declared as a parameter

## External Resources

- **Schema**: `schema/latest/schema.json`, the arbiter
- **Worked patterns**: `examples.md` in this directory
- **Engine source**: `packages/engine/src/`
- **Validation binary**: `packages/engine/src/bin/validate.rs`

The corpus files under `corpus/regulation/nl/` are on an older schema version and
predate several of the rules in `SKILL.md`. Read one to see how an operation
behaves in practice; do not read one as a model of how complete a law file should
be.

# Findings, one by one

Per rule: what it means, the message, the usual fix, and when it is judgement
(see Judgement in `SKILL.md`). The messages come from
`packages/engine/src/typecheck.rs` and its submodules `typecheck/measures.rs`
and `typecheck/precision.rs`; when one here reads differently from what you
see, the code is right. All examples are fictional.

Kinds, which U1 is about: every number is an `amount` (money, in eurocents),
a number in one unit (`years`, `months`, `weeks`, `days`, `ratio`,
`percentage`), or plain. The tables of what each operation takes are on the docs page
`docs/src/content/docs/reference/operation-signatures.mdx`, generated from the
engine's signature table; the reasoning is in `docs/src/content/rfcs/rfc-055.md`
under Amounts and units.

## T6: operands no signature admits

```
[T6] ADD is not defined for (date, string): 'datum' is a date, 'tekst' is a string
[T6] IF when is not defined for (number)
[T6] definition 'codes' is a list whose elements are string and number; the elements of a list have one type, so write them all as one
[T6] DATE_ADD takes a date, and the literal '2025-02-30' is no day that exists written as YYYY-MM-DD
```

The types in brackets are the operands in order, `?` for one whose type is not
known. Usual causes and fixes:

- **A field declared the wrong type.** A field that holds a date and is
  declared `string` stays a string: declare it `date`. Mechanical when the
  field only ever holds a date.
- **A number or a string used as a condition** (truthiness). Write the test
  the text states: `GREATER_THAN` with `0`, `NOT` of `EQUALS` with `null`,
  `EQUALS` with a value. Mechanical when the text is clear about it.
- **`IN` over a value that is not an array.** `IN` takes a list in `values`,
  or a `value` that is an array. One value is an `EQUALS`. Whether the field
  is one value or a list is judgement.
- **A list definition with two element types.** Write all elements as one
  type. Whether a code is text or a number is judgement; codes with leading
  zeros are text.
- **A written date that is no day.** A typo: correct it against the text.

## T4: a value that does not fit its declaration

```
[T4] output is declared number but the ADD is an amount; declare the output amount
[T4] 'inkomen' is declared number and takes 'toetsingsinkomen' from wet_voorbeeld, which is declared amount
[T4] output is declared date but ...; a date is a day written as YYYY-MM-DD, and a string is no date
[T4] a row lacks the column 'x' of 'tabel'; write null for a column without a value
```

`amount` and `number` are two types. Fix the declaration, not the value: an
output that holds money is `type: amount`, and an input that reads another
article's output has that output's type. Then check who reads the output you
changed (`SKILL.md`, after the steps). Mechanical, unless the value really is
the wrong kind, in which case the expression is wrong and that is judgement.

## U1: kinds no row admits

The message starts with what went wrong, then what each operand is.

**A plain number beside an amount in a sum.**

```
[U1] Unit mismatch in ADD: cannot combine amount and plain number: 'bedrag' is an amount, 'vrijstelling' is a plain number; beside an amount only the literal 0 adds, and a definition or field that holds money declares type amount
```

```yaml
# before
definitions:
  vrijstelling: 150000
# after
definitions:
  vrijstelling:
    value: 150000        # "€ 1.500" in the text
    type: amount
```

Check the value against the text before you add the type: an amount is in
eurocents. If the number was written in euros, the value is times 100, which
changes the outcome: judgement. A comparison (`GREATER_THAN $inkomen 2500000`)
and an `IF` outcome still take a plain number and read it as eurocents, and
the literal `0` adds to anything.

**The unit `euro`.**

```
[U1] the unit euro is not read: money is the type amount, counted in eurocents; declare type amount and write the value times 100
```

On a definition: `type: amount`, drop the unit, value times 100. On an input,
output or parameter: `type: amount` and drop the unit; a value that arrives in
euros from a data source or caller is converted where it enters, which is
judgement and outside the file.

**A unit on a field that is no number.**

```
[U1] the unit days is not read on an object: only a number has a unit; drop the unit, or declare type number when the field holds a number in days
```

Refused on every schema version, on an input, output, parameter, open term
or definition, and on a property of a projection's state or an input of one
of its steps (there the loader refuses, with the same sentence and no rule
code). On an open term and on a property of a state, which take a
`type_spec` from schema v0.9.0 only, a unit on an `amount` is refused too:
drop it. Drop the unit when the field is what its type says: a record, a
list, a string. That is mechanical. When the field holds a number after all
(a `string` that carries a count), the type is wrong: declare `type: number`
and check who fills and who reads it, which is judgement. A field of a record
has no unit of its own. Where the unit mattered, take the field out into an
output or definition that declares it.

**The result of an operation that can be one of two kinds.**

```
[U1] Unit mismatch in ADD: cannot combine number and months: the MULTIPLY is an amount or in days, 'maanden' is in months
```

One operand of the inner operation has no declared kind (a field of a record,
a `FOREACH` element), so its result is one of the kinds the table gives, and
none of them fits beside the other operand. The expression mixes two kinds
whatever the field holds: judgement, read the text to see which was meant.
The same holds where such a result is stored or counted:

```
[U1] output is in months but the MULTIPLY is an amount or in days
```

and as the `months:` (or another count) of a `DATE_ADD`. A `DIVIDE` of the
same operands loads, because its result may be a plain number.

**An output without the unit of its value.**

```
[U1] the AGE is in years and the output declares no unit; declare `type_spec.unit: years`, or, when the output counts something else, make the value a plain number first: a number in years divided by a number in years is plain
```

Usually mechanical: add the unit. `AGE` is in `years`, `DATE_DIFF` in the
unit of its `in`.

```yaml
output:
  - name: leeftijd
    type: number
    type_spec:
      unit: years
```

When the output counts something else (hours from days times hours per day),
divide by a definition of `1` in that unit first, so the count is plain. That
the output then means what the text means is judgement.

```yaml
definitions:
  een_dag:
    value: 1
    type: number
    type_spec:
      unit: days
  uren_per_dag: 8
actions:
  - output: gewerkte_uren      # type: number, no unit
    value:
      operation: MULTIPLY
      values:
        - operation: DIVIDE
          values: [$gewerkte_dagen, $een_dag]   # days ÷ days is plain
        - $uren_per_dag
```

**A percentage multiplied with an amount.**

```
[U1] Unit mismatch in MULTIPLY: cannot combine amount and percentage: ...
```

A share in `percentage` (`21` for 21 percent) is applied with `PERCENTAGE_OF`,
which divides by 100 itself; remove a `DIVIDE` by 100 written beside it, or the
outcome drops a hundredfold. `PERCENTAGE_OF` needs schema v0.9.0 (see Moving
in `SKILL.md`); a file that stays older writes the share as a `ratio`
(`0.21`) and keeps `MULTIPLY`.

```yaml
# before
value:
  operation: DIVIDE
  values:
    - operation: MULTIPLY
      values: [$grondslag, $tarief]   # $tarief: 21, unit percentage
    - 100
# after (v0.9.0)
value:
  operation: PERCENTAGE_OF
  percentage: $tarief
  of: $grondslag
```

**A ratio given as the percentage of `PERCENTAGE_OF`.**

```
[U1] Unit mismatch in PERCENTAGE_OF: cannot combine percentage and ratio: 'tarief' is in ratio; `percentage` takes a number in percentage or a plain number, in hundredths: 21 for 21 percent
```

`0.21` there would be read as 0.21 percent. Use `MULTIPLY` with the ratio, or
write the share as the text states it (`21`, `unit: percentage`).

**Two units that do not combine** (`days` and `months`, `ratio` and
`percentage`, `amount` and `days` in a sum, `years ÷ months`, a plain number
divided by an amount). No unit converts into another. Write both sides in the
unit the text uses; `DATE_ADD` has a component per unit, so a term in weeks
goes in `weeks:`, not `months:`. A conversion the text does not state is
judgement.

**An input in another unit than the output it reads.**

```
[U1] 'termijn' is in weeks and takes 'termijn' from wet_voorbeeld, which is in days
```

Declare the unit the source declares.

## U2: a ratio above 10 (warning)

```
[U2] definition 'tarief' is a ratio above 10, where 1 is the whole; it is probably a percentage
```

A ratio of `13.7` is 1370 percent. If the text says "13,7%", the unit is
`percentage` (and the operation that applies it `PERCENTAGE_OF`), or the value
is `0.137` as a ratio. If the number is a multiplier ("twaalf maal"), it is a
plain number without a unit. Which one is judgement when the text does not
make it obvious. A warning: the regelwerk loads either way.

## P1: a declared precision the expression cannot keep

```
[P1] output declares precision 0 and the MULTIPLY can have 4 decimals, with no ROUND, CEIL or FLOOR after it; round where the legal text says how, or declare no precision
[P1] output declares precision 0 and the DIVIDE divides with no ROUND, CEIL or FLOOR after it, so it can have any number of decimals; round where the legal text says how, or declare no precision
[P1] input declares precision 0 and 'aandeel' from wet_voorbeeld can have 2 decimals; round where the legal text says how, or declare no precision
```

`type_spec.precision` is a claim about the decimals of every value of the
field, and the engine refuses a value with more; it never rounds to fit. The
finding sits at the first declaration too small for what reaches it.

The fix is judgement: the legal text decides between the two options in the
message.

```yaml
# the text: "... afgerond op hele centen"
- output: toeslag              # type: amount, precision: 0
  value:
    operation: ROUND
    precision: 0
    value:
      operation: MULTIPLY
      values: [$inkomen, $percentage_als_ratio]
```

Where the text prescribes no rounding, remove the `precision`. For an input,
the other option is to declare the precision the source output has.

## P2: an output that ends in an unrounded division (warning)

```
[P2] the output ends in a division with no ROUND, CEIL or FLOOR after it; the legal text usually prescribes a rounding
```

Read the article and the articles it refers to. If the text prescribes a
rounding, add it where it says. If it prescribes none, the warning stays and
the output may be a fraction such as one third; say so in your report. Never
add a rounding to silence it. A division by a written number such as `100` or
`4` counts its decimals and gets no P2.

## PrecisionExceeded (at run time)

```
output 'toeslag' of wet_voorbeeld declares precision 0 and received 83.33…
parameter 'aantal' of wet_voorbeeld declares precision 0 and received 2.5
```

The same rule as P1, for what only the values show. On an output: as P1, find
where the text rounds. On an input or parameter: the caller, a data source or
a scenario delivered more decimals than declared. Whether the data or the
declaration is wrong is judgement; the regelwerk does not round on entry.

## N2: a literal null where no absence is allowed

```
[N2] definition 'x' is null; a definition is a constant the law writes, and a constant is never absent
[N2] a literal null may only be the value of a nullable output (directly or as a branch of its IF); ...
```

A definition is a constant: give it the value the text states, or remove it
and model the absence where it occurs. A literal `null` goes only into an
output declared `nullable: true`, or as an element of a `LIST` or `RECORD`.
Whether the output may be absent is what the text says about the case where
nothing applies.

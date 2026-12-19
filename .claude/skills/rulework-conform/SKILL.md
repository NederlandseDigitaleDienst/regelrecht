---
name: rulework-conform
description: >
  Makes an existing regelwerk conform to RFC-055 (operations per type, amounts,
  units, precision) when the engine refuses it or warns: a typecheck finding
  T4, T6, U1, U2, P1, P2 or N2 from `just validate`, the editor or a load
  error, a `PrecisionExceeded` at run time, a "which schema v0.9.0 introduced"
  load error, or moving a regelwerk to schema v0.9.0.
allowed-tools: Read, Edit, Bash, Grep, Glob
user-invocable: true
---

# Rulework conform

RFC-055 (`docs/src/content/rfcs/rfc-055.md`) gave every operation a closed list
of signatures, made money the type `amount` and checks a declared `precision`.
Its rules hold for every regelwerk the engine loads, whatever `$schema` it
names, so a regelwerk that ran before can now be refused. There is no upgrader:
the finding says what is wrong, and you fix the regelwerk by hand. The rules
themselves are in `docs/src/content/docs/concepts/law-format.md`, under Type
Specifications and Rounding and precision; this skill is how to act on them.

A regelwerk transcribes a legal text. Every fix keeps the outcome the text
prescribes: a fix that changes a calculated amount, or adds a rounding the text
does not state, is a modelling decision and goes to a human (see Judgement
below).

## Steps

1. **Collect the findings.** Run `just validate <file>` (or `just validate-demo`
   for the demo corpus). A finding prints as

   ```
   FAIL: <file>: typecheck: article <n> <place>: [<rule>] <message>
   WARN: <file>: typecheck: article <n> <place>: [<rule>] <message>
   ```

   where `<place>` is `output 'x'`, `input 'x'`, `parameter 'x'`,
   `definition 'x'` or `action <n>`. `FAIL` refuses the regelwerk; only U2 and
   P2 are `WARN`. At load the engine returns the same findings as a
   `TypeCheck` error, and the editor shows them on the row they name. A
   `PrecisionExceeded` comes only from a run: a scenario, the editor or an API
   call. Also run `just bdd` (or `just bdd-demo`) now and keep the result: it
   is the baseline step 5 compares against. Done when you have the full list,
   not the first finding, and the baseline.

2. **Classify each finding** with `findings.md` in this skill directory, which
   has per rule what it means, how to read the message and the usual fix.
   Each finding is either *mechanical* (one fix, the outcome cannot change) or
   *judgement* (the fix depends on what the legal text says). Done when every
   finding has one of the two labels.

3. **Fix the mechanical ones** in the YAML. One excess or mismatch is usually
   one finding at the first declaration too small for it, so a fix can also
   clear findings further down: re-run after each article rather than fixing
   the whole list blind.

4. **Bring the judgement ones to a human**, each with the article text, the
   finding, the options and your recommendation. Do not pick one yourself.

5. **Re-run** `just validate <file>` until it prints no `FAIL` for the file,
   then `just bdd` (the law-validation scenarios next to the regelwerk). An
   outcome in a scenario that moved is a sign that a "mechanical" fix was not
   one: undo it and treat it as judgement. Done when validate has no `FAIL`,
   every remaining `WARN` is either fixed or listed in your report with the
   reason it stays, and the BDD results match the baseline you took before
   the first edit.

A regelwerk that another one reads can make that one fail: an output you turn
from `number` into `amount` gives a T4 on every input elsewhere that reads it
as `number`. Search the corpus for the output's name (`source.output`) and fix
the readers in the same change.

## Judgement

These need a human, because the regelwerk cannot tell you the answer:

- **Which rounding the text prescribes** (P1, P2, `PrecisionExceeded`). Add
  `ROUND`, `CEIL` or `FLOOR` only where the legal text says to round, with the
  direction and the precision it states ("naar beneden afgerond op hele
  euro's" is `FLOOR` with `precision: -2` on an amount). Where the text says
  nothing, the field declares no `precision` and the P2 warning stays.
- **Whether a number is money, a share or a count.** A bare `2500` beside an
  amount: is the text "€ 25" (`2500`, `type: amount`) or "€ 2.500"
  (`250000`)? A share of `13.7`: a percentage (`unit: percentage`) or a ratio
  that is really 1370 percent?
- **A number in a unit that counts something else.** Days times hours per day
  is a number of hours, and hours are not a unit. The table makes the product
  `days`, which the output refuses. The usual fix divides the days by a
  definition of `1` in `days` first, so the count is plain (see U1 in
  `findings.md`); whether the output then means what the text means is the
  human's call.
- **One value or a list.** An `IN` over a value that is not an array, or a
  definition list with elements of two types (`['1051', 1051]`): is the field
  one code or several, and is a code text or a number?
- **A value delivered in euros or with more decimals** by a data source or a
  caller. The conversion belongs where the value enters, not in the
  regelwerk, so the fix is outside the file.

## Moving a regelwerk to schema v0.9.0

A regelwerk stays on its schema version and moves only when it needs something
v0.9.0 adds: the operation `PERCENTAGE_OF`, or a `type_spec` on an open term or
on a property of a projection's state. Dropping `unit: eurocent` is no reason
to move: `type: amount` without a unit is right on every version, and on an
older version `unit: eurocent` on an amount is accepted and ignored.

The engine refuses the v0.9.0 constructs in a file that names an older
version:

```
law '<id>' article <n>: action for output 'x' has a PERCENTAGE_OF, which schema v0.9.0 introduced; declare v0.9.0 or later
law '<id>' article <n>: open term 'x' has a type_spec, which schema v0.9.0 introduced; declare v0.9.0 or later
law '<id>' article <n>: state property 'x' has a type_spec, which schema v0.9.0 introduced; declare v0.9.0 or later
```

Either move the file, or write it without the construct (an older file keeps
`MULTIPLY` with the share as a `ratio`). To move a file, do all of these in one
edit, then `just validate` it:

1. Set `$schema` to the v0.9.0 URL,
   `https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-vX.Y.Z/schema/vX.Y.Z/schema.json`
   with `X.Y.Z` = `0.9.0`. Not v0.10.0: that version also rewrites every hook
   (RFC-062), which these steps do not cover.
2. Drop `unit: eurocent` from every `type: amount`. An amount declares no unit
   in v0.9.0. A `number` with `unit: eurocent` (read as an amount on older
   versions) becomes `type: amount` without a unit.
3. `unit: euro` is already refused on every version (U1). The field becomes
   `type: amount`, and a value written in the file is multiplied by 100.
4. A unit sits only on a `type: number`. A unit on an `amount`, `string` or
   any other type is refused.
5. Every entry in `definitions` is a bare value that is not a mapping, or a
   mapping with `value` and optionally `type`, `type_spec` and `description`.
   Any other key (a misspelled `typ`, a `unit` beside `value`) is refused, and
   a bare mapping is wrapped in `value:`.
6. `type_spec` takes only `unit`, `precision`, `min`, `max`, `enum`,
   `enum_labels` and `item_type`.

```yaml
# before (v0.8.x)
definitions:
  drempel:
    value: 2500000
    type: amount
    type_spec:
      unit: eurocent
  premie_tarief:
    value: 6.5
    unit: percentage          # silently ignored before v0.9.0

# after (v0.9.0)
definitions:
  drempel:
    value: 2500000
    type: amount
  premie_tarief:
    value: 6.5
    type: number
    type_spec:
      unit: percentage
```

The schema text for each of these is in `schema/v0.9.0/schema.json`
(`type_spec`, `definitions`).

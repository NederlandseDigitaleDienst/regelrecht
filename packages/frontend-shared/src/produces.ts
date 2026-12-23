/**
 * The acts performed under a law article. From schema v0.10.0 they are
 * `execution.acts`, always a list, each act naming its `kind` (RFC-062).
 * Before it they are `execution.produces`, in either form that schema
 * allows: one object, the form most laws use, or a list of produced items,
 * such as an application and the decision on it (schema v0.8.1, RFC-045). A
 * list item says what it is with `type`: a submission kind (`AANVRAAG`) or a
 * legal character (`BESCHIKKING`). The object form says it with
 * `submission.kind` and `legal_character`. Readers go through these helpers
 * so no form is missed: `actsOf` reads either key.
 */

/**
 * The kinds a list item's `type` names that this module reads as a
 * submission; any other is read as a legal character. In the engine the role
 * of an item follows from the transitions of its procedure (schema v0.10.0,
 * RFC-062), and no list says it. These helpers read YAML without an engine,
 * to show and edit it, so they keep this reading of the kinds the Awb uses.
 */
export const SUBMISSION_KINDS: readonly string[] = ['AANVRAAG', 'BEZWAAR', 'BEROEP'];

/**
 * One produced item, in either form. The list form names what it is with
 * `type`; the object form with `legal_character` and `submission.kind`. The
 * other fields (`variant`, `procedure`, ...) are carried as written. Schema
 * v0.10.0 renames one (RFC-062): `variant` says what `decision_type` says in
 * an earlier version. `procedure` is the label that puts items of several
 * articles in one procedure; `procedure_id`, which named a procedure before
 * v0.10.0, is gone.
 * Read from YAML, so nothing here is validated beyond what the helpers check.
 */
export interface ProducedItem {
  /** The kind of act, under `acts` (schema v0.10.0, RFC-062). */
  kind?: string;
  /** The kind, under `produces` up to schema v0.9.0. */
  type?: string;
  legal_character?: string;
  submission?: { kind?: string };
  /** A name, or `$<output>`: a string output that holds the name. */
  variant?: string;
  decision_type?: string;
  procedure?: string;
  procedure_id?: string;
  [field: string]: unknown;
}

/** `execution.acts` or `execution.produces` as written: one object, a list, or absent. */
export type Produces = ProducedItem | ProducedItem[] | null | undefined;

/** The part of an execution that holds its acts, under either key. */
export interface ActsHolder {
  acts?: ProducedItem[] | null;
  produces?: Produces;
}

/**
 * The acts of `execution` as written: `acts` from schema v0.10.0, or
 * `produces` before it (RFC-062).
 */
export function actsOf(execution: ActsHolder | null | undefined): Produces {
  return execution?.acts ?? execution?.produces;
}

/** The key `execution` holds its acts under, or `null` when it has none. */
export function actsKeyOf(execution: ActsHolder | null | undefined): 'acts' | 'produces' | null {
  if (execution?.acts != null) return 'acts';
  if (execution?.produces != null) return 'produces';
  return null;
}

/**
 * A fact an article declares: something someone records and the engine
 * cannot compute. Up to schema v0.9.0 an entry of `requires`; from v0.10.0
 * an act of a declared kind (RFC-062), which [`factsOf`] derives with the
 * shape of such an entry, named by its kind.
 */
export interface Fact {
  fact?: string;
  kind?: string;
  parameters?: string[];
  effects?: unknown[];
  when?: string;
  /** Up to v0.9.0: the fact it waits for (RFC-061). */
  after?: string;
  /** Who records it, on the entry up to v0.9.0, on the act or its kind from v0.10.0. */
  competent_authority?: unknown;
  [field: string]: unknown;
}

/**
 * An entry under `act_kinds` (schema v0.10.0, RFC-062): `kind` declares a
 * kind by its short name; `extends` only adds variants to a kind and
 * declares none.
 */
interface ActKind {
  kind?: string;
  extends?: string;
  competent_authority?: unknown;
}

/** The part of a machine-readable section that holds its facts, in either version. */
export interface FactsHolder {
  requires?: Fact[] | null;
  act_kinds?: ActKind[] | null;
  execution?: (ActsHolder & { output?: unknown[] | null }) | null;
}

/** The short name of a kind, without the `<law>#` of its full name. */
export const shortKind = (kind: string): string => kind.slice(kind.lastIndexOf('#') + 1);

/**
 * The facts an article declares: the entries of `requires` up to schema
 * v0.9.0, or from v0.10.0 the acts that are facts (RFC-062), each named by
 * its short kind, as the engine names them (`<law>#<article>#<KIND>`):
 *
 * - an item that is a duty (`required_when`) or names who performs it
 *   (`competent_authority`, on the item or on its kind where this article
 *   declares it), and every item of an article that computes no output;
 * - every kind the article declares that no item of the article has, which
 *   a cell records by its kind alone. A kind the article also computes is
 *   no fact. The cell also refuses a kind that another regelwerk performs
 *   as a decision or a submission, which this article alone cannot show.
 *
 * An empty list when the section declares none.
 */
export function factsOf(section: FactsHolder | null | undefined): Fact[] {
  if (section?.requires) return section.requires;
  const kinds = (section?.act_kinds ?? []).filter(
    (k): k is ActKind & { kind: string } => typeof k.kind === 'string',
  );
  const items = section?.execution?.acts ?? [];
  if (kinds.length === 0 && items.length === 0) return [];
  const declared = (kind: string) => kinds.find((k) => k.kind === shortKind(kind));
  const computes = (section?.execution?.output ?? []).length > 0;
  const facts: Fact[] = items
    .filter(
      (i) =>
        !computes ||
        i.required_when != null ||
        i.competent_authority != null ||
        declared(String(i.kind ?? ''))?.competent_authority != null,
    )
    .map((i) => {
      const kind = String(i.kind ?? '');
      return {
        fact: shortKind(kind),
        kind,
        parameters: i.parameters as string[] | undefined,
        effects: i.effects as unknown[] | undefined,
        when: i.required_when as string | undefined,
        competent_authority: i.competent_authority ?? declared(kind)?.competent_authority,
      };
    });
  for (const k of kinds) {
    if (items.some((i) => shortKind(String(i.kind ?? '')) === k.kind)) continue;
    facts.push({ fact: k.kind, kind: k.kind, competent_authority: k.competent_authority });
  }
  return facts;
}

/** The decision in the object form's terms, as `decisionOf` returns it. */
export interface Decision {
  legal_character: string;
  /**
   * The variant, as `variant` (schema v0.10.0) or `decision_type` says it.
   * A variant that follows from an output gives its variants joined with
   * " / ", or nothing for `$<output>`, whose variants are not written down.
   */
  variant: string | undefined;
  decision_type: string | undefined;
}

/** Every produced item, in the order written: one for the object form. */
export function producedItems(produces: Produces): ProducedItem[] {
  if (produces == null) return [];
  return Array.isArray(produces) ? produces : [produces];
}

/** The kind of a list item: `kind` under `acts`, `type` under `produces`. */
export function kindOf(item: ProducedItem | null | undefined): string | undefined {
  const kind = item?.kind ?? item?.type;
  return typeof kind === 'string' ? kind : undefined;
}

/** Whether `item` is a list item (it has a `kind` or `type`), not the object form. */
export function isListItem(item: ProducedItem | null | undefined): item is ProducedItem {
  return kindOf(item) !== undefined;
}

/**
 * The legal character of `item`, or `null` when it gives none. From schema
 * v0.10.0 an act gives it beside its kind (`kind: BESLUIT`, `legal_character:
 * BESCHIKKING`, RFC-062), and an act without one has none: a hand-out or a
 * dispatch is no decision. Up to v0.9.0 a list item's `type` names the legal
 * character unless it is a submission kind.
 */
export function legalCharacterOf(item: ProducedItem | null | undefined): string | null {
  if (item == null) return null;
  if (item.kind !== undefined) return item.legal_character ?? null;
  const kind = kindOf(item);
  if (kind !== undefined) return SUBMISSION_KINDS.includes(kind) ? null : (item.legal_character ?? kind);
  return item.legal_character ?? null;
}

/** The kind of submission `item` establishes, or `null`. */
export function submissionKindOf(item: ProducedItem | null | undefined): string | null {
  if (item == null) return null;
  const kind = kindOf(item);
  if (kind !== undefined) return SUBMISSION_KINDS.includes(kind) ? kind : null;
  return item.submission?.kind ?? null;
}

/**
 * The decision the article produces, as written: in a list the item with a
 * decision `type`; the object form is the decision itself. `null` when there
 * is none. Read its legal character with `legalCharacterOf`.
 */
export function producedDecision(produces: Produces): ProducedItem | null {
  if (produces == null) return null;
  if (!Array.isArray(produces)) return produces;
  return produces.find((p) => legalCharacterOf(p) != null) ?? null;
}

/** The item that establishes a submission, or `null`. */
export function producedSubmission(produces: Produces): ProducedItem | null {
  return producedItems(produces).find((p) => submissionKindOf(p) != null) ?? null;
}

/**
 * The decision in the object form's terms, whatever form it was written in:
 * `{ legal_character, variant, decision_type }`, or `null` when the
 * article takes no decision. For readers that show or test the decision.
 */
export function decisionOf(produces: Produces): Decision | null {
  const decision = producedDecision(produces);
  const legalCharacter = legalCharacterOf(decision);
  if (decision == null || legalCharacter == null) return null;
  return {
    legal_character: legalCharacter,
    variant: variantName(decision.variant) ?? decision.decision_type,
    decision_type: decision.decision_type,
  };
}

/**
 * `produces` with one field of its decision set to `data`, or cleared when
 * `data` is `null`, as the editor's dropdowns patch it; `undefined` when
 * nothing is left, so no bare `produces: {}` reaches the YAML. Does not
 * mutate `produces`.
 *
 * In a `produces` list the field belongs to the decision item, and
 * `legal_character` is that item's `type`. Setting a legal character on a
 * list without a decision adds one, and clearing it removes the item, which
 * is nothing without a type. Any other field of a list without a decision is
 * left alone: there is no decision to hold it yet.
 *
 * Under `acts` (schema v0.10.0, `asActs`) the list is the only form, and a
 * legal character stands beside the kind (RFC-062): it is the decision's own
 * `legal_character`, a new decision is a `BESLUIT`, and clearing the field
 * leaves the act.
 */
export function withDecisionField(
  produces: Produces,
  key: string,
  data: unknown,
  asActs = false,
): ProducedItem | ProducedItem[] | undefined {
  if (asActs) return withActField(producedItems(produces), key, data);
  if (!Array.isArray(produces)) {
    const next: ProducedItem = { ...(produces ?? {}) };
    if (data == null) delete next[key];
    else next[key] = data;
    return Object.keys(next).length > 0 ? next : undefined;
  }
  const field = key === 'legal_character' ? 'type' : key;
  const list = produces.map((item) => ({ ...item }));
  let target = producedDecision(list);
  if (!target) {
    if (data == null || field !== 'type') return produces;
    target = {};
    list.push(target);
  }
  if (data == null) delete target[field];
  else target[field] = data;
  const kept = target.type == null ? list.filter((item) => item !== target) : list;
  return kept.length > 0 ? kept : undefined;
}

/** As `withDecisionField`, for a list under `acts`. */
function withActField(acts: ProducedItem[], key: string, data: unknown): ProducedItem[] | undefined {
  const list = acts.map((item) => ({ ...item }));
  let target = producedDecision(list);
  if (!target) {
    if (data == null || key !== 'legal_character') return acts.length > 0 ? acts : undefined;
    target = { kind: 'BESLUIT' };
    list.push(target);
  }
  if (data == null) delete target[key];
  else target[key] = data;
  return list;
}

/**
 * The variant of an item as text: its name, and `undefined` for
 * `$<output>` or none.
 */
export function variantName(variant: ProducedItem['variant']): string | undefined {
  if (variant == null || variant.startsWith('$')) return undefined;
  return variant;
}

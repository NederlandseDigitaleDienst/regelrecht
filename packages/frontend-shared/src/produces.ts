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
 * of an item follows from the template of its procedure (schema v0.10.0,
 * RFC-062), and no list says it. These helpers read YAML without an engine,
 * to show and edit it, so they keep this reading of the kinds the Awb uses.
 */
export const SUBMISSION_KINDS: readonly string[] = ['AANVRAAG', 'BEZWAAR', 'BEROEP'];

/**
 * One produced item, in either form. The list form names what it is with
 * `type`; the object form with `legal_character` and `submission.kind`. The
 * other fields (`variant`, `procedure`, `template`, ...) are carried as
 * written. Schema v0.10.0 renames two (RFC-062): `variant` says what
 * `decision_type` says in an earlier version, and `template` what
 * `procedure_id` says there. `procedure` is the label that puts items of
 * several articles in one procedure.
 * Read from YAML, so nothing here is validated beyond what the helpers check.
 */
/**
 * A variant that follows from an output (schema v0.10.0, RFC-062): each
 * value of `output`, written as text, maps to a variant.
 */
export interface VariantCases {
  output: string;
  cases: Record<string, string>;
}

export interface ProducedItem {
  /** The kind of act, under `acts` (schema v0.10.0, RFC-062). */
  kind?: string;
  /** The kind, under `produces` up to schema v0.9.0. */
  type?: string;
  legal_character?: string;
  submission?: { kind?: string };
  /** A name, `$<output>`, or the cases of an output. */
  variant?: string | VariantCases;
  decision_type?: string;
  procedure?: string;
  template?: string;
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

/** The part of a machine-readable section that holds its facts, under either key. */
export interface FactsHolder<F = Record<string, unknown>> {
  facts?: F[] | null;
  requires?: F[] | null;
}

/**
 * The entries of `facts` from schema v0.10.0, or `requires` before it
 * (RFC-062); an empty list when the section declares none.
 */
export function factsOf<F>(section: FactsHolder<F> | null | undefined): F[] {
  return section?.facts ?? section?.requires ?? [];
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
  /** The template, as `template` (schema v0.10.0) or `procedure_id` says it. */
  template: string | undefined;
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
 * The legal character of `item`, or `null` when it is no decision. From
 * schema v0.10.0 a list item gives it beside its kind (`type: BESLUIT`,
 * `legal_character: BESCHIKKING`, RFC-062); an item without one, and every
 * item of an earlier version, is read by its `type`.
 */
export function legalCharacterOf(item: ProducedItem | null | undefined): string | null {
  if (item == null) return null;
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
 * `{ legal_character, variant, decision_type, template }`, or `null` when the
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
    template: decision.template ?? decision.procedure_id,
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
 * The variant of an item as text: its name; for one that follows from an
 * output with cases, the variants those give, joined with " / "; and
 * `undefined` for `$<output>` or none.
 */
export function variantName(variant: ProducedItem['variant']): string | undefined {
  if (variant == null) return undefined;
  if (typeof variant === 'string') return variant.startsWith('$') ? undefined : variant;
  const names = [...new Set(Object.values(variant.cases ?? {}))];
  return names.length > 0 ? names.join(' / ') : undefined;
}

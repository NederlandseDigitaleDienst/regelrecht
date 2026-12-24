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
 * The kinds a list item's `type` under `produces` names as a submission,
 * below schema v0.10.0; any other is read as a legal character. It mirrors
 * the engine's reading of that version (`LEGACY_SUBMISSION_KINDS`). From
 * v0.10.0 the transitions say which act is a submission, and no list does
 * ([`submissionKindOf`], RFC-062).
 */
const LEGACY_SUBMISSION_KINDS: readonly string[] = ['AANVRAAG', 'BEZWAAR', 'BEROEP'];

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
 * One transition between kinds of act (`procedure_transitions`, schema
 * v0.10.0, RFC-062): an act of `from` may be followed by an act of `to`.
 */
export interface Transition {
  from?: { kind?: string; variant?: string } | null;
  to?: { kind?: string; variant?: string } | null;
}

/** The short name of a kind, without the `<law>#` of its full name. */
export const shortKind = (kind: string): string => kind.slice(kind.lastIndexOf('#') + 1);

/**
 * A kind as `lawId` names it, in full: a full name as written, a short name
 * as the kind of `lawId` itself. `BESLUIT` in a rulework that declares its
 * own BESLUIT is that rulework's kind, not the Awb's.
 */
export function fullKind(kind: string, lawId: string): string {
  return kind.includes('#') ? kind : `${lawId}#${kind}`;
}

/** The rulework that declares the kind `kind`, a full name (see `fullKind`). */
export function kindOwner(kind: string): string {
  return kind.slice(0, kind.lastIndexOf('#'));
}

/**
 * The kind a new decision gets under `acts` (schema v0.10.0): a BESLUIT as
 * the Awb declares it, with the decision's legal character beside it
 * (RFC-062).
 */
export const DECISION_KIND = 'algemene_wet_bestuursrecht#BESLUIT';

/** The transitions of `sections`, each a machine-readable section, in order. */
export function transitionsOf(
  sections: Iterable<{ procedure_transitions?: Transition[] | null } | null | undefined>,
): Transition[] {
  const all: Transition[] = [];
  for (const section of sections) all.push(...(section?.procedure_transitions ?? []));
  return all;
}

/**
 * Something an article records rather than computes, named as the engine
 * addresses it (`<law>#<article>#<name>`). Up to schema v0.9.0 an entry of
 * `requires`, named by its `fact`; from v0.10.0 an act that lists no
 * `outputs` and is no submission, or a kind the article declares and no act
 * of it performs, each named by its short kind (RFC-062).
 */
export interface RecordedAct {
  name: string;
  kind?: string;
  parameters?: string[];
  effects?: unknown[];
}

/**
 * An entry under `act_kinds` (schema v0.10.0, RFC-062): `kind` declares a
 * kind by its short name; `extends` only adds variants to a kind and
 * declares none.
 */
interface ActKind {
  kind?: string;
  extends?: string;
}

/** The part of a machine-readable section that holds what it records, in either version. */
export interface RecordsHolder {
  requires?: { fact?: string; kind?: string; parameters?: string[]; effects?: unknown[] }[] | null;
  act_kinds?: ActKind[] | null;
  execution?: ActsHolder | null;
}

/**
 * What an article records rather than computes ([`RecordedAct`]). From
 * schema v0.10.0 an act computes exactly the outputs it lists, so an act
 * without `outputs` records what is given; a submission lists none either,
 * and which act is one the `transitions` say ([`submissionKindOf`]). A kind
 * the article declares that no act of it performs is recorded by its kind
 * alone. Up to v0.9.0 the entries of `requires` that name a fact. An empty
 * list when the section records nothing.
 */
export function recordedActsOf(
  section: RecordsHolder | null | undefined,
  transitions: readonly Transition[] = [],
): RecordedAct[] {
  if (section?.requires) {
    return section.requires
      .filter((r): r is typeof r & { fact: string } => typeof r.fact === 'string')
      .map((r) => ({ name: r.fact, kind: r.kind, parameters: r.parameters, effects: r.effects }));
  }
  const items = section?.execution?.acts ?? [];
  const recorded: RecordedAct[] = items
    .filter((i) => i.outputs == null && submissionKindOf(i, transitions, items) == null)
    .map((i) => {
      const kind = String(i.kind ?? '');
      return {
        name: shortKind(kind),
        kind,
        parameters: i.parameters as string[] | undefined,
        effects: i.effects as unknown[] | undefined,
      };
    });
  for (const k of section?.act_kinds ?? []) {
    if (typeof k.kind !== 'string') continue;
    if (items.some((i) => shortKind(String(i.kind ?? '')) === k.kind)) continue;
    recorded.push({ name: k.kind, kind: k.kind });
  }
  return recorded;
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
  if (kind !== undefined) return LEGACY_SUBMISSION_KINDS.includes(kind) ? null : (item.legal_character ?? kind);
  return item.legal_character ?? null;
}

/**
 * The kind of submission `item` establishes, or `null`. Under `acts`
 * (schema v0.10.0) an act is a submission when a transition leads from its
 * kind to the kind of another act among `items`, as from an application to
 * the decision on it (RFC-062), as the engine reads `leads_on`. A `variant`
 * on the transition is a condition on the edge, as in the engine, so it does
 * not decide whether the act leads on. Under `produces` its `type` names a
 * submission kind of that version, and the object form says it with
 * `submission.kind`.
 *
 * Limit: only `items`, the acts of one article, are looked at, and the
 * `article` of a transition's `from` and `to` is not compared, because the
 * transitions come without the article and rulework they are written in. A
 * submission that a transition joins to a decision in another article is
 * therefore not recognized here; the engine composes that procedure.
 */
export function submissionKindOf(
  item: ProducedItem | null | undefined,
  transitions: readonly Transition[] = [],
  items: readonly ProducedItem[] = [],
): string | null {
  if (item == null) return null;
  if (typeof item.kind === 'string') {
    const own = shortKind(item.kind);
    const others = new Set(
      items
        .map((i) => (typeof i.kind === 'string' ? shortKind(i.kind) : null))
        .filter((k): k is string => k != null && k !== own),
    );
    const leadsOn = transitions.some((t) => {
      const from = t.from?.kind;
      const to = t.to?.kind;
      return (
        typeof from === 'string' &&
        typeof to === 'string' &&
        shortKind(from) === own &&
        others.has(shortKind(to))
      );
    });
    return leadsOn ? item.kind : null;
  }
  const kind = kindOf(item);
  if (kind !== undefined) return LEGACY_SUBMISSION_KINDS.includes(kind) ? kind : null;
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

/**
 * The item that establishes a submission, or `null`; under `acts` as the
 * `transitions` say ([`submissionKindOf`]).
 */
export function producedSubmission(
  produces: Produces,
  transitions: readonly Transition[] = [],
): ProducedItem | null {
  const items = producedItems(produces);
  return items.find((p) => submissionKindOf(p, transitions, items) != null) ?? null;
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
 * `legal_character`, and clearing the field leaves the act. Setting it again
 * finds that act by its kind, so the article keeps one. A new decision is
 * the Awb's BESLUIT ([`DECISION_KIND`]), written in full, or short in the
 * rulework `lawId` that declares it.
 */
export function withDecisionField(
  produces: Produces,
  key: string,
  data: unknown,
  asActs = false,
  lawId = '',
): ProducedItem | ProducedItem[] | undefined {
  if (asActs) return withActField(producedItems(produces), key, data, lawId);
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

/** As `withDecisionField`, for a list under `acts` in the rulework `lawId`. */
function withActField(acts: ProducedItem[], key: string, data: unknown, lawId: string): ProducedItem[] | undefined {
  const list = acts.map((item) => ({ ...item }));
  // A decision whose legal character was cleared is still an act of a
  // BESLUIT, the Awb's or the rulework's own; it is that act that gets the
  // field again. The kind compares by its short name, as the loader's
  // `two_of_a_kind` does, so the article keeps one.
  let target =
    producedDecision(list) ??
    list.find((item) => typeof item.kind === 'string' && shortKind(item.kind) === shortKind(DECISION_KIND)) ??
    null;
  if (!target) {
    if (data == null || key !== 'legal_character') return acts.length > 0 ? acts : undefined;
    target = { kind: kindOwner(DECISION_KIND) === lawId ? shortKind(DECISION_KIND) : DECISION_KIND };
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

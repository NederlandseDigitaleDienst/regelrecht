/**
 * The variants of an act a rulework on schema v0.10.0 may name (RFC-062).
 *
 * From v0.10.0 a rulework names a variant short only when it declares that
 * variant itself, under `machine_readable.act_kinds[].variants` in one of its
 * articles. A variant another rulework declares is written in full, as
 * `<$id>#NAME`. Either way the variant must be declared for the act's kind:
 * the loader refuses a short name the rulework does not declare, and a
 * variant its owner does not declare for that kind.
 */
import type { LawDocument } from './lawFormat';

/** An article, as far as its declared kinds go. */
type DeclaringArticle = { machine_readable?: { [key: string]: unknown } | null };

/** The rulework that declares the variants of a BESLUIT. */
export const AWB_ID = 'algemene_wet_bestuursrecht';

/** The kind, by its short name, the Awb variants belong to. */
const AWB_KIND = 'BESLUIT';

/**
 * The variants the Awb declares under BESLUIT: BELEIDSREGEL and AFWIJZING
 * (article 1:3), GOEDKEURING (article 10:25). `actVariants.test.ts` checks
 * this list against the Awb in the corpus.
 */
export const AWB_VARIANTS: readonly string[] = ['AFWIJZING', 'BELEIDSREGEL', 'GOEDKEURING'];

/**
 * A kind as `lawId` names it, in full: a full name as written, a short name
 * as the kind of `lawId` itself. `BESLUIT` in a rulework that declares its
 * own BESLUIT is that rulework's kind, not the Awb's.
 */
export function fullKind(kind: string, lawId: string): string {
  return kind.includes('#') ? kind : `${lawId}#${kind}`;
}

/**
 * The variants one article of the rulework `lawId` declares under the kind
 * `kind` (a full name, see `fullKind`), whether the entry declares that kind
 * (`kind`) or adds variants to one (`extends`).
 */
export function declaredIn(article: DeclaringArticle | null | undefined, kind: string, lawId: string): string[] {
  const kinds = article?.machine_readable?.act_kinds;
  if (!Array.isArray(kinds)) return [];
  return kinds.flatMap((entry: unknown) => {
    if (entry === null || typeof entry !== 'object') return [];
    const { kind: declared, extends: extended, variants } = entry as {
      kind?: unknown;
      extends?: unknown;
      variants?: unknown;
    };
    const entryKind = extended ?? declared;
    if (typeof entryKind !== 'string' || fullKind(entryKind, lawId) !== kind) return [];
    return Array.isArray(variants) ? variants.filter((v): v is string => typeof v === 'string') : [];
  });
}

/**
 * The variants an act of kind `kind` in a rulework may name, in the form it
 * must write them: the variants the rulework declares for that same kind,
 * short, then for the Awb's BESLUIT the Awb's variants, in full. Kinds are
 * compared by their full names, so a rulework's own BESLUIT, or the BESLUIT
 * of a third rulework, gets no Awb variant. `extra` is an article that may
 * hold edits the law does not show yet; its declarations count as well. An
 * act without a kind gets no variants.
 */
export function variantOptions(
  law: LawDocument | null | undefined,
  kind: string | null | undefined,
  extra?: DeclaringArticle | null,
): string[] {
  if (!kind) return [];
  const lawId = law?.$id ?? '';
  const full = fullKind(kind, lawId);
  const own = [...(law?.articles ?? []), extra].flatMap((a) => declaredIn(a, full, lawId));
  const isAwb = lawId === AWB_ID;
  const awb = full === `${AWB_ID}#${AWB_KIND}`
    ? AWB_VARIANTS.map((v) => (isAwb ? v : `${AWB_ID}#${v}`))
    : [];
  return [...new Set([...own, ...awb])];
}

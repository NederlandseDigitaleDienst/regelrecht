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
import { shortKind } from '@regelrecht/frontend-shared/produces';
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
 * The variants one article declares under the kind `kind` (a short name),
 * whether the entry declares that kind or extends another rulework's.
 */
export function declaredIn(article: DeclaringArticle | null | undefined, kind: string): string[] {
  const kinds = article?.machine_readable?.act_kinds;
  if (!Array.isArray(kinds)) return [];
  return kinds.flatMap((entry: unknown) => {
    if (entry === null || typeof entry !== 'object') return [];
    const { kind: entryKind, variants } = entry as { kind?: unknown; variants?: unknown };
    if (typeof entryKind !== 'string' || shortKind(entryKind) !== kind) return [];
    return Array.isArray(variants) ? variants.filter((v): v is string => typeof v === 'string') : [];
  });
}

/**
 * The variants an act of kind `kind` in a rulework may name, in the form it
 * must write them: the variants the rulework declares for that kind, short,
 * then for a BESLUIT the Awb's, in full. `extra` is an article that may hold
 * edits the law does not show yet; its declarations count as well. An act
 * without a kind gets no variants.
 */
export function variantOptions(
  law: LawDocument | null | undefined,
  kind: string | null | undefined,
  extra?: DeclaringArticle | null,
): string[] {
  if (!kind) return [];
  const short = shortKind(kind);
  const own = [...(law?.articles ?? []), extra].flatMap((a) => declaredIn(a, short));
  const isAwb = law?.$id === AWB_ID;
  const awb = short === AWB_KIND ? AWB_VARIANTS.map((v) => (isAwb ? v : `${AWB_ID}#${v}`)) : [];
  return [...new Set([...own, ...awb])];
}

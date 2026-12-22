/**
 * The variants of an act a rulework on schema v0.10.0 may name (RFC-062).
 *
 * From v0.10.0 a rulework names a variant short only when it declares that
 * variant itself, under `machine_readable.act_kinds[].variants` in one of its
 * articles. A variant another rulework declares is written in full, as
 * `<$id>#NAME`; the loader refuses a short name the rulework does not declare.
 */
import type { LawDocument } from './lawFormat';

/** An article, as far as its declared kinds go. */
type DeclaringArticle = { machine_readable?: { [key: string]: unknown } | null };

/** The rulework that declares the variants every decision can take. */
export const AWB_ID = 'algemene_wet_bestuursrecht';

/**
 * The variants the Awb declares: BELEIDSREGEL and AFWIJZING under BESLUIT
 * (article 1:3), GOEDKEURING (article 10:25).
 */
export const AWB_VARIANTS: readonly string[] = ['AFWIJZING', 'BELEIDSREGEL', 'GOEDKEURING'];

/** The variants one article declares, under any kind, its own or another's. */
function declaredIn(article: DeclaringArticle | null | undefined): string[] {
  const kinds = article?.machine_readable?.act_kinds;
  if (!Array.isArray(kinds)) return [];
  return kinds.flatMap((entry: unknown) => {
    const variants = entry !== null && typeof entry === 'object'
      ? (entry as { variants?: unknown }).variants
      : undefined;
    return Array.isArray(variants) ? variants.filter((v): v is string => typeof v === 'string') : [];
  });
}

/**
 * The variants a rulework may name, in the form it must write them: its own
 * declared variants short, then the Awb's in full. `extra` is an article that
 * may hold edits the law does not show yet; its declarations count as well.
 */
export function variantOptions(
  law: LawDocument | null | undefined,
  extra?: DeclaringArticle | null,
): string[] {
  const own = new Set<string>([...(law?.articles ?? []).flatMap(declaredIn), ...declaredIn(extra)]);
  const isAwb = law?.$id === AWB_ID;
  const awb = AWB_VARIANTS.map((v) => (isAwb ? v : `${AWB_ID}#${v}`));
  return [...new Set([...own, ...awb])];
}

/** A variant name split into its owner (null for a short name) and its short name. */
export function splitVariant(name: string): { owner: string | null; short: string } {
  const at = name.indexOf('#');
  return at < 0 ? { owner: null, short: name } : { owner: name.slice(0, at), short: name.slice(at + 1) };
}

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
 * The variants an act of kind `kind` in the rulework `law` may name, in the
 * form it must write them: the variants `law` declares for that kind, short,
 * then those each rulework in `loaded` declares or adds for it, in full.
 * Kinds are compared by their full names, so a rulework's own BESLUIT gets
 * no variant of the Awb's BESLUIT. `extra` is an article of `law` that may
 * hold edits the law does not show yet; its declarations count as well. An
 * act without a kind gets no variants.
 */
export function variantOptions(
  law: LawDocument | null | undefined,
  kind: string | null | undefined,
  extra?: DeclaringArticle | null,
  loaded: readonly (LawDocument | null | undefined)[] = [],
): string[] {
  if (!kind) return [];
  const lawId = law?.$id ?? '';
  const full = fullKind(kind, lawId);
  const own = [...(law?.articles ?? []), extra].flatMap((a) => declaredIn(a, full, lawId));
  const others = loaded.flatMap((other) => {
    const otherId = other?.$id;
    if (!otherId || otherId === lawId) return [];
    return (other.articles ?? []).flatMap((a) => declaredIn(a, full, otherId).map((v) => `${otherId}#${v}`));
  });
  return [...new Set([...own, ...others])];
}

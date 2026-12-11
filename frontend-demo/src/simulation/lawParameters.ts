/**
 * The tunable constants of a law: the numeric `definitions` of its articles
 * (a threshold, a rate, an amount). The simulation lets the presenter change
 * them for one run ("what if the drempelinkomen goes up?") without touching
 * the corpus: the law document is cloned with the new values and reloaded in
 * the engine for the duration of the run.
 */
import * as yaml from 'js-yaml';
import { moneyUnit } from '@regelrecht/frontend-shared';

/** The fields of a parsed law document this module reads (law-format keys). */
export interface DefinitionsDoc {
  articles?: Array<{
    number?: unknown;
    machine_readable?: { definitions?: Record<string, unknown> | null } | null;
  }> | null;
}

/** One tunable constant of a law. */
export interface OverridableDefinition {
  key: string;
  value: number;
  /** The article number that defines it, as a string ('' when it has none). */
  article: string;
  /** How it is displayed, from its declaration; see `definitionKind`. */
  kind: DefinitionKind;
}

/** Law constants changed for a run: definition key -> value. */
export type DefinitionOverrides = Record<string, number>;

/** How a definition is displayed; see `definitionKind`. */
export type DefinitionKind = 'percentage' | 'eurocent' | 'number';

/** The structured form of a definition: its value with a `type` and `type_spec` beside it. */
function isStructured(definition: unknown): definition is { value: unknown } {
  return typeof definition === 'object' && definition !== null && !Array.isArray(definition) && 'value' in definition;
}

/**
 * The number a definition holds, written bare (`grens: 5000`) or as the
 * `value` of the structured form (`grens: { value: 5000, type: amount }`).
 */
function numericValue(definition: unknown): number | undefined {
  const value = isStructured(definition) ? definition.value : definition;
  return typeof value === 'number' && Number.isFinite(value) ? value : undefined;
}

/**
 * @param doc parsed law YAML
 */
export function overridableDefinitions(doc: DefinitionsDoc | null | undefined): OverridableDefinition[] {
  const out: OverridableDefinition[] = [];
  const seen = new Set<string>();
  for (const article of doc?.articles ?? []) {
    const defs = article.machine_readable?.definitions ?? {};
    for (const [key, definition] of Object.entries(defs)) {
      const value = numericValue(definition);
      if (value === undefined || seen.has(key)) continue;
      seen.add(key);
      out.push({ key, value, article: String(article.number ?? ''), kind: definitionKind(key, value, definition) });
    }
  }
  return out;
}

/**
 * A copy of the law document with `definitions` replaced by the overrides,
 * serialised as YAML for `engine.loadLaw`. Keys the law does not define are
 * ignored; a non-numeric override is ignored too.
 */
export function applyOverrides(doc: DefinitionsDoc, overrides: Record<string, unknown> | null | undefined): string {
  const copy = JSON.parse(JSON.stringify(doc)) as DefinitionsDoc;
  for (const article of copy.articles ?? []) {
    const defs = article.machine_readable?.definitions;
    if (!defs) continue;
    for (const [key, value] of Object.entries(overrides ?? {})) {
      if (!(key in defs) || numericValue(defs[key]) === undefined || typeof value !== 'number' || !Number.isFinite(value)) continue;
      // A structured definition keeps its type and unit; only the value changes.
      const definition = defs[key];
      if (isStructured(definition)) definition.value = value;
      else defs[key] = value;
    }
  }
  return yaml.dump(copy, { lineWidth: -1, noRefs: true });
}

/** Only the overrides that differ from the law's own values. */
export function effectiveOverrides(doc: DefinitionsDoc | null | undefined, overrides: Record<string, unknown> | null | undefined): DefinitionOverrides {
  const own: Record<string, number> = Object.fromEntries(overridableDefinitions(doc).map((d) => [d.key, d.value]));
  const out: DefinitionOverrides = {};
  for (const [key, value] of Object.entries(overrides ?? {})) {
    if (key in own && typeof value === 'number' && Number.isFinite(value) && value !== own[key]) out[key] = value;
  }
  return out;
}

/** The units of a share: a `ratio` (1 is the whole) or a `percentage` (in hundredths). */
const SHARE_UNITS = new Set(['ratio', 'percentage']);

/**
 * How a definition is displayed. A structured definition decides by its
 * declaration (RFC-055): `type: amount` is money in eurocents, a `ratio` or
 * `percentage` unit is a share, and anything else it declares is a plain
 * number. Only a definition without a declaration (a bare value, or a
 * structured one with neither `type` nor `type_spec.unit`) is guessed from
 * its name and magnitude.
 */
export function definitionKind(key: string, value: number, definition?: unknown): DefinitionKind {
  const declared = declaration(definition);
  if (declared) {
    // `euro` is no amount in eurocents, and the engine refuses it (RFC-055).
    if (moneyUnit(declared.type, declared.unit) === 'eurocent') return 'eurocent';
    if (typeof declared.unit === 'string' && SHARE_UNITS.has(declared.unit)) return 'percentage';
    return 'number';
  }
  return guessedKind(key, value);
}

/** The `type` and `type_spec.unit` a structured definition declares, or null when it declares neither. */
function declaration(definition: unknown): { type: unknown; unit: unknown } | null {
  if (!isStructured(definition)) return null;
  const { type, type_spec: spec } = definition as { type?: unknown; type_spec?: unknown };
  const unit = typeof spec === 'object' && spec !== null ? (spec as { unit?: unknown }).unit : undefined;
  if ((type === undefined || type === null) && (unit === undefined || unit === null)) return null;
  return { type, unit };
}

/** Guess how an undeclared definition is displayed from its name and magnitude. */
function guessedKind(key: string, value: number): DefinitionKind {
  const k = key.toLowerCase();
  if (/percentage|percent|factor|tarief_perc|_pct/.test(k)) return 'percentage';
  if (/bedrag|drempel|inkomen|premie|grens|max|min|norm|kop|toeslag|vermogen|huur|kosten|tarief|vrijstelling|franchise|uitkering/.test(k) && Number.isInteger(value) && Math.abs(value) >= 100) {
    return 'eurocent';
  }
  return 'number';
}

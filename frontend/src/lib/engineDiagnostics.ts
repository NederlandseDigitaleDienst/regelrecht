/**
 * engineDiagnostics — the engine's problems with a regelwerk, one record
 * each, and the editor's words for them.
 *
 * `loadLawWithDiagnostics` (packages/engine/src/wasm.rs) throws
 * `{ error, diagnostics }`: the sentence the engine has always given, and the
 * same problems apart, each with the article and place it is about. A load
 * that succeeds returns the warnings as the same kind of record. The
 * records are factual and in the engine's English; what the user reads is
 * written here.
 */
import type { InjectionKey } from 'vue';
import { humanizeLawId } from './lawName';
import { articleLabel, articleReference } from './articleLabel';

/** The place within an article a problem is about. */
export type DiagnosticPlace =
  | { kind: 'article' }
  | { kind: 'output'; name: string }
  | { kind: 'action'; index: number }
  | { kind: 'input'; name: string }
  | { kind: 'definition'; name: string }
  | { kind: 'parameter'; name: string }
  | { kind: 'open_term'; name: string };

/** One problem, as the engine serializes it (packages/engine/src/diagnostic.rs). */
export interface EngineDiagnostic {
  severity: 'error' | 'warning';
  kind: 'structure' | 'load_check' | 'type_check' | 'cross_law' | 'marking';
  law_id: string | null;
  article: string | null;
  place: DiagnosticPlace | null;
  position: { line: number; column: number } | null;
  rule: string | null;
  /** The construct an article flags as beyond the format, for `marking`. */
  flagged?: FlaggedFacts | null;
  message: string;
}

/** A marking in the fields the article wrote it in (schema `markings`, RFC-012). */
export interface FlaggedFacts {
  about: string;
  reason: string;
  resolution: 'operation' | 'model' | null;
  resolved_by: string | null;
}

/** A marking's fields under the editor's labels, leaving out what the article did not give. */
export function flaggedParts(flagged: FlaggedFacts): Array<{ label: string; text: string }> {
  const needed = flagged.resolution === 'operation'
    ? 'Een nieuwe bewerking in de engine'
    : flagged.resolution === 'model'
      ? 'Een nieuwe vorm in het formaat'
      : null;
  const resolvedBy = flagged.resolved_by?.trim();
  const wanted = resolvedBy && needed ? `${needed}: ${resolvedBy}` : resolvedBy || needed;
  return [
    { label: 'Waar het om gaat', text: flagged.about },
    { label: 'Waarom het niet past', text: flagged.reason },
    { label: 'Wat ervoor nodig is', text: wanted ?? '' },
  ].filter((part) => part.text.trim() !== '');
}

/** The records in whatever the engine threw; none when it threw a bare string. */
export function diagnosticsOf(thrown: unknown): EngineDiagnostic[] {
  const list = (thrown as { diagnostics?: unknown } | null)?.diagnostics;
  if (!Array.isArray(list)) return [];
  return list.filter(
    (d): d is EngineDiagnostic => !!d && typeof d === 'object' && typeof (d as EngineDiagnostic).message === 'string',
  );
}

/** The place in the editor's words: "Uitkomst hoogte", "Actie 3". */
export function placeLabel(place: DiagnosticPlace | null): string | null {
  switch (place?.kind) {
    case 'output':
      return `Uitkomst ${place.name}`;
    case 'input':
      return `Invoer ${place.name}`;
    case 'definition':
      return `Definitie ${place.name}`;
    case 'parameter':
      return `Parameter ${place.name}`;
    case 'open_term':
      return `Open term ${place.name}`;
    case 'action':
      return `Actie ${place.index}`;
    default:
      return null;
  }
}

/**
 * What each rule of the type check is about, for an author (RFC-036 for the
 * N rules, RFC-037 for T4 and T5, RFC-055 for T6, which replaces RFC-037's T1
 * to T3, for the U rules on amounts and units and for the P rules on
 * decimals; the rules themselves are in
 * packages/engine/src/typecheck.rs). The engine's message says what exactly
 * is wrong; this says what kind of mistake it is.
 */
const RULE_TEXT: Record<string, string> = {
  N1: 'Een veld dat nooit leeg is, wordt met leeg (null) vergeleken.',
  N2: 'Er staat een lege waarde (null) op een plek waar die niet mag.',
  N3: 'Een IF zonder default kan leeg uitkomen, en de uitkomst mag niet leeg zijn.',
  N4: 'Een waarde die leeg kan zijn, wordt gebruikt zonder eerst te toetsen of ze er is.',
  N5: 'Een waarde die leeg kan zijn, komt binnen op een plek die niet leeg mag zijn.',
  T4: 'De waarde heeft een ander type dan de uitkomst.',
  T5: 'De aanroep van een artikel past niet bij wat dat artikel oplevert.',
  T6: 'Een bewerking krijgt een waarde van een type waarvoor ze niet gedefinieerd is.',
  U1: 'Getallen die niet bij elkaar passen worden gecombineerd, zoals een bedrag en een gewoon getal, of maanden en dagen.',
  U2: 'Een verhouding is groter dan 10. Staat hier een percentage waar een deel van het geheel bedoeld is (0,21 in plaats van 21)?',
  P1: 'De waarde kan meer decimalen hebben dan de gedeclareerde precisie toelaat. Rond af waar de wettekst dat voorschrijft, of laat de precisie weg.',
  P2: 'De uitkomst eindigt in een deling zonder afronding. Schrijft de wettekst hier een afronding voor?',
};

/** The kind of mistake, in Dutch; null for a problem the editor has no words for yet. */
export function ruleText(diagnostic: EngineDiagnostic): string | null {
  if (diagnostic.rule && RULE_TEXT[diagnostic.rule]) return RULE_TEXT[diagnostic.rule] ?? null;
  if (diagnostic.kind === 'structure') return 'De tekst kan niet als regelwerk worden gelezen.';
  return null;
}

/** The distinct articles the records name, in the order they come. */
export function articlesOf(diagnostics: readonly EngineDiagnostic[]): string[] {
  return [...new Set(diagnostics.flatMap((d) => (d.article ? [d.article] : [])))];
}

/** The findings on one article, under the heading the details sheet gives them. */
export interface ArticleFindings {
  key: string;
  /** "Artikel 2", with the regelwerk in front when it is another one than the error's. */
  heading: string;
  findings: EngineDiagnostic[];
}

/**
 * The findings that name an article, grouped by regelwerk and article, in the
 * engine's order. A finding in a regelwerk that depends on the refused one
 * (`cross_law`) says which regelwerk its article belongs to.
 */
export function findingsByArticle(diagnostics: readonly EngineDiagnostic[]): ArticleFindings[] {
  const groups: ArticleFindings[] = [];
  for (const finding of diagnostics) {
    if (!finding.article) continue;
    const otherLaw = finding.kind === 'cross_law' ? finding.law_id : null;
    const key = `${otherLaw ?? ''}#${finding.article}`;
    const group = groups.find((g) => g.key === key);
    if (group) group.findings.push(finding);
    else {
      groups.push({
        key,
        heading: otherLaw ? `${humanizeLawId(otherLaw)}, ${articleReference(finding.article)}` : articleLabel(finding.article),
        findings: [finding],
      });
    }
  }
  return groups;
}

/** Where a row of the Machine pane is: what the engine calls its place. */
export type RowPlace =
  | { kind: 'input' | 'definition'; name: string }
  /** An action: by the output it assigns, or by its position (from 1) when it has none. */
  | { kind: 'action'; output: string | null; index: number };

/** The findings on one row. The engine places a finding on an action by its output when it has one. */
export function findingsAt(findings: readonly EngineDiagnostic[], row: RowPlace): EngineDiagnostic[] {
  return findings.filter((finding) => {
    const place = finding.place;
    if (!place) return false;
    if (row.kind === 'action') {
      if (place.kind === 'output') return row.output === place.name;
      return place.kind === 'action' && row.output === null && row.index === place.index;
    }
    return place.kind === row.kind && place.name === row.name;
  });
}

/** What a row says about a finding the editor has no sentence for; the engine's own words are in the details. */
const UNNAMED_FINDING = 'De engine kan dit niet lezen of uitvoeren. De technische details zeggen waarom.';

/** What a row says about its findings: the kind of mistake, in the editor's words. */
export function findingsText(findings: readonly EngineDiagnostic[]): string | undefined {
  if (findings.length === 0) return undefined;
  return [...new Set(findings.map((finding) => ruleText(finding) ?? UNNAMED_FINDING))].join(' ');
}

/** The sentences for the findings of one severity on a row. */
export interface SeverityText {
  severity: EngineDiagnostic['severity'];
  text: string;
}

/**
 * What a row says about its findings, the errors apart from the warnings and
 * the errors first, so a warning is never read as a reason the regelwerk is
 * refused. A severity without findings is left out.
 */
export function findingsTextBySeverity(findings: readonly EngineDiagnostic[]): SeverityText[] {
  const isWarning = (finding: EngineDiagnostic) => finding.severity === 'warning';
  const groups: Array<[SeverityText['severity'], EngineDiagnostic[]]> = [
    ['error', findings.filter((finding) => !isWarning(finding))],
    ['warning', findings.filter(isWarning)],
  ];
  return groups.flatMap(([severity, group]) => {
    const text = findingsText(group);
    return text ? [{ severity, text }] : [];
  });
}

/**
 * How serious the findings on a row are together: an error when one of them
 * refuses the regelwerk, a warning when they only ask the author to look.
 * Null for a row without findings.
 */
export function worstSeverity(findings: readonly EngineDiagnostic[]): EngineDiagnostic['severity'] | null {
  if (findings.length === 0) return null;
  return findings.some((finding) => finding.severity !== 'warning') ? 'error' : 'warning';
}

/** Provided by the editor: opens the article a finding is about. */
export const GO_TO_FINDING: InjectionKey<(finding: EngineDiagnostic) => void> = Symbol('goToFinding');

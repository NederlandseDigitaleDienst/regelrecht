/**
 * userError — split a failure into what a user reads and what a developer
 * needs.
 *
 * A thrown error's own text is written for whoever debugs it: an engine
 * type-check finding, a response body, a stack of nested causes. Shown as-is
 * it fills the screen and tells an author nothing they can act on. A
 * `UserError` keeps that text as `details`, for the technical-details sheet
 * (`ErrorDetailsSheet`), and puts a short Dutch sentence beside it as
 * `summary`.
 *
 * The describers below never drop the original text: whatever is not
 * recognised still ends up in `details`.
 */
import { ApiError } from './apiFetch';
import { articlesOf, diagnosticsOf, type EngineDiagnostic } from './engineDiagnostics';
import { humanizeLawId } from './lawName';

export interface UserError {
  /** A heading that says more than the caller's general one, when the error has one. */
  title?: string;
  /** One or two Dutch sentences for the message itself. */
  summary: string;
  /** The technical text, or null when the summary already says everything. */
  details: string | null;
  /** The engine's problems one by one, when it gave them apart. */
  diagnostics?: EngineDiagnostic[];
}

/**
 * The text of whatever was thrown: an Error, the bare string a WASM throw
 * produces, or the `{ error, ... }` object the engine throws when it has more
 * to say than a sentence.
 */
export function rawErrorText(e: unknown): string {
  if (typeof e === 'string') return e;
  const error = (e as { error?: unknown } | null)?.error;
  if (typeof error === 'string' && error) return error;
  const message = (e as { message?: unknown } | null)?.message;
  return typeof message === 'string' && message ? message : String(e);
}

/** Engine messages (packages/engine/src/error.rs) an author can act on. */
const ENGINE_PATTERNS: Array<[RegExp, (m: RegExpMatchArray) => string]> = [
  [
    /fails the type check \((\d+) findings?\)/,
    (m) => (m[1] === '1'
      ? 'De engine vond een fout in het regelwerk.'
      : `De engine vond ${m[1]} fouten in het regelwerk.`),
  ],
  [/YAML parse error/, () => 'Het regelwerk is niet geldig en kan niet worden gelezen.'],
  [/YAML exceeds maximum size/, () => 'Het regelwerk is te groot om uit te voeren.'],
  [
    /No version of law '([^']+)' in force on (\S+)/,
    (m) => `Er is geen versie van ${m[1]} die geldt op ${m[2]}.`,
  ],
  [/Law '([^']+)' not found/, (m) => `Het regelwerk ${m[1]} is niet geladen.`],
  [/Law not found: (\S+)/, (m) => `Het regelwerk ${m[1]} is niet geladen.`],
  [/Unsupported schema version '([^']+)'/, (m) => `De engine kent schemaversie ${m[1]} niet.`],
  [
    /Output '([^']+)' not found in law '([^']+)'/,
    (m) => `De versie van ${humanizeLawId(m[2])} die dan geldt, berekent ${m[1]} niet.`,
  ],
  [/Circular reference detected/, () => 'De regels verwijzen in een kring naar elkaar.'],
  [/Division by zero/, () => 'Een berekening deelt door nul.'],
];

function engineSummary(raw: string, fallback: string): string {
  let summary = fallback;
  for (const [pattern, describe] of ENGINE_PATTERNS) {
    const match = raw.match(pattern);
    if (match) {
      summary = describe(match);
      break;
    }
  }
  return withArticles(summary, articlesNamed(raw));
}

function withArticles(summary: string, articles: string[]): string {
  if (articles.length === 0) return summary;
  return `${summary} Kijk bij ${articles.length === 1 ? 'artikel' : 'de artikelen'} ${listInDutch(articles)}.`;
}

/** The sentence for a refusal the engine gave as records. */
function summaryOfDiagnostics(diagnostics: EngineDiagnostic[]): string | null {
  const placed = diagnostics.filter((d) => d.article);
  // Findings in a regelwerk that depends on this one: the articles are the
  // other regelwerk's, so the sentence says whose they are.
  const elsewhere = placed.filter((d) => d.kind === 'cross_law' && d.law_id);
  if (elsewhere.length > 0) {
    const laws = [...new Set(elsewhere.map((d) => humanizeLawId(d.law_id)))];
    const broken = `Door dit regelwerk klopt ${listInDutch(laws)} niet meer.`;
    if (laws.length > 1) return broken;
    const articles = articlesOf(elsewhere);
    return `${broken} Kijk daar bij ${articles.length === 1 ? 'artikel' : 'de artikelen'} ${listInDutch(articles)}.`;
  }
  if (placed.length > 0) {
    const found = placed.length === 1
      ? 'De engine vond een fout in het regelwerk.'
      : `De engine vond ${placed.length} fouten in het regelwerk.`;
    return withArticles(found, articlesOf(placed));
  }
  const unreadable = diagnostics.find((d) => d.kind === 'structure' && d.position);
  if (unreadable?.position) {
    return `Het regelwerk is niet geldig en kan niet worden gelezen. Kijk bij regel ${unreadable.position.line} van de YAML.`;
  }
  return null;
}

/**
 * The articles the engine's text points at, in the two shapes it uses. Other
 * messages mention an article too, of another regelwerk or one that does not
 * exist, so only these shapes count. An article number can hold a space
 * ("B 1").
 */
function articlesNamed(raw: string): string[] {
  // The type check lists its findings one per line:
  // "  <law> article <number> output 'x': [N1] ...".
  const perFinding = [...raw.matchAll(/^\s+\S+ article (.+?) (?:output|action|input|definition)\b/gm)].flatMap((m) => (m[1] ? [m[1]] : []));
  if (perFinding.length > 0) return [...new Set(perFinding)];
  // A load check starts with the article: "article 2: ...",
  // "Failed to load law: article 2, output x: ...".
  const leading = raw.match(/(?:^|: )article ([^:,\n]+)(?=[:,])/);
  return leading?.[1] ? [leading[1]] : [];
}

function listInDutch(items: string[]): string {
  if (items.length < 2) return items.join('');
  return `${items.slice(0, -1).join(', ')} en ${items[items.length - 1]}`;
}

/** The engine refused the regelwerk (parse or type-check error). */
export function describeEngineLoadError(e: unknown): UserError {
  const raw = rawErrorText(e);
  const diagnostics = diagnosticsOf(e);
  return {
    // The records when the engine gave them; else what its sentence shows.
    summary:
      summaryOfDiagnostics(diagnostics)
      ?? engineSummary(raw, 'Het regelwerk bevat een fout die eerst moet worden opgelost.'),
    details: raw,
    ...(diagnostics.length > 0 ? { diagnostics } : {}),
  };
}

/** What a run says about a scenario that names no output; it needs no details. */
export const SCENARIO_WITHOUT_OUTPUT = 'Dit scenario noemt geen uitkomst om te berekenen.';

/** How a run reports that the regelwerk it executes was refused (scenario/run.ts). */
const NOT_LOADED = /^Regelwerk '([^']+)' is niet geladen(?: in de versie van (\S*))?: /;

/** A scenario run failed, in the engine or before it got there. */
export function describeExecutionError(e: unknown): UserError {
  const raw = rawErrorText(e);
  if (raw === SCENARIO_WITHOUT_OUTPUT) return { summary: raw, details: null };
  // An article the engine does not run because it flags a construct nobody
  // accepted yet. Nothing is broken: the marking waits for a decision.
  const marking = diagnosticsOf(e).find((d) => d.kind === 'marking');
  if (marking) {
    const where = [marking.article ? `Artikel ${marking.article}` : null, marking.law_id ? humanizeLawId(marking.law_id) : null]
      .filter(Boolean)
      .join(' van ');
    return {
      title: `${where || 'Een artikel'} heeft een markering die nog niet is geaccepteerd`,
      summary:
        'De engine voert een artikel met een niet-geaccepteerde markering niet uit. Beoordeel de markering en accepteer haar, of pas het artikel aan.',
      details: raw,
      diagnostics: [marking],
    };
  }
  const notLoaded = raw.match(NOT_LOADED);
  if (notLoaded?.[1] && notLoaded[2] !== undefined) {
    const law = humanizeLawId(notLoaded[1]);
    return {
      title: `De versie van ${law} die geldt vanaf ${notLoaded[2]}, is niet geladen`,
      summary: `${engineSummary(raw, 'De technische details zeggen waarom.')} Er is geen uitkomst, omdat de engine met een oudere versie rekende.`,
      details: raw,
    };
  }
  if (notLoaded) {
    return {
      summary: `Het regelwerk ${notLoaded[1]} bevat een fout en is daarom niet geladen.`,
      details: raw,
    };
  }
  return {
    summary: engineSummary(raw, 'Het scenario kon niet worden uitgevoerd.'),
    details: raw,
  };
}

function saveSummaryForStatus(status: number): string {
  if (status === 403) return 'Je hebt geen rechten om dit regelwerk op te slaan.';
  if (status === 400 || status === 422) return 'De server heeft het regelwerk geweigerd.';
  if (status >= 500) return 'De server kon het regelwerk niet opslaan. Probeer het later opnieuw.';
  return 'Het regelwerk kon niet worden opgeslagen.';
}

/** Error codes (`X-Error-Code`) whose response body is a sentence the server wrote for the user. */
const SAVE_CODES_WITH_USER_MESSAGE = new Set(['repo_access_denied']);

/**
 * Saving the regelwerk failed. A plain `Error` is one the editor wrote itself
 * (the 412 conflict text), so its message is the summary.
 */
export function describeSaveError(e: unknown): UserError {
  if (e instanceof ApiError) {
    const body = e.body || e.message;
    const written = e.code && SAVE_CODES_WITH_USER_MESSAGE.has(e.code) ? e.body?.trim() : '';
    return {
      summary: written || saveSummaryForStatus(e.status),
      details: `HTTP ${e.status}\n${body}`,
    };
  }
  // `fetch` rejects with a TypeError when the request never got a response;
  // these are the messages of Chromium, Firefox and Safari. Any other
  // TypeError is a bug, and says nothing about the connection.
  if (e instanceof TypeError && /Failed to fetch|NetworkError|Load failed/.test(e.message)) {
    return {
      summary: 'Geen verbinding met de server. Controleer je verbinding en probeer het opnieuw.',
      details: rawErrorText(e),
    };
  }
  if (e instanceof TypeError) {
    return { summary: saveSummaryForStatus(0), details: rawErrorText(e) };
  }
  return { summary: rawErrorText(e), details: null };
}

/**
 * trajectRuns - the runs of a traject (harvests, enrichments, conversions) as
 * the Verwerkingen overview shows them: the shape `GET
 * /api/trajects/{ref}/runs` returns, and the words for it.
 *
 * Pure functions, so the wording is tested without mounting a component. The
 * law name comes in as a function (useCorpusLaws' displayName), because a run
 * carries only the raw law_id.
 */
import { providerLabel, providerOption } from './enrichProviders';
import type { EnrichProviderOption } from './enrichProviders';

export type RunStatus = 'pending' | 'processing' | 'completed' | 'failed' | 'cancelled';
export type RunJobType = 'enrich' | 'traject_harvest' | 'document_convert' | 'law_convert';

/** The step an enrichment is in (RunStep in packages/pipeline/src/run_activity.rs). */
export type RunStep = 'draft' | 'schema' | 'types' | 'checks' | 'markings' | 'references';

/** What a run is doing, the same for every provider (RunActivity, same file). */
export interface RunActivity {
  step: RunStep | null;
  articles_total: number | null;
  articles_with_machine_readable: number | null;
}

const STEP_TEXT: Record<RunStep, string> = {
  draft: 'Artikelen worden uitvoerbaar gemaakt',
  schema: 'Schemafouten worden hersteld',
  types: 'Uitvoerbaarheid wordt gecontroleerd',
  checks: 'Bevindingen worden verwerkt',
  markings: 'Markeringen worden nagelopen',
  references: 'Verwijzingen worden gecontroleerd',
};

/**
 * What a pending enrichment waits for when the worker holds its provider back
 * (RunWait in packages/pipeline/src/provider_pause.rs). Which provider that is,
 * and which ones the run could move to, is the server's to say.
 */
export interface RunWaiting {
  /** `hourly_limit`: this hour's runs are used up. `no_budget`: the provider does not run here. */
  reason: 'hourly_limit' | 'no_budget' | string;
  provider: string;
  /** When the provider's runs start again; null when no end is known. */
  until: string | null;
  /** The providers that are not held back. */
  alternatives: string[];
}

/** What the state of a run is read from; a run and a running task job both have it. */
export interface RunState {
  status: string;
  attempts?: number;
  max_attempts?: number;
  activity?: RunActivity | null;
  /** Set on a pending enrichment whose provider is held back. */
  waiting?: RunWaiting | null;
  /** When a member asked to stop the run; set while it winds down. */
  cancel_requested_at?: string | null;
}

/** One run (TrajectRun in packages/pipeline/src/traject_runs.rs). */
export interface TrajectRun {
  job_id: string;
  job_type: RunJobType | string;
  law_id: string;
  target_path: string | null;
  law_name: string | null;
  status: RunStatus | string;
  attempts: number;
  max_attempts: number;
  created_at: string;
  started_at: string | null;
  completed_at: string | null;
  requested_by_name: string | null;
  error: string | null;
  provider: string | null;
  articles_total: number | null;
  articles_with_machine_readable: number | null;
  coverage_score: number | null;
  converted_with: string | null;
  activity: RunActivity | null;
  tasks_open: number;
  tasks_approved: number;
  tasks_rejected: number;
  tasks_dismissed: number;
  /** The open review tasks assigned to the member asking: the ones they can pick up. */
  tasks_open_mine: number;
  /** When a member asked to stop the run; set while it winds down and after. */
  cancel_requested_at: string | null;
  /** What a pending enrichment waits for; null when its provider is not held back. */
  waiting?: RunWaiting | null;
}

/** `GET /api/trajects/{ref}/runs` (TrajectRunList in editor-api). */
export interface TrajectRunList {
  runs?: TrajectRun[];
}

type LawName = (lawId: string) => string;

/** Still going: waiting in the queue or being processed. */
export function isActive(run: TrajectRun): boolean {
  return run.status === 'pending' || run.status === 'processing';
}

/** The kinds of run a member can stop (stop_traject_run in pipeline/src/traject_runs.rs). */
const STOPPABLE: ReadonlySet<string> = new Set(['enrich', 'document_convert']);

/**
 * Whether a member can stop this run: an enrichment or a conversion that is
 * still going and that nobody asked to stop yet.
 */
export function canStop(run: { job_type: string; status: string; cancel_requested_at?: string | null }): boolean {
  return STOPPABLE.has(run.job_type)
    && (run.status === 'pending' || run.status === 'processing')
    && !run.cancel_requested_at;
}

function fileName(path: string | null | undefined, fallback: string): string {
  return path?.split('/').pop() || fallback;
}

/** What the run is, in a few words: "Verrijking van Wet op de zorgtoeslag". */
export function runTitle(run: TrajectRun, lawName: LawName = (id) => id): string {
  switch (run.job_type) {
    case 'enrich':
      return `Verrijking van ${lawName(run.law_id)}`;
    case 'traject_harvest':
      // law_id is the BWB id; the name it was requested under reads better.
      return `Ophalen van ${run.law_name || run.law_id}`;
    case 'document_convert':
      return `Conversie van ${fileName(run.target_path, 'werkdocument')}`;
    case 'law_convert':
      return `Conversie van ${fileName(run.target_path, 'document')} naar een regelwerk`;
    default:
      return `${run.job_type} van ${run.law_id}`;
  }
}

/**
 * What the run is, on the page of the law it is about: the page names the law,
 * so the title does not. A run of another kind keeps its full title.
 */
export function runLawTitle(run: TrajectRun): string {
  if (run.job_type === 'enrich') return 'Verrijking';
  if (run.job_type === 'traject_harvest') return 'Ophalen van wetten.overheid.nl';
  return runTitle(run);
}

/** The step of a run that is being processed, in words; null when unknown. */
export function runStepText(run: RunState): string | null {
  const step = run.status === 'processing' ? run.activity?.step : null;
  // A step from a newer server has no text here.
  return (step && STEP_TEXT[step]) || null;
}

/**
 * Why a pending enrichment does not start, when its provider is held back:
 * "Wacht op de uurlimiet van Claude, kan om 15:00 starten". Null for a run
 * that waits for nothing but its turn, and for a reason from a newer server.
 */
export function runWaitingText(run: RunState): string | null {
  const waiting = run.status === 'pending' ? run.waiting : null;
  if (!waiting) return null;
  const name = providerLabel(waiting.provider);
  if (waiting.reason === 'no_budget') return `${name} verrijkt hier nu niet`;
  if (waiting.reason !== 'hourly_limit') return null;
  const time = formatTime(waiting.until);
  return time
    ? `Wacht op de uurlimiet van ${name}, kan om ${time} starten`
    : `Wacht op de uurlimiet van ${name}`;
}

/**
 * The providers a waiting enrichment can be moved to: those the server says
 * are not held back, as far as the menu of this editor offers them.
 */
export function switchChoices(run: RunState): EnrichProviderOption[] {
  if (!runWaitingText(run)) return [];
  return (run.waiting?.alternatives ?? [])
    .map((id) => providerOption(id))
    .filter((option): option is EnrichProviderOption => option !== null);
}

/** The action that moves a waiting enrichment to `option`: "Nu verrijken met VLAM". */
export function switchActionText(option: EnrichProviderOption): string {
  return `Nu verrijken met ${option.label}`;
}

/**
 * What a member reads when the run could not be moved and the server did not
 * say why. Its usual reason: the run is no longer waiting.
 */
export const SWITCH_TOO_LATE_TEXT = 'Deze verrijking is al gestart of gestopt.';
/** What a member reads when moving the run failed. */
export const SWITCH_FAILED_TEXT = 'Wisselen van taalmodel is mislukt. Probeer het opnieuw.';

/**
 * The state of the run in words. A run that failed once and waits for its next
 * attempt is pending again, but saying "In de wachtrij" would hide that
 * something went wrong.
 */
export function runStatusText(run: RunState): string {
  switch (run.status) {
    case 'processing':
      // Asked to stop: the worker ends it at its next heartbeat.
      if (run.cancel_requested_at) return 'Wordt gestopt';
      return runStepText(run) ?? 'Bezig';
    case 'pending':
      // A held-back provider explains the wait better than the queue does.
      return runWaitingText(run) ?? (run.attempts
        ? `Nieuwe poging (${run.attempts + 1} van ${run.max_attempts})`
        : 'In de wachtrij');
    case 'completed':
      return 'Klaar';
    case 'failed':
      return 'Mislukt';
    case 'cancelled':
      return 'Gestopt';
    default:
      return run.status;
  }
}

/**
 * The state of a job that is still going, for a row that already says so with
 * a spinner: null when there is nothing to add to that.
 */
export function runningStateText(job: RunState): string | null {
  const text = runStatusText(job);
  return text === 'Bezig' ? null : text;
}

/**
 * How many articles are executable: while the run goes as the law stands now,
 * afterwards as the run left it. Null when not known.
 */
export function articlesText(run: TrajectRun): string | null {
  const counts = run.status === 'processing' ? run.activity : run;
  const total = counts?.articles_total;
  const done = counts?.articles_with_machine_readable;
  return total != null && done != null ? `${done} van ${total}` : null;
}

/**
 * The run's outcome in one line, or null when there is nothing to say yet.
 * For an enrichment that is how far the law got and how its review went; a
 * failure says so; the error itself is longer and belongs in the details.
 */
export function runOutcome(run: TrajectRun): string | null {
  if (run.status === 'failed') return 'Mislukt';
  if (run.status === 'cancelled') return 'Gestopt';
  if (run.status !== 'completed') return null;
  const review = reviewSummary(run);
  if (run.job_type === 'enrich' && run.articles_total != null && run.articles_with_machine_readable != null) {
    const coverage = `${run.articles_with_machine_readable} van ${run.articles_total} artikelen uitvoerbaar`;
    return review ? `${coverage} · ${review}` : coverage;
  }
  return review;
}

/**
 * How the review of the run's proposals went: "2 overgenomen, 1 afgewezen,
 * 1 open". Null when the run created no review tasks.
 */
export function reviewSummary(run: TrajectRun): string | null {
  const parts: string[] = [];
  if (run.tasks_approved) parts.push(`${run.tasks_approved} overgenomen`);
  if (run.tasks_rejected) parts.push(`${run.tasks_rejected} afgewezen`);
  if (run.tasks_dismissed) parts.push(`${run.tasks_dismissed} als gedaan gemarkeerd`);
  if (run.tasks_open) parts.push(`${run.tasks_open} open`);
  return parts.length ? parts.join(', ') : null;
}

/**
 * The share of previously unenriched articles that got enriched: "75% van de
 * artikelen die nog niet uitvoerbaar waren".
 */
export function coverageText(score: number | null | undefined): string | null {
  return score == null || !Number.isFinite(score)
    ? null
    : `${Math.round(score * 100)}% van de artikelen die nog niet uitvoerbaar waren`;
}

/**
 * Whether the run's timestamps describe the current attempt. A run waiting
 * for its next attempt still carries the start of the one that failed, and
 * timing from there would count the wait as running time.
 */
export function timesCurrentAttempt(run: TrajectRun): boolean {
  return !(run.status === 'pending' && run.attempts > 0);
}

/** `12 nov 2026, 14:03`, in Dutch, in the viewer's time zone. */
export function formatMoment(iso: string | null | undefined): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return null;
  // Made per call, not at module level: a formatter fixes its options when it
  // is created, and this is cheap next to rendering the row.
  return new Intl.DateTimeFormat('nl-NL', { dateStyle: 'medium', timeStyle: 'short' }).format(date);
}

/** `15:00`, in Dutch, in the viewer's time zone. */
export function formatTime(iso: string | null | undefined): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return null;
  return new Intl.DateTimeFormat('nl-NL', { timeStyle: 'short' }).format(date);
}

/** How long the run took, or has been running: `45 s`, `12 min`, `1 u 3 min`. */
export function durationText(run: TrajectRun, now: number = Date.now()): string | null {
  if (!run.started_at || !timesCurrentAttempt(run)) return null;
  const start = new Date(run.started_at).getTime();
  const end = run.completed_at ? new Date(run.completed_at).getTime() : now;
  if (!Number.isFinite(start) || !Number.isFinite(end)) return null;
  const secs = Math.max(0, Math.round((end - start) / 1000));
  if (secs < 60) return `${secs} s`;
  const mins = Math.floor(secs / 60);
  if (mins < 60) return `${mins} min`;
  return `${Math.floor(mins / 60)} u ${mins % 60} min`;
}

/** The secondary line of a run in the list: status, moment and requester. */
export function runSupportingText(run: TrajectRun): string {
  const moment = formatMoment(isActive(run) ? run.created_at : (run.completed_at ?? run.created_at));
  return [runOutcome(run) ?? runStatusText(run), moment, run.requested_by_name]
    .filter((part): part is string => Boolean(part))
    .join(' · ');
}

/** The runs split into what is still going and what is done, each newest first. */
export function splitRuns(runs: readonly TrajectRun[]): { active: TrajectRun[]; done: TrajectRun[] } {
  return { active: runs.filter(isActive), done: runs.filter((r) => !isActive(r)) };
}

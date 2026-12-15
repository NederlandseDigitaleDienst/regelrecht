import { describe, it, expect } from 'vitest';
import {
  articlesText,
  canStop,
  runLawTitle,
  coverageText,
  durationText,
  isActive,
  reviewSummary,
  runOutcome,
  runningStateText,
  runStatusText,
  runSupportingText,
  runTitle,
  runWaitingText,
  splitRuns,
  switchActionText,
  switchChoices,
} from './trajectRuns';
import type { RunStep, RunWaiting } from './trajectRuns';
import { makeRun } from '../test-utils/runFixtures';

const lawName = (id: string) => (id === 'wet_op_de_zorgtoeslag' ? 'Wet op de zorgtoeslag' : id);

describe('runLawTitle', () => {
  it('leaves out the law the page already names', () => {
    expect(runLawTitle(makeRun())).toBe('Verrijking');
    expect(runLawTitle(makeRun({ job_type: 'traject_harvest', law_id: 'BWBR0018451' }))).toBe(
      'Ophalen van wetten.overheid.nl',
    );
  });

  it('keeps the full title of a run of another kind', () => {
    expect(runLawTitle(makeRun({ job_type: 'document_convert', target_path: 'mvt/nota.md' }))).toBe(
      'Conversie van nota.md',
    );
  });
});

describe('runTitle', () => {
  it('names an enrichment by its law', () => {
    expect(runTitle(makeRun(), lawName)).toBe('Verrijking van Wet op de zorgtoeslag');
  });

  it('names a harvest by the name it was requested under, else the BWB id', () => {
    expect(runTitle(makeRun({ job_type: 'traject_harvest', law_id: 'BWBR0018451', law_name: 'Zorgtoeslagwet' }))).toBe(
      'Ophalen van Zorgtoeslagwet',
    );
    expect(runTitle(makeRun({ job_type: 'traject_harvest', law_id: 'BWBR0018451' }))).toBe('Ophalen van BWBR0018451');
  });

  it('names a conversion by its file, never by the synthetic law key', () => {
    expect(runTitle(makeRun({ job_type: 'document_convert', law_id: 'doc:t-abcd1234/mvt/nota.md', target_path: 'mvt/nota.md' }))).toBe(
      'Conversie van nota.md',
    );
    expect(runTitle(makeRun({ job_type: 'law_convert', law_id: 'lawdoc:t/voorstel.pdf', target_path: 'voorstel.pdf' }))).toBe(
      'Conversie van voorstel.pdf naar een regelwerk',
    );
  });
});

// The pause of a provider, as the server reports it on a pending enrichment.
const HOURLY_LIMIT: RunWaiting = {
  reason: 'hourly_limit',
  provider: 'claude',
  until: '2026-12-15T14:00:00Z',
  alternatives: ['opencode'],
};

describe('runWaitingText', () => {
  it('names the held-back provider and the hour its runs start again', () => {
    const run = makeRun({ status: 'pending', attempts: 0, waiting: HOURLY_LIMIT });
    // The hour is shown in the viewer's time zone, which a test does not fix.
    expect(runWaitingText(run)).toMatch(/^Wacht op de uurlimiet van Claude, kan om \d{2}:00 starten$/);
    expect(runStatusText(run)).toBe(runWaitingText(run));
    expect(runningStateText(run)).toBe(runWaitingText(run));
  });

  it('leaves the hour out when the server gives none', () => {
    const run = makeRun({ status: 'pending', waiting: { ...HOURLY_LIMIT, until: null } });
    expect(runWaitingText(run)).toBe('Wacht op de uurlimiet van Claude');
  });

  it('says a provider without a budget does not run', () => {
    const run = makeRun({ status: 'pending', waiting: { ...HOURLY_LIMIT, reason: 'no_budget', until: null } });
    expect(runWaitingText(run)).toBe('Claude verrijkt hier nu niet');
  });

  it('wins over the retry text: the wait is what holds the run now', () => {
    const run = makeRun({ status: 'pending', attempts: 1, waiting: HOURLY_LIMIT });
    expect(runStatusText(run)).toBe(runWaitingText(run));
  });

  it('says nothing for a run that is not waiting on a provider', () => {
    expect(runWaitingText(makeRun({ status: 'pending' }))).toBeNull();
    expect(runWaitingText(makeRun({ status: 'pending', waiting: null }))).toBeNull();
    // A stale wait on a run that started anyway.
    expect(runWaitingText(makeRun({ status: 'processing', waiting: HOURLY_LIMIT }))).toBeNull();
    // A reason from a newer server.
    const later = makeRun({ status: 'pending', attempts: 0, waiting: { ...HOURLY_LIMIT, reason: 'later' } });
    expect(runWaitingText(later)).toBeNull();
    expect(runStatusText(later)).toBe('In de wachtrij');
  });
});

describe('switchChoices', () => {
  it('offers the providers that are not held back, by the name the menu gives them', () => {
    const choices = switchChoices(makeRun({ status: 'pending', waiting: HOURLY_LIMIT }));
    expect(choices.map((c) => c.id)).toEqual(['opencode']);
    expect(switchActionText(choices[0]!)).toBe('Nu verrijken met VLAM');
  });

  it('offers nothing when no other provider is free, or the editor does not know it', () => {
    expect(switchChoices(makeRun({ status: 'pending', waiting: { ...HOURLY_LIMIT, alternatives: [] } }))).toEqual([]);
    expect(switchChoices(makeRun({ status: 'pending', waiting: { ...HOURLY_LIMIT, alternatives: ['later'] } }))).toEqual([]);
  });

  it('offers nothing on a run that does not wait', () => {
    expect(switchChoices(makeRun({ status: 'pending' }))).toEqual([]);
    expect(switchChoices(makeRun({ status: 'processing', waiting: HOURLY_LIMIT }))).toEqual([]);
  });
});

describe('runStatusText', () => {
  it('says a pending run that failed before is retrying, not just queued', () => {
    expect(runStatusText(makeRun({ status: 'pending', attempts: 0 }))).toBe('In de wachtrij');
    expect(runStatusText(makeRun({ status: 'pending', attempts: 1 }))).toBe('Nieuwe poging (2 van 3)');
  });

  it('names the other states', () => {
    expect(runStatusText(makeRun({ status: 'processing' }))).toBe('Bezig');
    expect(runStatusText(makeRun({ status: 'completed' }))).toBe('Klaar');
    expect(runStatusText(makeRun({ status: 'failed' }))).toBe('Mislukt');
    expect(runStatusText(makeRun({ status: 'cancelled' }))).toBe('Gestopt');
  });

  // Asked to stop, it still runs until its worker's next heartbeat.
  it('says a processing run is being stopped, over its step', () => {
    const run = makeRun({
      status: 'processing',
      cancel_requested_at: '2026-12-03T10:00:00Z',
      activity: { step: 'checks', articles_total: 9, articles_with_machine_readable: 4 },
    });
    expect(runStatusText(run)).toBe('Wordt gestopt');
    expect(runningStateText(run)).toBe('Wordt gestopt');
  });

  const activity = { step: 'checks', articles_total: 9, articles_with_machine_readable: 4 } as const;

  it('names the step of a processing run, whatever the provider', () => {
    for (const provider of ['claude', 'opencode']) {
      expect(runStatusText(makeRun({ status: 'processing', provider, activity }))).toBe('Bevindingen worden verwerkt');
    }
  });

  it('leaves the step out when the run is waiting or done', () => {
    expect(runStatusText(makeRun({ status: 'pending', attempts: 1, activity }))).toBe('Nieuwe poging (2 van 3)');
    expect(runStatusText(makeRun({ status: 'completed', activity }))).toBe('Klaar');
  });

  it('falls back to Bezig for a step it does not know', () => {
    const unknown = { ...activity, step: 'later' as unknown as RunStep };
    expect(runStatusText(makeRun({ status: 'processing', activity: unknown }))).toBe('Bezig');
  });
});

describe('runningStateText', () => {
  it('adds nothing to the spinner for a job without a step', () => {
    expect(runningStateText({ status: 'processing' })).toBeNull();
    expect(runningStateText({ status: 'pending', attempts: 0 })).toBe('In de wachtrij');
  });
});

describe('articlesText', () => {
  it('counts the law as it stands while the run goes, and the result afterwards', () => {
    const counts = { articles_total: 9, articles_with_machine_readable: 9 };
    const activity = { step: null, articles_total: 9, articles_with_machine_readable: 4 };
    expect(articlesText(makeRun({ status: 'processing', activity }))).toBe('4 van 9');
    expect(articlesText(makeRun({ ...counts, activity }))).toBe('9 van 9');
    expect(articlesText(makeRun({ status: 'processing' }))).toBeNull();
  });
});

describe('runOutcome', () => {
  it('gives an enrichment its coverage and its review', () => {
    const run = makeRun({ articles_total: 12, articles_with_machine_readable: 9, tasks_approved: 2, tasks_open: 1 });
    expect(runOutcome(run)).toBe('9 van 12 artikelen uitvoerbaar · 2 overgenomen, 1 open');
  });

  it('says nothing yet while a run is going', () => {
    expect(runOutcome(makeRun({ status: 'processing' }))).toBeNull();
  });

  it('says a failure failed, without the error', () => {
    expect(runOutcome(makeRun({ status: 'failed', error: 'a long technical message' }))).toBe('Mislukt');
  });

  it('says a stopped run was stopped', () => {
    expect(runOutcome(makeRun({ status: 'cancelled' }))).toBe('Gestopt');
  });
});

describe('canStop', () => {
  it('allows stopping an enrichment or a conversion that is still going', () => {
    for (const job_type of ['enrich', 'document_convert']) {
      for (const status of ['pending', 'processing']) {
        expect(canStop(makeRun({ job_type, status }))).toBe(true);
      }
    }
  });

  it('refuses a run that ended, is being stopped, or is of another kind', () => {
    expect(canStop(makeRun({ status: 'completed' }))).toBe(false);
    expect(canStop(makeRun({ status: 'cancelled' }))).toBe(false);
    expect(canStop(makeRun({ status: 'processing', cancel_requested_at: '2026-12-03T10:00:00Z' }))).toBe(false);
    expect(canStop(makeRun({ job_type: 'traject_harvest', status: 'processing' }))).toBe(false);
    expect(canStop(makeRun({ job_type: 'law_convert', status: 'pending' }))).toBe(false);
  });
});

describe('reviewSummary', () => {
  it('lists only the statuses that occur', () => {
    expect(reviewSummary(makeRun({ tasks_rejected: 1, tasks_dismissed: 2 }))).toBe('1 afgewezen, 2 als gedaan gemarkeerd');
    expect(reviewSummary(makeRun())).toBeNull();
  });
});

describe('coverageText', () => {
  it('rounds to a percentage and leaves out a missing score', () => {
    expect(coverageText(0.754)).toBe('75% van de artikelen die nog niet uitvoerbaar waren');
    expect(coverageText(null)).toBeNull();
  });
});

describe('durationText', () => {
  it('measures a finished run from start to end', () => {
    expect(durationText(makeRun())).toBe('12 min');
  });

  it('measures a running run up to now', () => {
    const now = new Date('2026-11-12T11:03:05Z').getTime();
    expect(durationText(makeRun({ status: 'processing', completed_at: null }), now)).toBe('1 u 3 min');
  });

  it('has nothing to measure before the start', () => {
    expect(durationText(makeRun({ started_at: null }))).toBeNull();
  });

  // Its started_at is the start of the attempt that failed; the wait for the
  // next one is no running time.
  it('does not time a run waiting for its next attempt', () => {
    expect(durationText(makeRun({ status: 'pending', attempts: 1, completed_at: null }))).toBeNull();
  });
});

describe('runSupportingText', () => {
  it('joins outcome, moment and requester', () => {
    const text = runSupportingText(makeRun({ job_type: 'document_convert', target_path: 'nota.md' }));
    expect(text.startsWith('Klaar · ')).toBe(true);
    expect(text.endsWith(' · Alice Voorbeeld')).toBe(true);
  });
});

describe('splitRuns', () => {
  it('splits running from done and keeps the order', () => {
    const runs = [
      makeRun({ job_id: 'a', status: 'processing' }),
      makeRun({ job_id: 'b' }),
      makeRun({ job_id: 'c', status: 'pending' }),
      makeRun({ job_id: 'd', status: 'failed' }),
    ];
    const { active, done } = splitRuns(runs);
    expect(active.map((r) => r.job_id)).toEqual(['a', 'c']);
    expect(done.map((r) => r.job_id)).toEqual(['b', 'd']);
    expect(isActive(at(active, 0))).toBe(true);
  });
});

function at<T>(list: readonly T[], i: number): T {
  const item = list[i];
  if (item === undefined) throw new Error(`no item at index ${i}`);
  return item;
}

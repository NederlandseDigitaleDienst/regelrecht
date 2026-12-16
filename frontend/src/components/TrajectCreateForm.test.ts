import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { mount } from '@vue/test-utils';
import type { VueWrapper } from '@vue/test-utils';
import TrajectCreateForm from './TrajectCreateForm.vue';
import type { CorpusCheck, ReadyCheck, RepoOptions } from '../lib/corpusChoice';

const apiFetchJson = vi.fn();
vi.mock('../lib/apiFetch', () => ({
  apiFetchJson: (...a: unknown[]) => apiFetchJson(...a),
}));

const connect = vi.fn();
vi.mock('../composables/useGithubAuth', () => ({
  useGithubAuth: () => ({ connect }),
}));

const OWNER = 'example-org';
const REPO = 'regelrecht-corpus-example';

const OPTIONS: RepoOptions = {
  link: 'linked',
  github_login: 'example-member',
  complete: true,
  repos: [
    { owner: OWNER, name: 'notes-example', private: false, default_branch: 'main', likely_corpus: false },
    { owner: OWNER, name: REPO, private: true, default_branch: 'main', likely_corpus: true },
  ],
};

/** A check answer as the server sends it: the echo of the request plus the outcome. */
function answer(owner: string, name: string, outcome: Record<string, unknown>): CorpusCheck {
  return {
    repo_owner: owner,
    repo_name: name,
    base_branch: null,
    repo_path: 'regulation/nl',
    ...outcome,
  } as unknown as CorpusCheck;
}

function readyOutcome(over: Partial<ReadyCheck> = {}): Record<string, unknown> {
  return {
    status: 'ready',
    private: true,
    default_branch: 'main',
    checked_branch: 'main',
    branches: ['main'],
    branches_complete: true,
    regelwerken: 2,
    versions: 3,
    checked: 3,
    failures: [],
    complete: true,
    ...over,
  };
}

let checkAnswer: (body: { repo_owner: string; repo_name: string }) => Promise<CorpusCheck>;

beforeEach(() => {
  sessionStorage.clear();
  apiFetchJson.mockReset();
  connect.mockReset();
  checkAnswer = async (b) => answer(b.repo_owner, b.repo_name, readyOutcome());
  apiFetchJson.mockImplementation(async (url: string, init?: { body?: string }) => {
    if (url === '/api/trajects/corpus-options') return OPTIONS;
    if (url === '/api/trajects/corpus-check') return checkAnswer(JSON.parse(init?.body ?? '{}'));
    throw new Error(`unexpected ${url}`);
  });
});

afterEach(() => {
  vi.useRealTimers();
});

type FormApi = {
  reset(): void;
  focus(): void;
  buildPayload(): { payload?: Record<string, unknown>; error?: string };
};

async function settle(w: VueWrapper) {
  for (let i = 0; i < 4; i += 1) {
    await new Promise((r) => setTimeout(r, 0));
    await w.vm.$nextTick();
  }
}

async function mountForm() {
  const w = mount(TrajectCreateForm);
  (w.vm as unknown as FormApi).focus();
  await settle(w);
  return w;
}

async function choose(w: VueWrapper, value: string) {
  w.get('[data-testid="corpus-choice"]').element.dispatchEvent(
    new CustomEvent('change', { detail: { value } }),
  );
  await settle(w);
}

function api(w: VueWrapper): FormApi {
  return w.vm as unknown as FormApi;
}

function typeName(w: VueWrapper, value = 'Voorbeeld') {
  w.get('nldd-text-field').element.dispatchEvent(new CustomEvent('input', { detail: { value } }));
}

async function typePath(w: VueWrapper, value: string) {
  w.get('nldd-switch-field').element.dispatchEvent(new CustomEvent('change', { detail: { checked: true } }));
  await w.vm.$nextTick();
  w.findAll('nldd-text-field').at(-1)!.element.dispatchEvent(new CustomEvent('input', { detail: { value } }));
  await w.vm.$nextTick();
}

function draft(): Record<string, unknown> | null {
  const raw = sessionStorage.getItem('regelrecht.traject-create-draft');
  return raw ? (JSON.parse(raw) as Record<string, unknown>) : null;
}

function checkSignals(): AbortSignal[] {
  return apiFetchJson.mock.calls
    .filter(([url]) => url === '/api/trajects/corpus-check')
    .map(([, init]) => (init as { signal: AbortSignal }).signal);
}

function checkCalls(): unknown[] {
  return apiFetchJson.mock.calls
    .filter(([url]) => url === '/api/trajects/corpus-check')
    .map(([, init]) => JSON.parse((init as { body: string }).body));
}

describe('TrajectCreateForm', () => {
  it('preselects no corpus and refuses to build a payload without one', async () => {
    const w = await mountForm();
    expect(w.get('[data-testid="corpus-choice"]').attributes('value') ?? '').toBe('');
    expect(api(w).buildPayload().error).toBe('Naam is verplicht');
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().error).toMatch(/Kies een corpus/);
    expect(checkCalls()).toHaveLength(0);
  });

  it('lists likely corpora first and the central corpus last', async () => {
    const w = await mountForm();
    const values = w.findAll('nldd-menu-item').map((i) => i.attributes('value'));
    expect(values).toEqual([
      `${OWNER}/${REPO}`,
      `${OWNER}/notes-example`,
      'MinBZK/regelrecht-corpus',
    ]);
  });

  it('builds a central payload and warns that the work is public', async () => {
    const w = await mountForm();
    await choose(w, 'MinBZK/regelrecht-corpus');
    expect(w.find('[data-testid="corpus-public"]').exists()).toBe(true);
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().payload).toEqual({ name: 'Voorbeeld', description: '', central: true });
    expect(checkCalls()).toHaveLength(0);
  });

  it('shows the public notice for a public repository and not for a private one', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, readyOutcome({ private: b.repo_name !== 'notes-example' }));
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.find('[data-testid="corpus-public"]').exists()).toBe(false);
    await choose(w, `${OWNER}/notes-example`);
    expect(w.find('[data-testid="corpus-public"]').exists()).toBe(true);
  });

  it('accepts a typed repository URL and sends the default subpath', async () => {
    const w = await mountForm();
    await choose(w, `https://github.com/${OWNER}/${REPO}.git`);
    expect(checkCalls()).toEqual([{ repo_owner: OWNER, repo_name: REPO, repo_path: 'regulation/nl' }]);
    expect(w.get('[data-testid="corpus-ready"]').attributes('text')).toBe(
      '2 regelwerken met 3 versies gevonden in regulation/nl, op branch main.',
    );
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().payload).toEqual({
      name: 'Voorbeeld',
      description: '',
      repo_owner: OWNER,
      repo_name: REPO,
      repo_path: 'regulation/nl',
    });
  });

  it('ignores a check answer that arrives after a newer choice', async () => {
    const w = await mountForm();
    const pending: Record<string, (c: CorpusCheck) => void> = {};
    checkAnswer = (b) => new Promise((resolve) => (pending[b.repo_name] = resolve));
    await choose(w, `${OWNER}/first-example`);
    await choose(w, `${OWNER}/second-example`);
    pending['second-example']!(answer(OWNER, 'second-example', { status: 'blocked', message: 'Tweede' }));
    await settle(w);
    pending['first-example']!(answer(OWNER, 'first-example', { status: 'blocked', message: 'Eerste' }));
    await settle(w);
    expect(w.get('[data-testid="corpus-blocked"]').attributes('text')).toBe('Tweede');
    expect(checkSignals().map((signal) => signal.aborted)).toEqual([true, false]);
  });

  it('checks a typed path only once typing has paused', async () => {
    const w = await mountForm();
    await choose(w, `${OWNER}/${REPO}`);
    expect(checkCalls()).toHaveLength(1);
    await typePath(w, 'wet');
    await typePath(w, 'wetten');
    await new Promise((r) => setTimeout(r, 400));
    expect(checkCalls()).toHaveLength(1);
    await new Promise((r) => setTimeout(r, 500));
    await settle(w);
    expect(checkCalls()).toEqual([
      { repo_owner: OWNER, repo_name: REPO, repo_path: 'regulation/nl' },
      { repo_owner: OWNER, repo_name: REPO, repo_path: 'wetten' },
    ]);
  });

  it('blocks creation on a blocking finding', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, { status: 'blocked', message: 'Je hebt geen schrijfrechten.' });
    await choose(w, `${OWNER}/${REPO}`);
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().error).toBe('Je hebt geen schrijfrechten.');
  });

  it('lists versions that cannot be executed without blocking creation', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(
        b.repo_owner,
        b.repo_name,
        readyOutcome({ failures: [{ path: 'regulation/nl/wet/voorbeeld/2025-01-01.yaml', reason: 'ongeldige YAML' }] }),
      );
    await choose(w, `${OWNER}/${REPO}`);
    const banner = w.get('[data-testid="corpus-ready"]');
    expect(banner.attributes('variant')).toBe('warning');
    expect(banner.text()).toContain('ongeldige YAML');
    expect(banner.attributes('supporting-text')).toBe(
      '1 versie kan niet worden uitgevoerd. Je kunt het traject toch aanmaken.',
    );
    expect(w.find('[data-testid="corpus-more-failures"]').exists()).toBe(false);
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().payload).toBeDefined();
  });

  it('lists five refused versions and counts the rest', async () => {
    const w = await mountForm();
    const failures = Array.from({ length: 7 }, (_, i) => ({
      path: `regulation/nl/wet/voorbeeld_${i}/2025-01-01.yaml`,
      reason: 'ongeldige YAML',
    }));
    checkAnswer = async (b) => answer(b.repo_owner, b.repo_name, readyOutcome({ versions: 7, checked: 7, failures }));
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.findAll('[data-testid="corpus-ready"] li')).toHaveLength(5);
    expect(w.get('[data-testid="corpus-more-failures"]').text()).toBe('en nog 2 andere');
  });

  it('says an empty repository is set up on create', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, {
        status: 'empty',
        private: true,
        default_branch: 'main',
        setup_link: 'linked',
      });
    await choose(w, `${OWNER}/${REPO}`);
    const banner = w.get('[data-testid="corpus-empty"]');
    expect(banner.attributes('text')).toBe('Deze repository is nog leeg');
    expect(banner.attributes('supporting-text')).toBe(
      'Bij het aanmaken van het traject zet de editor er met jouw GitHub-account een README en de map regulation/nl in, op branch main.',
    );
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    expect(api(w).buildPayload().payload).toBeDefined();
  });

  it('leaves the folder out of the setup text for the repository root', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, {
        repo_path: null,
        status: 'empty',
        private: true,
        default_branch: 'main',
        setup_link: 'linked',
      });
    await choose(w, `${OWNER}/${REPO}`);
    await typePath(w, '');
    await new Promise((r) => setTimeout(r, 850));
    await settle(w);
    expect(w.get('[data-testid="corpus-empty"]').attributes('supporting-text')).toBe(
      'Bij het aanmaken van het traject zet de editor er met jouw GitHub-account een README in, op branch main.',
    );
  });

  it('shows why an empty repository cannot take another base branch', async () => {
    const w = await mountForm();
    const reason = "Deze repository is nog leeg. Bij het inrichten krijgt ze haar standaardbranch 'main'; kies die als basis.";
    checkAnswer = async (b) => answer(b.repo_owner, b.repo_name, { status: 'blocked', message: reason });
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.get('[data-testid="corpus-blocked"]').attributes('text')).toBe(reason);
    typeName(w);
    expect(api(w).buildPayload().error).toBe(reason);
  });

  it('asks to link an account before an empty repository can be set up', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, {
        status: 'empty',
        private: true,
        default_branch: 'main',
        setup_link: 'missing',
      });
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.get('[data-testid="corpus-blocked"]').attributes('text')).toMatch(/nog leeg.*Koppel/);
    w.get('nldd-text-field').element.dispatchEvent(
      new CustomEvent('input', { detail: { value: 'Voorbeeld' } }),
    );
    w.get('[data-testid="corpus-blocked"] nldd-button').element.dispatchEvent(new Event('click'));
    expect(connect).toHaveBeenCalled();
    expect(JSON.parse(sessionStorage.getItem('regelrecht.traject-create-draft')!)).toMatchObject({
      name: 'Voorbeeld',
      corpusText: `${OWNER}/${REPO}`,
    });
  });

  it('says when not every version was checked', async () => {
    const w = await mountForm();
    checkAnswer = async (b) => answer(b.repo_owner, b.repo_name, readyOutcome({ complete: false, checked: 1 }));
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.get('[data-testid="corpus-ready"]').attributes('supporting-text')).toContain(
      'Niet alles is gecontroleerd: 1 van de 3 versies.',
    );
  });

  it('says when the repository list is incomplete', async () => {
    apiFetchJson.mockImplementation(async (url: string) => {
      if (url === '/api/trajects/corpus-options') return { ...OPTIONS, complete: false };
      throw new Error(`unexpected ${url}`);
    });
    const w = await mountForm();
    expect(w.text()).toContain('Niet al je repositories staan in de lijst.');
  });

  it('hides the missing-link notice once the central corpus is chosen', async () => {
    apiFetchJson.mockImplementation(async (url: string) => {
      if (url === '/api/trajects/corpus-options') return { link: 'missing', repos: [], complete: true };
      throw new Error(`unexpected ${url}`);
    });
    const w = await mountForm();
    expect(w.find('[data-testid="corpus-link"]').exists()).toBe(true);
    await choose(w, 'MinBZK/regelrecht-corpus');
    expect(w.find('[data-testid="corpus-link"]').exists()).toBe(false);
  });

  it('says the visibility of a typed repository is unknown only when the check could not run', async () => {
    const w = await mountForm();
    let finish: (c: CorpusCheck) => void = () => {};
    checkAnswer = (b) =>
      new Promise((resolve) => {
        if (b.repo_name === 'typed-example') finish = resolve;
      });
    await choose(w, `${OWNER}/typed-example`);
    expect(w.find('[data-testid="corpus-checking"]').exists()).toBe(true);
    expect(w.find('[data-testid="corpus-public"]').exists()).toBe(false);
    expect(w.text()).not.toContain('openbaar is');
    finish(answer(OWNER, 'typed-example', { status: 'unavailable', message: 'GitHub reageerde niet.' }));
    await settle(w);
    expect(w.get('[data-testid="corpus-unavailable"]').attributes('supporting-text')).toContain(
      'Daardoor is ook niet bekend of de repository openbaar is.',
    );

    // A repository from the user's own list has a known visibility.
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, { status: 'unavailable', message: 'GitHub reageerde niet.' });
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.get('[data-testid="corpus-unavailable"]').attributes('supporting-text')).not.toContain('openbaar');
  });

  it('names the suggested folder on its button', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, readyOutcome({ regelwerken: 0, versions: 0, checked: 0, suggested_path: 'wetten' }));
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.get('[data-testid="corpus-nothing-found"] nldd-button').attributes('text')).toBe('Gebruik map wetten');
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, readyOutcome({ regelwerken: 0, versions: 0, checked: 0, suggested_path: '' }));
    await choose(w, `${OWNER}/other-example`);
    expect(w.get('[data-testid="corpus-nothing-found"] nldd-button').attributes('text')).toBe('Gebruik de hoofdmap');
  });

  it('keeps the draft through a create and does not clear it itself', async () => {
    const w = await mountForm();
    await choose(w, 'MinBZK/regelrecht-corpus');
    typeName(w, 'Bewaard');
    expect(api(w).buildPayload().payload).toBeDefined();
    expect(draft()).toMatchObject({ name: 'Bewaard', corpusText: 'MinBZK/regelrecht-corpus' });
  });

  it('tells "could not check" apart from "nothing found"', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, { status: 'unavailable', message: 'GitHub reageerde niet.' });
    await choose(w, `${OWNER}/${REPO}`);
    expect(w.find('[data-testid="corpus-unavailable"]').exists()).toBe(true);
    expect(w.find('[data-testid="corpus-nothing-found"]').exists()).toBe(false);

    checkAnswer = async (b) =>
      answer(b.repo_owner, b.repo_name, readyOutcome({ regelwerken: 0, versions: 0, checked: 0, suggested_path: 'wetten' }));
    await choose(w, `${OWNER}/other-example`);
    const nothing = w.get('[data-testid="corpus-nothing-found"]');
    expect(nothing.attributes('supporting-text')).toBe('Er staan wel regelwerken in wetten.');
  });

  it('restores the draft kept across the GitHub connect flow', async () => {
    sessionStorage.setItem(
      'regelrecht.traject-create-draft',
      JSON.stringify({ name: 'Bewaard', description: 'tekst', corpusText: '', advanced: false, baseBranch: '', repoPath: 'regulation/nl' }),
    );
    const w = await mountForm();
    api(w).reset();
    await settle(w);
    expect(w.get('nldd-text-field').attributes('value')).toBe('Bewaard');
  });

  // The combo box does not derive its text from a value that has no option yet.
  it.each([
    [`${OWNER}/${REPO}`, `${OWNER}/${REPO}`],
    ['MinBZK/regelrecht-corpus', 'Centraal corpus (MinBZK/regelrecht-corpus)'],
  ])('shows the restored corpus %s in the field', async (corpusText, shown) => {
    sessionStorage.setItem('regelrecht.traject-create-draft', JSON.stringify({ name: 'Bewaard', corpusText }));
    const w = await mountForm();
    await settle(w);
    expect(w.get('[data-testid="corpus-choice"]').attributes('text')).toBe(shown);
  });
});

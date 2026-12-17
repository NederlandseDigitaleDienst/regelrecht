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

type CheckBody = { repo_owner: string; repo_name: string; base_branch?: string };
let checkAnswer: (body: CheckBody) => Promise<CorpusCheck>;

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
    expect(w.get('[data-testid="traject-mode"]').attributes('value')).toBe('new');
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

// ---------------------------------------------------------------------------
// Importing an existing traject
// ---------------------------------------------------------------------------

const TRAJECT_BRANCH = 'traject/tarief-wijziging-1a2b3c4d';

/** A check answer that echoes the branch it was asked about. */
function echo(b: CheckBody, outcome: Record<string, unknown>): CorpusCheck {
  return { ...answer(b.repo_owner, b.repo_name, outcome), base_branch: b.base_branch ?? null } as CorpusCheck;
}

async function setMode(w: VueWrapper, value: 'new' | 'import') {
  w.get('[data-testid="traject-mode"]').element.dispatchEvent(new CustomEvent('change', { detail: { value } }));
  await settle(w);
}

async function chooseBranch(w: VueWrapper, value: string) {
  w.get('[data-testid="branch-choice"]').element.dispatchEvent(new CustomEvent('change', { detail: { value } }));
  await settle(w);
}

function nameField(w: VueWrapper) {
  return w.get('nldd-form-field[label="Naam"] nldd-text-field');
}

function fieldLabels(w: VueWrapper): string[] {
  return w.findAll('nldd-form-field[label]').map((f) => f.attributes('label')!);
}

async function showAdvanced(w: VueWrapper) {
  w.get('nldd-switch-field').element.dispatchEvent(new CustomEvent('change', { detail: { checked: true } }));
  await settle(w);
}

async function mountImport() {
  checkAnswer = async (b) =>
    echo(
      b,
      readyOutcome({
        checked_branch: b.base_branch ?? 'main',
        branches: ['main', 'develop', TRAJECT_BRANCH],
      }),
    );
  const w = await mountForm();
  await setMode(w, 'import');
  return w;
}

describe('TrajectCreateForm importing an existing traject', () => {
  it('starts on a new traject and names the button after the mode', async () => {
    const w = await mountForm();
    expect(w.get('[data-testid="traject-mode"]').attributes('value')).toBe('new');
    const button = () => w.get('nldd-form-actions nldd-button');
    expect(button().attributes('text')).toBe('Maak traject aan');
    await setMode(w, 'import');
    expect(button().attributes('text')).toBe('Importeer traject');
  });

  it('does not claim a branch is created while importing', async () => {
    sessionStorage.setItem('regelrecht.traject-create-draft', JSON.stringify({ mode: 'import' }));
    const w = mount(TrajectCreateForm, { props: { busy: true } });
    await settle(w);
    const busy = w.get('nldd-activity-indicator').attributes('text')!;
    expect(busy).toBe('Traject wordt geïmporteerd - dit kan even duren.');
    expect(busy).not.toContain('branch');
  });

  it('asks for corpus, branch, folder, name and description, without a base branch', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await showAdvanced(w);
    expect(fieldLabels(w)).toEqual(['Corpus', 'Branch', 'Map met regelwerken', 'Naam', 'Beschrijving']);

    await setMode(w, 'new');
    expect(fieldLabels(w)).toEqual(['Naam', 'Beschrijving', 'Corpus', 'Basisbranch', 'Map met regelwerken']);
  });

  it('shows the branch field before a repository is chosen, with nothing chosen', async () => {
    const w = await mountImport();
    const field = w.get('[data-testid="branch-choice"]');
    expect(field.attributes('value') ?? '').toBe('');
    expect(field.attributes('placeholder')).toBe('Kies eerst een repository');
    expect(w.get('[data-testid="branch-help"]').text()).toBe(
      'De editor slaat je wijzigingen direct op deze branch op; er komt geen nieuwe branch bij. Werk je ook in een eigen kloon van de repository, haal dan eerst de wijzigingen op (git pull). Bij het opslaan schrijft de editor het bestand opnieuw weg, waardoor commentaar met # verdwijnt.',
    );
  });

  it('does not offer the central corpus and explains when it is typed', async () => {
    const w = await mountImport();
    const values = w.findAll('nldd-menu-item').map((i) => i.attributes('value'));
    expect(values).not.toContain('MinBZK/regelrecht-corpus');
    await choose(w, 'MinBZK/regelrecht-corpus');
    const banner = w.get('[data-testid="import-central"]');
    expect(banner.attributes('text')).toBe('Het centrale corpus kun je niet importeren. Kies een eigen repository.');
    expect(w.find('[data-testid="corpus-public"]').exists()).toBe(false);
    nameField(w).element.dispatchEvent(new CustomEvent('input', { detail: { value: 'Voorbeeld' } }));
    expect(api(w).buildPayload().error).toBe('Het centrale corpus kun je niet importeren. Kies een eigen repository.');
    expect(checkCalls()).toHaveLength(0);
  });

  it('lists the branches traject branches first and holds back the result until one is chosen', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    expect(checkCalls()).toEqual([{ repo_owner: OWNER, repo_name: REPO, repo_path: 'regulation/nl' }]);
    const branches = w.findAll('[data-testid="branch-choice"] nldd-menu-item').map((i) => i.attributes('value'));
    expect(branches).toEqual([TRAJECT_BRANCH, 'main', 'develop']);
    expect(w.find('[data-testid="corpus-ready"]').exists()).toBe(false);
    nameField(w).element.dispatchEvent(new CustomEvent('input', { detail: { value: 'Voorbeeld' } }));
    expect(api(w).buildPayload().error).toBe('Kies de branch die je wilt importeren.');
  });

  it('checks the chosen branch and imports it', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await chooseBranch(w, TRAJECT_BRANCH);
    expect(checkCalls().at(-1)).toEqual({
      repo_owner: OWNER,
      repo_name: REPO,
      base_branch: TRAJECT_BRANCH,
      repo_path: 'regulation/nl',
    });
    expect(w.get('[data-testid="corpus-ready"]').attributes('text')).toBe(
      `2 regelwerken met 3 versies gevonden in regulation/nl, op branch ${TRAJECT_BRANCH}.`,
    );
    // The list stays while the branch is checked.
    expect(w.findAll('[data-testid="branch-choice"] nldd-menu-item')).toHaveLength(3);
    expect(api(w).buildPayload().payload).toEqual({
      name: 'Tarief wijziging',
      description: '',
      repo_owner: OWNER,
      repo_name: REPO,
      existing_branch: TRAJECT_BRANCH,
      repo_path: 'regulation/nl',
    });
  });

  it('names the traject after the branch but never overwrites a typed name', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await chooseBranch(w, TRAJECT_BRANCH);
    expect(nameField(w).attributes('value')).toBe('Tarief wijziging');
    await chooseBranch(w, 'nieuwe-regels');
    expect(nameField(w).attributes('value')).toBe('Nieuwe regels');
    nameField(w).element.dispatchEvent(new CustomEvent('input', { detail: { value: 'Eigen naam' } }));
    await chooseBranch(w, 'develop');
    expect(nameField(w).attributes('value')).toBe('Eigen naam');
  });

  it('drops the branch and the name made from it when another repository is chosen', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await chooseBranch(w, TRAJECT_BRANCH);
    await choose(w, `${OWNER}/notes-example`);
    expect(w.get('[data-testid="branch-choice"]').attributes('value') ?? '').toBe('');
    expect(nameField(w).attributes('value') ?? '').toBe('');
    expect(checkCalls().at(-1)).toEqual({ repo_owner: OWNER, repo_name: 'notes-example', repo_path: 'regulation/nl' });
  });

  it('does not carry a name made from the branch over to a new traject', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await chooseBranch(w, TRAJECT_BRANCH);
    await setMode(w, 'new');
    expect(nameField(w).attributes('value') ?? '').toBe('');
    await setMode(w, 'import');
    expect(nameField(w).attributes('value')).toBe('Tarief wijziging');
    nameField(w).element.dispatchEvent(new CustomEvent('input', { detail: { value: 'Eigen naam' } }));
    await setMode(w, 'new');
    expect(nameField(w).attributes('value')).toBe('Eigen naam');
  });

  it('blocks importing an empty repository', async () => {
    const w = await mountForm();
    checkAnswer = async (b) =>
      echo(b, { status: 'empty', private: true, default_branch: 'main', setup_link: 'linked' });
    await setMode(w, 'import');
    await choose(w, `${OWNER}/${REPO}`);
    const text = 'Deze repository is nog leeg. Er is dus geen branch om te importeren.';
    expect(w.get('[data-testid="corpus-blocked"]').attributes('text')).toBe(text);
    expect(w.find('[data-testid="corpus-empty"]').exists()).toBe(false);
    await chooseBranch(w, 'main');
    nameField(w).element.dispatchEvent(new CustomEvent('input', { detail: { value: 'Voorbeeld' } }));
    expect(api(w).buildPayload().error).toBe(text);
  });

  it('keeps mode and branch in the draft and restores them', async () => {
    const w = await mountImport();
    await choose(w, `${OWNER}/${REPO}`);
    await chooseBranch(w, TRAJECT_BRANCH);
    expect(api(w).buildPayload().payload).toBeDefined();
    expect(draft()).toMatchObject({ mode: 'import', branch: TRAJECT_BRANCH, name: 'Tarief wijziging' });

    const restored = await mountForm();
    expect(restored.get('[data-testid="traject-mode"]').attributes('value')).toBe('import');
    const field = restored.get('[data-testid="branch-choice"]');
    expect(field.attributes('value')).toBe(TRAJECT_BRANCH);
    expect(field.attributes('text')).toBe(TRAJECT_BRANCH);
    expect(nameField(restored).attributes('value')).toBe('Tarief wijziging');
  });
});

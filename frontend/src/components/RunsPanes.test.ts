import { describe, it, expect, vi, beforeAll, beforeEach, afterEach } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { installTestCorpus } from '../test-utils/corpusSetup';
import { makeRun } from '../test-utils/runFixtures';
import RunsListPane from './RunsListPane.vue';
import RunDetailPane from './RunDetailPane.vue';
import { useTrajectRunsStore } from '../stores/trajectRuns';

const apiFetchJson = vi.fn();
vi.mock('../lib/apiFetch', async (importOriginal) => ({
  ...(await importOriginal()),
  apiFetchJson: (...a: unknown[]) => apiFetchJson(...a),
}));

// The stop request goes through useTasks, which uses the shared apiFetch.
const apiFetch = vi.fn();
vi.mock('@regelrecht/frontend-shared', async (importOriginal) => ({
  ...(await importOriginal()),
  apiFetch: (...a: unknown[]) => apiFetch(...a),
}));

// The stop confirmation is an nldd-modal-dialog, driven imperatively.
let confirmShown = false;
beforeAll(() => {
  if (typeof customElements !== 'undefined' && !customElements.get('nldd-modal-dialog')) {
    class NddModalDialogTestStub extends HTMLElement {
      show() { confirmShown = true; }
      hide() { confirmShown = false; }
    }
    customElements.define('nldd-modal-dialog', NddModalDialogTestStub);
  }
});

const RUNS = [
  makeRun({ job_id: 'running', status: 'processing', completed_at: null }),
  makeRun({ job_id: 'failed', status: 'failed', attempts: 3, error: 'geen geldige YAML na 3 pogingen' }),
  makeRun({ job_id: 'done', articles_total: 12, articles_with_machine_readable: 9, coverage_score: 0.75, tasks_open: 2, tasks_open_mine: 2, tasks_approved: 1 }),
  makeRun({ job_id: 'bobs', requested_by_name: 'Bob Voorbeeld', tasks_open: 3, tasks_open_mine: 0 }),
  makeRun({ job_id: 'retry', job_type: 'traject_harvest', law_id: 'BWBR0004044', status: 'pending', attempts: 1, completed_at: null, error: 'wetten.overheid.nl antwoordde niet' }),
];

// Runs a member stopped: one that ended, one still winding down.
const STOPPED_RUNS = [
  makeRun({ job_id: 'stopped', status: 'cancelled' }),
  makeRun({ job_id: 'stopping', status: 'processing', completed_at: null, cancel_requested_at: '2026-12-03T10:00:00Z' }),
];

describe('RunsListPane', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    installTestCorpus();
    apiFetchJson.mockReset();
    apiFetchJson.mockResolvedValue({ runs: RUNS });
  });
  afterEach(() => useTrajectRunsStore().stop());

  async function mountList(props: { lawId?: string | null; bwbId?: string | null } = {}) {
    const wrapper = mount(RunsListPane, {
      props: { trajectRef: 't-abcd1234', lawId: 'wet_op_de_zorgtoeslag', bwbId: 'BWBR0018451', ...props },
    });
    await flushPromises();
    return wrapper;
  }

  it('asks for the runs of its law, with the harvest that fetched it', async () => {
    await mountList();
    expect(apiFetchJson).toHaveBeenCalledWith(
      '/api/trajects/t-abcd1234/runs?law_id=wet_op_de_zorgtoeslag&bwb_id=BWBR0018451',
    );
  });

  it('loads nothing without a law', async () => {
    const wrapper = await mountList({ lawId: null });
    expect(apiFetchJson).not.toHaveBeenCalled();
    expect(wrapper.find('nldd-list-item').exists()).toBe(false);
  });

  it('lists what is going above what is done, without the law the page names', async () => {
    const wrapper = await mountList();
    expect(wrapper.findAll('h4').map((h) => h.text())).toEqual(['Bezig', 'Afgerond']);
    const rows = wrapper.findAll('nldd-list-item');
    expect(rows).toHaveLength(5);
    // A running run shows an activity indicator, a finished one an icon.
    // Order: running and retrying first, then the finished ones.
    expect(rows[0]!.find('nldd-activity-indicator').exists()).toBe(true);
    // The row is a button named by its title; the indicator only says "Bezig".
    expect(rows[0]!.get('nldd-activity-indicator').attributes('text')).toBe('Bezig');
    expect(rows[0]!.get('nldd-text-cell').attributes('text')).toBe('Verrijking');
    expect(rows[1]!.get('nldd-text-cell').attributes('text')).toBe('Ophalen van wetten.overheid.nl');
    expect(rows[2]!.get('nldd-icon-cell').attributes('icon')).toBe('exclamation-circle-filled');
    expect(rows[2]!.get('nldd-icon-cell').attributes('color')).toBe('critical');
    expect(rows[2]!.get('nldd-text-cell').attributes('text')).toBe('Verrijking');
    expect(rows[3]!.get('nldd-icon-cell').attributes('icon')).toBe('done');
  });

  it('marks a stopped run with a stop icon', async () => {
    apiFetchJson.mockResolvedValue({ runs: [STOPPED_RUNS[0]] });
    const wrapper = await mountList();
    expect(wrapper.get('nldd-icon-cell').attributes('icon')).toBe('stop');
    expect(wrapper.get('nldd-text-cell').attributes('supporting-text')).toContain('Gestopt');
  });

  it('emits the run clicked', async () => {
    const wrapper = await mountList();
    await wrapper.findAll('nldd-list-item')[3]!.trigger('click');
    expect(wrapper.emitted('select')?.[0]).toEqual(['done']);
  });

  it('says so when the law has no runs yet', async () => {
    apiFetchJson.mockResolvedValue({ runs: [] });
    const wrapper = await mountList();
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Nog geen verwerkingen');
  });
});

// An enrichment whose provider is held back, with one provider that is free.
const WAITING_RUN = makeRun({
  job_id: 'waiting',
  status: 'pending',
  attempts: 0,
  started_at: null,
  completed_at: null,
  provider: 'claude',
  waiting: { reason: 'hourly_limit', provider: 'claude', until: '2026-12-15T14:00:00Z', alternatives: ['opencode'] },
});

describe('RunDetailPane', () => {
  beforeEach(() => {
    apiFetch.mockReset();
    confirmShown = false;
    setActivePinia(createPinia());
    const store = useTrajectRunsStore();
    store.runs = [...RUNS, ...STOPPED_RUNS, WAITING_RUN];
    store.loaded = true;
  });

  function rows(wrapper: ReturnType<typeof mount>) {
    return Object.fromEntries(
      wrapper.findAll('nldd-list-item').map((row) => {
        const [label, value] = row.findAll('nldd-text-cell').map((c) => c.attributes('text'));
        return [label, value];
      }),
    );
  }

  it('shows the outcome of an enrichment and links to its open proposals', async () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'done' } });
    await flushPromises();
    expect(rows(wrapper)).toMatchObject({
      Status: 'Klaar',
      'Aangevraagd door': 'Alice Voorbeeld',
      Duur: '12 min',
      'Uitvoerbare artikelen': '9 van 12',
      'Nieuw verrijkt': '75% van de artikelen die nog niet uitvoerbaar waren',
      Beoordeling: '1 overgenomen, 2 open',
    });
    // The page is the law's own, so the one button leads to its open proposals.
    const buttons = wrapper.findAll('nldd-button');
    expect(buttons.map((b) => b.attributes('text'))).toEqual(['Beoordeel 2 open voorstellen']);
    await buttons[0]!.trigger('click');
    expect(wrapper.emitted('open-tasks')?.[0]).toEqual(['wet_op_de_zorgtoeslag']);
  });

  it('lays out its rows like the table on Algemeen', async () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'done' } });
    await flushPromises();
    const [label, value] = wrapper.get('nldd-list-item').findAll('nldd-text-cell');
    expect(label!.attributes('width')).toBe('200px');
    expect(value!.attributes('horizontal-alignment')).toBe('right');
  });

  // Review tasks go to the requester, and Taken lists only your own: a button
  // would lead someone else to an empty list.
  it('says whose open proposals they are when they are not yours', async () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'bobs' } });
    await flushPromises();
    expect(wrapper.get('nldd-rich-text').text()).toContain('3 voorstellen wachten op beoordeling door Bob Voorbeeld');
    expect(wrapper.find('nldd-button').exists()).toBe(false);
  });

  it('shows why a run waits for its next attempt, without the old attempt\'s times', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'retry' } });
    expect(rows(wrapper)).toMatchObject({ Status: 'Nieuwe poging (2 van 3)' });
    expect(rows(wrapper)).not.toHaveProperty('Gestart');
    expect(rows(wrapper)).not.toHaveProperty('Loopt al');
    expect(wrapper.get('nldd-rich-text').text()).toContain('wetten.overheid.nl antwoordde niet');
  });

  it('shows the error of a failed run, without a button', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'failed' } });
    expect(rows(wrapper)).toMatchObject({ Status: 'Mislukt' });
    expect(wrapper.get('nldd-rich-text').text()).toContain('geen geldige YAML na 3 pogingen');
    expect(wrapper.find('nldd-button').exists()).toBe(false);
  });

  it('says so for a run that is not in the list', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'gone' } });
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Deze verwerking staat niet (meer) in de lijst');
  });

  it('says a stopped run was stopped, and when', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'stopped', trajectRef: 't-abcd1234' } });
    expect(rows(wrapper)).toMatchObject({ Status: 'Gestopt', Gestopt: expect.any(String) });
    expect(wrapper.find('[data-testid="stop-run-btn"]').exists()).toBe(false);
  });

  it('offers no second stop on a run that is being stopped', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'stopping', trajectRef: 't-abcd1234' } });
    expect(rows(wrapper)).toMatchObject({ Status: 'Wordt gestopt' });
    expect(wrapper.find('[data-testid="stop-run-btn"]').exists()).toBe(false);
  });

  it('offers no stop without the traject to stop it in', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'running' } });
    expect(wrapper.find('[data-testid="stop-run-btn"]').exists()).toBe(false);
  });

  it('stops a running enrichment after the confirmation, then reloads the runs', async () => {
    const store = useTrajectRunsStore();
    const refresh = vi.spyOn(store, 'refresh').mockResolvedValue();
    const wrapper = mount(RunDetailPane, { props: { jobId: 'running', trajectRef: 't-abcd1234' }, attachTo: document.body });
    await wrapper.get('[data-testid="stop-run-btn"]').trigger('click');
    expect(confirmShown).toBe(true);
    expect(apiFetch).not.toHaveBeenCalled();

    apiFetch.mockResolvedValue({ status: 200, json: async () => ({ state: 'stopping' }) });
    await wrapper.get('[data-testid="confirm-stop-run"]').trigger('click');
    await flushPromises();
    expect(apiFetch).toHaveBeenCalledWith('/api/trajects/t-abcd1234/runs/running', { method: 'DELETE' });
    expect(refresh).toHaveBeenCalled();
    wrapper.unmount();
  });

  it('says what a waiting enrichment waits for, and offers the provider that is free', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    expect(rows(wrapper).Status).toMatch(/^Wacht op de uurlimiet van Claude, kan om \d{2}:00 starten$/);
    expect(wrapper.get('[data-testid="switch-provider-btn"]').attributes('text')).toBe('Nu verrijken met VLAM');
    // It can still be stopped as well.
    expect(wrapper.find('[data-testid="stop-run-btn"]').exists()).toBe(true);
  });

  it('offers no other provider on a run that does not wait, or without the traject', () => {
    for (const props of [
      { jobId: 'retry', trajectRef: 't-abcd1234' },
      { jobId: 'running', trajectRef: 't-abcd1234' },
      { jobId: 'waiting' },
    ]) {
      const wrapper = mount(RunDetailPane, { props });
      expect(wrapper.find('[data-testid="switch-provider-btn"]').exists()).toBe(false);
    }
  });

  it('moves a waiting enrichment to the free provider, then reloads the runs', async () => {
    const store = useTrajectRunsStore();
    const refresh = vi.spyOn(store, 'refresh').mockImplementation(async () => {
      store.runs = [makeRun({ ...WAITING_RUN, provider: 'opencode', waiting: null })];
    });
    apiFetch.mockResolvedValue({ status: 200, json: async () => ({ provider: 'opencode' }) });
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    await wrapper.get('[data-testid="switch-provider-btn"]').trigger('click');
    await flushPromises();
    expect(apiFetch).toHaveBeenCalledWith('/api/trajects/t-abcd1234/runs/waiting/provider', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ provider: 'opencode' }),
      allowStatuses: [409],
    });
    expect(refresh).toHaveBeenCalled();
    expect(rows(wrapper).Status).toBe('In de wachtrij');
    expect(wrapper.find('[data-testid="switch-provider-btn"]').exists()).toBe(false);
    expect(wrapper.find('nldd-inline-dialog').exists()).toBe(false);
  });

  it('says so when the enrichment already started or stopped, and reloads the runs', async () => {
    const store = useTrajectRunsStore();
    const refresh = vi.spyOn(store, 'refresh').mockImplementation(async () => {
      store.runs = [makeRun({ ...WAITING_RUN, status: 'processing', waiting: null })];
    });
    apiFetch.mockImplementation(async (url: string) =>
      url.endsWith('/provider')
        ? { status: 409, ok: false, json: async () => ({}) }
        : { status: 200, json: async () => ({ tasks: [], running: [] }) },
    );
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    await wrapper.get('[data-testid="switch-provider-btn"]').trigger('click');
    await flushPromises();
    expect(refresh).toHaveBeenCalled();
    expect(wrapper.get('[data-testid="switch-notice"]').attributes('text')).toBe(
      'Deze verrijking is al gestart of gestopt.',
    );
    expect(rows(wrapper).Status).toBe('Bezig');
    expect(wrapper.find('[data-testid="switch-provider-btn"]').exists()).toBe(false);
  });

  it('gives the reason the server gives for a refusal, until the runs change or another run opens', async () => {
    const store = useTrajectRunsStore();
    vi.spyOn(store, 'refresh').mockImplementation(async () => {
      store.runs = [...store.runs];
    });
    apiFetch.mockImplementation(async (url: string) =>
      url.endsWith('/provider')
        ? {
            status: 409,
            ok: false,
            headers: { get: () => 'text/plain; charset=utf-8' },
            text: async () => 'Dit taalmodel wacht nu zelf op zijn uurlimiet.',
          }
        : { status: 200, json: async () => ({ tasks: [], running: [] }) },
    );
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    const notice = () => wrapper.find('[data-testid="switch-notice"]');
    await wrapper.get('[data-testid="switch-provider-btn"]').trigger('click');
    await flushPromises();
    expect(notice().attributes('text')).toBe('Dit taalmodel wacht nu zelf op zijn uurlimiet.');

    // The next poll replaces the runs.
    store.runs = [...store.runs];
    await flushPromises();
    expect(notice().exists()).toBe(false);

    await wrapper.get('[data-testid="switch-provider-btn"]').trigger('click');
    await flushPromises();
    expect(notice().exists()).toBe(true);
    await wrapper.setProps({ jobId: 'running' });
    expect(notice().exists()).toBe(false);
  });

  it('sends one request when the button is clicked twice in a row', async () => {
    const store = useTrajectRunsStore();
    vi.spyOn(store, 'refresh').mockResolvedValue();
    let answer: (res: unknown) => void = () => {};
    apiFetch.mockImplementation((url: string) =>
      url.endsWith('/provider')
        ? new Promise((resolve) => { answer = resolve; })
        : Promise.resolve({ status: 200, json: async () => ({ tasks: [], running: [] }) }),
    );
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    const button = () => wrapper.get('[data-testid="switch-provider-btn"]');
    await button().trigger('click');
    expect(button().attributes('disabled')).toBeDefined();
    await button().trigger('click');
    const sent = () => apiFetch.mock.calls.filter(([url]) => String(url).endsWith('/provider')).length;
    expect(sent()).toBe(1);

    answer({ status: 200, json: async () => ({ provider: 'opencode' }) });
    await flushPromises();
    expect(button().attributes('disabled')).toBeUndefined();
    expect(sent()).toBe(1);
  });

  // The proposed action stands out; stopping stays the lesser one.
  it('makes the other provider the primary action, beside a secondary stop', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    expect(wrapper.get('[data-testid="switch-provider-btn"]').attributes('appearance')).toBe('primary');
    expect(wrapper.get('[data-testid="stop-run-btn"]').attributes('appearance')).toBe('secondary');
  });

  it('names the language model as the menu does, not by its id', () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    expect(rows(wrapper).Taalmodel).toBe('Claude');
  });

  it('says so when moving to another provider fails', async () => {
    apiFetch.mockRejectedValue(new Error('403'));
    const store = useTrajectRunsStore();
    vi.spyOn(store, 'refresh').mockResolvedValue();
    const wrapper = mount(RunDetailPane, { props: { jobId: 'waiting', trajectRef: 't-abcd1234' } });
    await wrapper.get('[data-testid="switch-provider-btn"]').trigger('click');
    await flushPromises();
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe(
      'Wisselen van taalmodel is mislukt. Probeer het opnieuw.',
    );
  });

  it('says so when stopping fails', async () => {
    const wrapper = mount(RunDetailPane, { props: { jobId: 'running', trajectRef: 't-abcd1234' } });
    await wrapper.get('[data-testid="stop-run-btn"]').trigger('click');
    apiFetch.mockRejectedValue(new Error('403'));
    await wrapper.get('[data-testid="confirm-stop-run"]').trigger('click');
    await flushPromises();
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Stoppen is mislukt. Probeer het opnieuw.');
  });
});

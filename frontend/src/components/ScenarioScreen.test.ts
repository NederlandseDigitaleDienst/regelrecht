/** The scenario tab's two views of one open file. */
import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as yaml from 'js-yaml';
import { createPinia, setActivePinia } from 'pinia';
import ScenarioScreen from './ScenarioScreen.vue';
import type { EditorEngine } from '../composables/useEngine';
import type { MappedArticle } from '../scenario/useScenarioEnvironment';
import { FEATURE, GRANT, MEANS, REGULATION } from '../scenario/tree/fixture';
import { useFeatureFlagsStore } from '../stores/featureFlags';
import { useOpenScenariosStore } from '../stores/openScenarios';
import { installTestCorpus } from '../test-utils/corpusSetup';
import { res, stubFetch } from '../test-utils/fetchStubs';

const FILE = { trajectRef: 'tr-12345678', lawId: 'wet_boomtoelage', filename: 'boom.feature' };

/** Stands in for the engine: the grant is given to who has a tree. */
function fakeEngine(): EditorEngine {
  let row: Record<string, unknown> = {};
  return {
    hasLaw: () => true, loadLaw: () => 'x', clearDataSources: () => {},
    registerDataSource: (_n: string, _k: string, rows: Record<string, unknown>[]) => { row = rows[0] ?? {}; },
    executeWithTrace: () => ({ outputs: { heeft_recht: row.heeft_boom === true } }),
  } as unknown as EditorEngine;
}

let wrapper: ReturnType<typeof mount> | null = null;
async function open(flag: boolean) {
  setActivePinia(createPinia());
  const flags = useFeatureFlagsStore();
  flags.flags = { ...flags.flags, 'panel.scenario_tree': flag };
  const laws = { wet_boomtoelage: GRANT, wet_vermogen: MEANS, regeling_boomtoelage: REGULATION };
  installTestCorpus({ [FILE.trajectRef]: { laws, implementors: { wet_boomtoelage: ['regeling_boomtoelage'] } } }, FILE.trajectRef);
  stubFetch(async () => res({ body: FEATURE, etag: '"v1"' }));
  const law = yaml.load(GRANT) as { articles: MappedArticle[] };
  wrapper = mount(ScenarioScreen, {
    props: { ...FILE, engine: fakeEngine(), engineReady: true, lawYaml: GRANT, articles: law.articles },
    global: { stubs: { teleport: true } },
  });
  await flushPromises();
  await vi.waitFor(() => { if (wrapper!.find('[data-testid="scenario-item-0"]').exists() === false) throw new Error('not loaded'); });
  return wrapper;
}
async function toTree(w: ReturnType<typeof mount>) {
  await w.find('[data-testid="scenario-view-switch"]').trigger('change', { detail: { value: 'tree' } });
  await vi.waitFor(() => { if (!w.find('[data-testid="provision-regeling_boomtoelage#2"]').exists()) throw new Error('no tree'); });
  await flushPromises();
}
const file = () => useOpenScenariosStore().open(FILE);

beforeEach(() => { vi.restoreAllMocks(); });
afterEach(() => { wrapper?.unmount(); wrapper = null; });

describe('ScenarioScreen', () => {
  it('has only the form without the flag, and starts with it otherwise', async () => {
    const off = await open(false);
    expect(off.find('[data-testid="scenario-view-switch"]').exists()).toBe(false);
    off.unmount();
    const on = await open(true);
    expect(on.find('[data-testid="scenario-result-pane"]').exists()).toBe(true);
    expect(on.find('[data-testid="provision-tree"]').exists()).toBe(false);
  });

  it('shows the values where the law asks for them, and what nobody asks for', async () => {
    const w = await open(true);
    await toTree(w);
    const means = w.find('[data-testid="provision-wet_vermogen#7"]');
    expect(means.find('[data-testid="fact-100000009|register.spaargeld"]').exists()).toBe(true);
    expect(w.find('[data-testid="party-panel"]').html()).toContain('Geen bepaling vraagt dit (1)');
    expect(w.find('[data-testid="tree-outcome"]').html()).toContain('Heeft recht: ja');
  });

  it('puts who takes part in sight beside the tree, one switch from the scenarios', async () => {
    const w = await open(true);
    expect(w.find('[data-testid="party-panel"]').exists()).toBe(false);
    await toTree(w);
    expect(w.find('[data-testid="party-panel"]').exists()).toBe(true);
    expect(w.find('[data-testid="party-bsn|100000009"]').html()).toContain('Hierover gaat de beslissing');
    expect(w.find('[data-testid="party-authority"]').html()).toContain('Niet vastgelegd');
    expect(w.find('[data-testid="scenario-item-1"]').exists()).toBe(false);
    await w.find('[data-testid="scenario-sidebar-switch"]').trigger('change', { detail: { value: 'scenarios' } });
    expect(w.find('[data-testid="scenario-item-1"]').exists()).toBe(true);
  });

  it('edits the same file as the form', async () => {
    const w = await open(true);
    await toTree(w);
    await w.find('[data-testid="fact-100000009|register.heeft_boom"]').trigger('click');
    await w.find('[data-testid="fact-value"] nldd-switch-field').trigger('change', { detail: { checked: false } });
    expect(String(file().values.value[0]!.dataSources[0]!.rows[0]!.heeft_boom)).toBe('false');
    expect(w.find('[data-testid="save-scenarios-btn"]').exists()).toBe(true);
    await vi.waitFor(() => expect(w.find('[data-testid="tree-outcome"]').html()).toContain('Heeft recht: nee'));
  });

  it('keeps a draft proposal when the pointer crosses the tree', async () => {
    const w = await open(true);
    await toTree(w);
    await w.find('[data-testid="proposal-start"]').trigger('click');
    await w.find('[data-testid="proposal-text"]').trigger('input', { detail: { value: 'peildatum' } });
    await w.find('[data-testid="provision-wet_vermogen#7"]').trigger('mouseover');
    expect(w.find('[data-testid="proposal-text"]').attributes('value')).toBe('peildatum');
    await w.find('[data-testid="proposal-add"]').trigger('click');
    expect(file().comments.value[0]).toContain('# voorstel [wet_boomtoelage#1] ontbreekt: peildatum');
  });

  it('keeps a judgement and a proposal as comments in the scenario', async () => {
    const w = await open(true);
    await toTree(w);
    await w.find('[data-testid="fact-100000009|register.spaargeld"]').trigger('click');
    await w.find('[data-testid="fact-crucial"]').trigger('change', { detail: { checked: true } });
    await w.find('[data-testid="proposal-start"]').trigger('click');
    await w.find('[data-testid="proposal-text"]').trigger('input', { detail: { value: 'spaargeld: peildatum noemen' } });
    await w.find('[data-testid="proposal-add"]').trigger('click');
    const lines = file().comments.value[0]!;
    expect(lines).toContain('# vrije opmerking');
    expect(lines.slice(0, 2)).toEqual(['# entiteit aanvrager [bsn 100000009]: register.heeft_boom', '# vrije opmerking']);
    expect(lines).toContain('# cruciaal [bsn 100000009] register.spaargeld');
    expect(lines).toContain('# voorstel [wet_vermogen#7] anders: spaargeld: peildatum noemen');
    expect(file().editedText()).toContain('# vrije opmerking');
  });
});

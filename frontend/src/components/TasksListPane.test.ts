import { describe, it, expect, vi, beforeAll, beforeEach, afterEach } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import type { DOMWrapper, VueWrapper } from '@vue/test-utils';
import type { RouteLocationRaw } from 'vue-router';
// De echte app-router, alleen voor `resolve` in de router-stub verderop: de
// href van het Beoordelen-item hoort uit de route-definities van de app te
// komen, niet uit een handgemaakte url.
import appRouter from '../router';
import { testingPinia, mockedStore } from '../test-utils/testingPinia';
import { makeRun } from '../test-utils/runFixtures';
import type { TrajectRun } from '../lib/trajectRuns';

// nldd-sheet compileert tot een kaal custom element; de details-sheet stuurt
// het imperatief aan met show()/hide(). Zelfde stub als MobileTrajectSheet.test.js.
let sheetShown = false;
// The Verwerpen confirmation is an nldd-modal-dialog, driven the same way.
let confirmShown = false;
beforeAll(() => {
  if (typeof customElements !== 'undefined' && !customElements.get('nldd-sheet')) {
    class NddSheetTestStub extends HTMLElement {
      show() { sheetShown = true; }
      hide() { sheetShown = false; }
    }
    customElements.define('nldd-sheet', NddSheetTestStub);
  }
  if (typeof customElements !== 'undefined' && !customElements.get('nldd-modal-dialog')) {
    class NddModalDialogTestStub extends HTMLElement {
      show() { confirmShown = true; }
      hide() { confirmShown = false; }
    }
    customElements.define('nldd-modal-dialog', NddModalDialogTestStub);
  }
});

// Route useTasks.js's network leg through a controllable spy - same pattern
// as useTasks.test.js. Only apiFetch is replaced; the rest of the package
// stays real, because the app router (imported above) pulls useAuth from it
// through AppShell.
const apiFetch = vi.fn();
vi.mock('@regelrecht/frontend-shared', async (importOriginal) => ({
  ...(await importOriginal()),
  apiFetch: (...a: unknown[]) => apiFetch(...a),
}));

vi.mock('../lib/apiFetch', async (importOriginal) => ({
  ...(await importOriginal()),
  apiFetch: (...a: unknown[]) => apiFetch(...a),
}));

// The component navigates on "Beoordelen" via vue-router; stub `push` so the
// pane mounts without a real router (route-building itself is verified
// against the real router in ../lib/taskReview.test.js). `resolve` is the real
// one, so the item's href is the url the app would produce.
const pushMock = vi.fn();
vi.mock('vue-router', async (importOriginal) => ({
  ...(await importOriginal()),
  useRouter: () => ({ push: pushMock, resolve: (target: RouteLocationRaw) => appRouter.resolve(target) }),
}));

const DOC_TASK = {
  id: 't5',
  task_type: 'job_review',
  title: 'Werkdocument beoordelen: bijv-rapport.md',
  payload: { kind: 'document', traject_ref: 'traject-abcd1234', target_path: 'bijv-rapport.md' },
};
const LAW_TASK = {
  id: 't2',
  task_type: 'job_review',
  title: 'Verrijking beoordelen: test_wet',
  payload: { law_id: 'test_wet', traject_ref: 'traject-abcd1234' },
};

// Index into a list and fail loudly instead of reading through undefined.
function at<T>(list: readonly T[], i: number): T {
  const item = list[i];
  if (item === undefined) throw new Error(`no item at index ${i}`);
  return item;
}

// Narrow a `find()` result; throws (failing the test) when nothing matched.
function found<T>(value: T | undefined): T {
  if (value === undefined) throw new Error('expected a match');
  return value;
}

describe('TasksListPane', () => {
  // De sheet teleporteert naar body en blijft daar staan als de wrapper niet
  // wordt opgeruimd - dan vindt de volgende test de sheet van de vorige.
  let mounted: VueWrapper[] = [];
  beforeEach(() => {
    vi.resetModules();
    apiFetch.mockReset();
    pushMock.mockReset();
    sheetShown = false;
    confirmShown = false;
  });
  afterEach(() => {
    mounted.forEach((w) => w.unmount());
    mounted = [];
    document.body.innerHTML = '';
  });

  // useTasks is a module singleton; re-import dynamically after
  // resetModules() so each test starts from a clean slate (mirrors
  // useTasks.test.js).
  // Rows go into the mocked JSON response as-is, so they stay untyped here.
  async function mountPane(
    tasks: unknown[],
    running: unknown[] = [],
    props: { categorie?: string; lawId?: string } = { categorie: 'alle' },
    runs: unknown[] = [],
  ) {
    apiFetch.mockResolvedValue({
      status: 200,
      json: async () => ({ tasks, open_count: tasks.length, running }),
    });
    // Geen wet in het corpus: displayName valt terug op humanizeLawId, zodat
    // deze tests op het rauwe id kunnen asserten (de naamresolutie zelf is
    // gedekt in ../lib/taskTitle.test.js).
    const { default: TasksListPane } = await import('./TasksListPane.vue');
    // The runs store is stubbed: its actions are spies. byId is one of them, so
    // it reads the runs a test passes in.
    const pinia = testingPinia();
    const wrapper = mount(TasksListPane, {
      props: { trajectRef: 'traject-abcd1234', ...props },
      attachTo: document.body,
      global: { plugins: [pinia] },
    });
    const { useTrajectRunsStore } = await import('../stores/trajectRuns');
    mockedStore(useTrajectRunsStore).byId.mockImplementation(
      (jobId) => (runs as TrajectRun[]).find((r) => r.job_id === jobId) ?? null,
    );
    // Flush useTasks' deferred initial load.
    await wrapper.vm.$nextTick();
    await Promise.resolve();
    await Promise.resolve();
    await wrapper.vm.$nextTick();
    mounted.push(wrapper);
    return wrapper;
  }


  it('shows an empty state without open tasks', async () => {
    const wrapper = await mountPane([]);
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Geen taken');
  });

  // --- Helpers: rows are segmented, menus live next to the list ---

  function rowTitles(wrapper: VueWrapper) {
    return wrapper.findAll('nldd-list-item nldd-text-cell').map((c) => c.attributes('text'));
  }
  function headings(wrapper: VueWrapper) {
    return wrapper.findAll('nldd-title h4').map((h) => h.text());
  }
  // The segment that does the row's main thing: the first one, full width.
  function mainSegment(wrapper: VueWrapper, row = 0) {
    return at(wrapper.findAll('nldd-list-item'), row).get('nldd-list-item-segment[width="full"]');
  }
  // The "more" segment of a row and the menu it points at.
  function moreSegment(wrapper: VueWrapper, row = 0) {
    return at(wrapper.findAll('nldd-list-item'), row).find('nldd-list-item-segment[popovertarget]');
  }
  function menuOf(wrapper: VueWrapper, row = 0) {
    const id = moreSegment(wrapper, row).attributes('popovertarget');
    return wrapper.get(`nldd-menu[id="${id}"]`);
  }
  function itemLabels(wrapper: VueWrapper, row = 0) {
    return menuOf(wrapper, row).findAll('nldd-menu-item').map((i) => i.attributes('text'));
  }
  async function selectItem(wrapper: VueWrapper, text: string, row = 0) {
    const item = menuOf(wrapper, row).findAll('nldd-menu-item').find((i) => i.attributes('text') === text);
    if (!item) throw new Error(`no menu item "${text}" - only: ${itemLabels(wrapper, row).join(', ')}`);
    await item.trigger('select');
  }
  // A click as the browser dispatches it from the segment's inner <a>.
  function click(segment: Pick<DOMWrapper<Element>, 'element'>, init: MouseEventInit = {}) {
    const event = new MouseEvent('click', { bubbles: true, cancelable: true, ...init });
    segment.element.dispatchEvent(event);
    return event;
  }
  const sheet = () => {
    const el = document.body.querySelector('nldd-sheet');
    if (!el) throw new Error('nldd-sheet not in the document');
    return el;
  };

  it('lists only the work of this traject, also for a law enriched in two', async () => {
    const here = { ...LAW_TASK, id: 'h1', traject_id: 'abcd1234-0000-4000-8000-000000000000' };
    const reviewElsewhere = { ...LAW_TASK, id: 'e1', traject_id: 'ffff0000-0000-4000-8000-000000000000' };
    // A failed task from the other traject must not show up here: its
    // "Probeer opnieuw" would enrich the law in this traject instead.
    const failedElsewhere = {
      id: 'e2',
      task_type: 'job_failed',
      title: 'Verrijking mislukt: test_wet',
      traject_id: 'ffff0000-0000-4000-8000-000000000000',
      payload: { law_id: 'test_wet', traject_ref: 'ander-ffff0000', error: 'boom' },
    };
    const runningElsewhere = {
      job_id: 'j9',
      job_type: 'enrich',
      law_id: 'test_wet',
      traject_ref: 'ander-ffff0000',
    };
    const wrapper = await mountPane([here, reviewElsewhere, failedElsewhere], [runningElsewhere], {
      categorie: 'wet',
      lawId: 'test_wet',
    });
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(1);
    expect(wrapper.findAll('nldd-menu-item').map((i) => i.attributes('text'))).not.toContain('Probeer opnieuw');
  });

  // --- A task opens its details, with what you can do about it ---

  async function openSheet(wrapper: VueWrapper, row = 0) {
    await mainSegment(wrapper, row).trigger('click');
    await wrapper.vm.$nextTick();
  }
  function sheetButtons() {
    return [...sheet().querySelectorAll('nldd-container[slot="footer"] nldd-button')].map((b) => b.getAttribute('text'));
  }
  // Searches the whole body: the Verwerpen confirmation is teleported next to
  // the sheet, not into it.
  function sheetButton(text: string) {
    return found([...document.body.querySelectorAll('nldd-button')].find((b) => b.getAttribute('text') === text));
  }
  // The label/value rows of the sheet, as [label, value] pairs.
  function sheetRows() {
    return [...sheet().querySelectorAll('nldd-list-item')].map((item) =>
      [...item.querySelectorAll('nldd-text-cell')].map((c) => c.getAttribute('text')),
    );
  }

  it('opens the details of a review from its row, with the other actions in a separate more segment', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    // No overflow button inside a cell any more: the row's own segments carry it.
    expect(wrapper.findAll('nldd-icon-button')).toHaveLength(0);
    // The row is a button now; the link to the editor is Beoordelen in the sheet.
    expect(mainSegment(wrapper).attributes('href')).toBeUndefined();
    expect(mainSegment(wrapper).attributes('button')).toBeDefined();
    // The row shows the short title; the accessible name keeps the law, which
    // the supporting text or the heading carries visually.
    expect(mainSegment(wrapper).attributes('accessible-label')).toBe(
      'Beoordeel het hele regelwerk van Test Wet, toon details',
    );
    expect(moreSegment(wrapper).attributes('popovertarget')).toBe('task-menu-t2');
    expect(moreSegment(wrapper).attributes('accessible-label')).toBe(
      'Acties voor Beoordeel het hele regelwerk van Test Wet',
    );
    expect(itemLabels(wrapper)).toEqual(['Markeer als gedaan']);

    await openSheet(wrapper);
    expect(sheetShown).toBe(true);
    expect(pushMock).not.toHaveBeenCalled();
    expect(sheet().textContent).toContain('Beoordeel verrijking van Test Wet');
    expect(sheetButtons()).toEqual(['Beoordelen', 'Verwerpen']);
  });

  it('lists what the review is about, and what its run came to once the runs are there', async () => {
    const task = {
      ...LAW_TASK,
      id: 't2a',
      job_id: 'j1',
      created_at: '2026-11-12T10:12:05Z',
      payload: { ...LAW_TASK.payload, article: '2' },
    };
    const run = makeRun({
      law_id: 'test_wet',
      provider: 'claude',
      articles_total: 12,
      articles_with_machine_readable: 9,
      tasks_open: 2,
      tasks_approved: 1,
    });
    const wrapper = await mountPane([task], [], { categorie: 'alle' }, [run]);
    await openSheet(wrapper);
    const rows = sheetRows();
    expect(rows.map((r) => r[0])).toEqual([
      'Regelwerk',
      'Artikel',
      'Voorgesteld',
      'Taalmodel',
      'Uitvoerbare artikelen',
      'Beoordeling',
    ]);
    expect(rows).toContainEqual(['Artikel', 'Artikel 2']);
    expect(rows).toContainEqual(['Beoordeling', '1 overgenomen, 2 open']);
    // Opening the sheet asks the store for the traject's runs, once.
    expect(mockedStore((await import('../stores/trajectRuns')).useTrajectRunsStore).load).toHaveBeenCalledWith({
      trajectRef: 'traject-abcd1234',
      lawId: 'test_wet',
    });
  });

  it('links Beoordelen to the article the review names', async () => {
    const wrapper = await mountPane([{ ...LAW_TASK, id: 't2a', payload: { ...LAW_TASK.payload, article: '2' } }]);
    expect(rowTitles(wrapper)).toEqual(['Beoordeel artikel 2']);
    // The accessible name starts with the words on screen (voice control).
    expect(mainSegment(wrapper).attributes('accessible-label')).toBe('Beoordeel artikel 2 van Test Wet, toon details');
    await openSheet(wrapper);
    expect(sheetButton('Beoordelen').getAttribute('href')).toBe(
      '/trajecten/traject-abcd1234/editor/test_wet/2?task=t2a',
    );
  });

  it('links Beoordelen of a document review to the werkdocumenten route', async () => {
    const wrapper = await mountPane([DOC_TASK]);
    // Review tasks carry the eyeglasses icon (the action: look at it).
    expect(wrapper.get('nldd-icon-cell').attributes('icon')).toBe('eyeglasses');
    await openSheet(wrapper);
    expect(sheetRows()).toContainEqual(['Werkdocument', 'bijv-rapport.md']);
    expect(sheetButton('Beoordelen').getAttribute('href')).toBe(
      '/trajecten/traject-abcd1234/werkdocumenten/bijv-rapport.md?task=t5',
    );
  });

  it('keeps a plain click on Beoordelen in the router - no page load', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    await openSheet(wrapper);
    const event = click({ element: sheetButton('Beoordelen') });
    // preventDefault: otherwise the browser follows the href and reloads the app.
    expect(event.defaultPrevented).toBe(true);
    expect(pushMock).toHaveBeenCalledTimes(1);
    expect(pushMock).toHaveBeenCalledWith({
      name: 'editor-traject',
      params: { trajectRef: 'traject-abcd1234', lawId: 'test_wet' },
      query: { task: 't2' },
    });
  });

  it('leaves a modified click and a middle click on Beoordelen to the browser', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    await openSheet(wrapper);
    for (const init of [{ ctrlKey: true }, { metaKey: true }, { shiftKey: true }, { altKey: true }, { button: 1 }]) {
      expect(click({ element: sheetButton('Beoordelen') }, init).defaultPrevented).toBe(false);
    }
    expect(pushMock).not.toHaveBeenCalled();
  });

  it('offers no Beoordelen for a task without traject_ref/law_id instead of linking nowhere', async () => {
    const wrapper = await mountPane([
      { id: 't3', task_type: 'job_review', title: 'Verrijking beoordelen: ???', payload: {} },
    ]);
    await openSheet(wrapper);
    expect(sheetButtons()).toEqual(['Verwerpen']);
  });

  it('rejects a review from the sheet after confirming, and closes it', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    await openSheet(wrapper);
    sheetButton('Verwerpen').dispatchEvent(new MouseEvent('click', { bubbles: true }));
    // Asks first: nothing is resolved yet.
    expect(confirmShown).toBe(true);
    expect(apiFetch).not.toHaveBeenCalledWith('/api/tasks/t2/resolve', expect.anything());
    apiFetch.mockResolvedValue({ status: 200, json: async () => ({ tasks: [], open_count: 0 }) });
    sheetButton('Verwerp voorstel').dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();
    expect(confirmShown).toBe(false);
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/tasks/t2/resolve',
      expect.objectContaining({ method: 'POST', body: JSON.stringify({ action: 'rejected' }) }),
    );
    expect(sheetShown).toBe(false);
  });

  it('keeps the sheet open with a message when rejecting fails', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    await openSheet(wrapper);
    apiFetch.mockRejectedValue(new Error('500'));
    sheetButton('Verwerp voorstel').dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();
    expect(sheetShown).toBe(true);
    expect(sheet().querySelector('nldd-inline-dialog')?.getAttribute('text')).toBe(
      'Verwerpen is mislukt. Probeer het opnieuw.',
    );
  });

  it('dismisses a task through "Markeer als gedaan" - dismissed, no verdict', async () => {
    const wrapper = await mountPane([LAW_TASK]);
    apiFetch.mockResolvedValue({ status: 200, json: async () => ({ tasks: [], open_count: 0 }) });
    await selectItem(wrapper, 'Markeer als gedaan');
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/tasks/t2/resolve',
      expect.objectContaining({ method: 'POST', body: JSON.stringify({ action: 'dismissed' }) }),
    );
  });

  // --- A failure opens its details, with what you can do about it ---

  const FAILED_TASK = {
    id: 't1',
    task_type: 'job_failed',
    title: 'Verrijking mislukt: test_wet',
    payload: {
      error:
        "no push token for traject source 'minbzk-regelrecht-corpus' (expected env CORPUS_AUTH_MINBZK_REGELRECHT_CORPUS_TOKEN); the converted document cannot be persisted to the traject repository",
      law_id: 'test_wet',
      traject_ref: 'traject-abcd1234',
    },
  };

  it('shows a failed task as an alert row, without the error in the row', async () => {
    const wrapper = await mountPane([FAILED_TASK]);
    expect(wrapper.get('nldd-icon-cell').attributes('icon')).toBe('exclamation-circle-filled');
    expect(wrapper.get('nldd-icon-cell').attributes('color')).toBe('critical');
    const cell = wrapper.get('nldd-text-cell');
    expect(cell.attributes('color')).toBe('critical');
    expect(cell.attributes('text')).toBe('Verrijking is mislukt');
    // The technical string of ~200 characters belongs in the sheet; the
    // supporting text only names the law.
    expect(cell.attributes('supporting-text')).toBe('Test Wet');
    expect(itemLabels(wrapper)).toEqual(['Probeer opnieuw', 'Markeer als gedaan']);
    // Every failed enrichment reads the same on screen; the name says which law.
    expect(mainSegment(wrapper).attributes('accessible-label')).toBe(
      'Verrijking is mislukt: Test Wet, toon details',
    );
  });

  it('offers no retry in the sheet for a failure that names no traject', async () => {
    const wrapper = await mountPane([{ ...FAILED_TASK, payload: { law_id: 'test_wet', error: 'boom' } }]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    expect(sheetButtons()).toEqual(['Markeer als gedaan']);
    expect(itemLabels(wrapper)).toEqual(['Markeer als gedaan']);
  });

  it('opens the details sheet with the error when the failed row is clicked', async () => {
    const wrapper = await mountPane([FAILED_TASK]);
    expect(sheet().textContent).not.toContain('Foutmelding');
    expect(sheetShown).toBe(false);

    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();

    expect(sheetShown).toBe(true);
    const text = sheet().textContent;
    expect(text).toContain('Foutmelding');
    expect(text).toContain('CORPUS_AUTH_MINBZK_REGELRECHT_CORPUS_TOKEN');
    // The sheet has no heading above it, so it carries the full title.
    expect(text).toContain('Verrijking van Test Wet is mislukt');
    expect(sheetButtons()).toEqual(['Probeer opnieuw', 'Markeer als gedaan']);
  });

  it('retries from the details sheet and closes it', async () => {
    const wrapper = await mountPane([FAILED_TASK]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    const retry = found([...sheet().querySelectorAll('nldd-button')].find((b) => b.getAttribute('text') === 'Probeer opnieuw'));
    retry.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await wrapper.vm.$nextTick();
    await wrapper.vm.$nextTick();
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/trajects/traject-abcd1234/corpus/laws/test_wet/enrich',
      expect.objectContaining({ method: 'POST' }),
    );
    expect(sheetShown).toBe(false);
  });

  const PUT_BACK_TASK = {
    id: 't7',
    task_type: 'job_review',
    title: 'Verrijking beoordelen: test_wet artikel 4',
    payload: {
      law_id: 'test_wet',
      traject_ref: 'traject-abcd1234',
      article: '4',
      provider: 'opencode',
      put_back: ['3'],
    },
  };

  it('says on a review that the run also changed an entry outside its request', async () => {
    const wrapper = await mountPane([PUT_BACK_TASK]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();

    const notice = found([...sheet().querySelectorAll('[data-testid="task-put-back"]')][0]);
    expect(notice.getAttribute('text')).toBe('De verrijking wilde ook artikel 3 wijzigen');
    expect(sheetButton('Verrijk artikelen 4 en 3 samen')).toBeTruthy();
  });

  it('asks for the articles together, with the model of the run, and closes the sheet', async () => {
    const wrapper = await mountPane([PUT_BACK_TASK]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    sheetButton('Verrijk artikelen 4 en 3 samen').dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();

    expect(apiFetch).toHaveBeenCalledWith(
      '/api/trajects/traject-abcd1234/corpus/laws/test_wet/enrich',
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ provider: 'opencode', articles: ['4', '3'] }),
      }),
    );
    expect(sheetShown).toBe(false);
  });

  it('keeps the sheet open and says why when the request together is refused', async () => {
    const wrapper = await mountPane([PUT_BACK_TASK]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    apiFetch.mockResolvedValueOnce({ status: 409, ok: false, json: async () => ({}) });
    sheetButton('Verrijk artikelen 4 en 3 samen').dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();

    expect(sheetShown).toBe(true);
    expect(sheet().querySelector('nldd-inline-dialog[variant="alert"]')?.getAttribute('text')).toContain(
      'Er loopt al een verrijking',
    );
  });

  it('retries a failed request for an article as that request, not as the whole regelwerk', async () => {
    const wrapper = await mountPane([
      { ...FAILED_TASK, payload: { ...FAILED_TASK.payload, provider: 'opencode', articles: ['3'] } },
    ]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    const retry = found([...sheet().querySelectorAll('nldd-button')].find((b) => b.getAttribute('text') === 'Probeer opnieuw'));
    retry.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await wrapper.vm.$nextTick();
    await wrapper.vm.$nextTick();
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/trajects/traject-abcd1234/corpus/laws/test_wet/enrich',
      expect.objectContaining({ body: JSON.stringify({ provider: 'opencode', articles: ['3'] }) }),
    );
  });

  it('dismisses from the details sheet', async () => {
    const wrapper = await mountPane([FAILED_TASK]);
    await mainSegment(wrapper).trigger('click');
    await wrapper.vm.$nextTick();
    const done = found([...sheet().querySelectorAll('nldd-button')].find((b) => b.getAttribute('text') === 'Markeer als gedaan'));
    done.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await wrapper.vm.$nextTick();
    await wrapper.vm.$nextTick();
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/tasks/t1/resolve',
      expect.objectContaining({ body: JSON.stringify({ action: 'dismissed' }) }),
    );
    expect(sheetShown).toBe(false);
  });

  it('opens the file picker through the parent for a failed conversion', async () => {
    const wrapper = await mountPane([
      {
        id: 't8',
        task_type: 'job_failed',
        title: 'x',
        payload: { target_path: 'bijlage.md', error: 'boom', traject_ref: 'traject-abcd1234' },
      },
    ]);
    await selectItem(wrapper, 'Probeer opnieuw');
    // The picker and its error modal live in LibraryView, so this is an emit.
    expect(wrapper.emitted('upload')).toHaveLength(1);
  });

  it('requests a failed enrichment again', async () => {
    const wrapper = await mountPane([FAILED_TASK]);
    await selectItem(wrapper, 'Probeer opnieuw');
    expect(apiFetch).toHaveBeenCalledWith(
      '/api/trajects/traject-abcd1234/corpus/laws/test_wet/enrich',
      expect.objectContaining({ method: 'POST' }),
    );
    expect(wrapper.emitted('upload')).toBeUndefined();
  });

  // --- Order: Alle by age, the rest grouped by context ---

  const article = (id: string, lawId: string, nr: string) => ({
    id,
    task_type: 'job_review',
    title: 'x',
    payload: { law_id: lawId, traject_ref: 'traject-abcd1234', article: nr },
  });

  const createdAt = <T extends object>(task: T, created_at: string) => ({ ...task, created_at });

  it('lists all tasks oldest first, without headings, with the context under each row', async () => {
    // Server order: newest first. The failure is not the oldest, so it does
    // not move up: "Alle taken" goes by age only.
    const failed = {
      id: 'f1',
      task_type: 'job_failed',
      title: 'x',
      payload: { traject_ref: 'traject-abcd1234', law_id: 'wet_b', error: 'boom' },
    };
    const wrapper = await mountPane(
      [
        createdAt(article('b10', 'wet_b', '10'), '2026-11-16T10:00:00Z'),
        createdAt(failed, '2026-11-16T09:00:00Z'),
        createdAt(DOC_TASK, '2026-11-15T12:00:00.5Z'),
        createdAt(article('a3', 'wet_a', '3'), '2026-11-15T12:00:00Z'),
      ],
      [{ job_id: 'j1', job_type: 'enrich', law_id: 'wet_a', created_at: '2026-11-01T00:00:00Z' }],
    );
    expect(headings(wrapper)).toEqual([]);
    // The document and article 3 share an hour: Werkdocumenten sorts before
    // Wet A by name.
    expect(rowTitles(wrapper)).toEqual([
      'Beoordeel bijv-rapport.md',
      'Beoordeel artikel 3',
      'Verrijking is mislukt',
      'Beoordeel artikel 10',
      // Running jobs below the tasks, even when they are older.
      'Wachten op verrijking',
    ]);
    expect(wrapper.findAll('nldd-list-item nldd-text-cell').map((c) => c.attributes('supporting-text'))).toEqual([
      'Werkdocumenten',
      'Wet A',
      'Wet B',
      'Wet B',
      'Wet A',
    ]);
  });

  it('gives a row without a context no supporting text under alle', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j4', job_type: 'traject_harvest', law_id: 'BWBR0002399' }]);
    expect(rowTitles(wrapper)).toEqual(['Wachten op wet ophalen van BWBR0002399']);
    expect(wrapper.get('nldd-list-item nldd-text-cell').attributes('supporting-text')).toBeUndefined();
  });

  it('groups the laws under a heading each and sorts the articles', async () => {
    // Server order: newest first, two enrichments interleaved.
    const wrapper = await mountPane(
      [
        article('a10', 'wet_b', '10'),
        article('x3', 'wet_a', '3'),
        article('a2', 'wet_b', '2'),
        DOC_TASK,
        article('a1a', 'wet_b', '1a'),
        article('x1', 'wet_a', '1'),
      ],
      [],
      { categorie: 'wet' },
    );
    expect(headings(wrapper)).toEqual(['Wet A', 'Wet B']);
    // Under a heading the row does not repeat its context.
    expect(wrapper.find('nldd-text-cell[supporting-text]').exists()).toBe(false);
    expect(rowTitles(wrapper)).toEqual([
      'Beoordeel artikel 1',
      'Beoordeel artikel 3',
      'Beoordeel artikel 1a',
      'Beoordeel artikel 2',
      'Beoordeel artikel 10',
    ]);
  });

  it('puts a failure on top, in the first group', async () => {
    const failed = {
      id: 't7',
      task_type: 'job_failed',
      title: 'x',
      payload: { traject_ref: 'traject-abcd1234', law_id: 'wet_z', error: 'boom' },
    };
    // Last in the server list, and its law sorts last by name.
    const wrapper = await mountPane([article('x1', 'wet_a', '1'), article('z1', 'wet_z', '1'), failed], [], {
      categorie: 'wet',
    });
    expect(headings(wrapper)).toEqual(['Wet Z', 'Wet A']);
    expect(at(rowTitles(wrapper), 0)).toBe('Verrijking is mislukt');
  });

  it('puts a failure first within its group, also when it would sort later', async () => {
    const failedConversion = {
      id: 'f1',
      task_type: 'job_failed',
      title: 'x',
      payload: { traject_ref: 'traject-abcd1234', target_path: 'zeta.md', error: 'boom' },
    };
    const review = { ...DOC_TASK, id: 'r1', payload: { ...DOC_TASK.payload, target_path: 'alfa.md' } };
    const wrapper = await mountPane([review, failedConversion], [], { categorie: 'werkdocumenten' });
    expect(rowTitles(wrapper)).toEqual(['Conversie van zeta.md is mislukt', 'Beoordeel alfa.md']);
  });

  it('leaves out the heading when the page title already names the law', async () => {
    const wrapper = await mountPane([LAW_TASK], [], { categorie: 'wet', lawId: 'test_wet' });
    expect(headings(wrapper)).toEqual([]);
    expect(rowTitles(wrapper)).toEqual(['Beoordeel het hele regelwerk']);
  });

  it('filters on the werkdocumenten context, without a heading', async () => {
    const wrapper = await mountPane([DOC_TASK, LAW_TASK], [], { categorie: 'werkdocumenten' });
    expect(headings(wrapper)).toEqual([]);
    expect(rowTitles(wrapper)).toEqual(['Beoordeel bijv-rapport.md']);
  });

  it('filters on the law context', async () => {
    const wrapper = await mountPane([DOC_TASK, LAW_TASK], [], { categorie: 'wet' });
    expect(headings(wrapper)).toEqual(['Test Wet']);
    expect(rowTitles(wrapper)).toEqual(['Beoordeel het hele regelwerk']);
  });

  it('filters on a single law', async () => {
    const andere = { ...LAW_TASK, id: 't9', payload: { ...LAW_TASK.payload, law_id: 'andere_wet' } };
    const wrapper = await mountPane([LAW_TASK, andere], [], { categorie: 'wet', lawId: 'andere_wet' });
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(1);
  });

  // --- Wachten op: running jobs, not tasks ---

  it('shows an activity indicator per running job under wachten', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j1', law_id: 'test_wet', status: 'pending' }], {
      categorie: 'wachten',
    });
    const indicators = wrapper.findAll('nldd-activity-indicator');
    expect(indicators).toHaveLength(1);
    // The indicator's label stands alone, so it names the law.
    expect(at(indicators, 0).attributes('text')).toBe('Wachten op verrijking van Test Wet');
    expect(headings(wrapper)).toEqual(['Test Wet']);
    expect(rowTitles(wrapper)).toEqual(['Wachten op verrijking']);
    expect(wrapper.find('nldd-inline-dialog').exists()).toBe(false);
  });

  // Without timing="instant" the indicator waits 1000ms (anti-flash) before it
  // shows - a gap in a row that is already there.
  it('shows the indicator at once, without the anti-flash delay', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j1', law_id: 'test_wet' }], { categorie: 'wachten' });
    expect(wrapper.get('nldd-activity-indicator').attributes('timing')).toBe('instant');
  });

  it('names a running document conversion by the file name from target_path', async () => {
    const wrapper = await mountPane(
      [],
      [{
        job_id: 'j2',
        job_type: 'document_convert',
        law_id: 'doc:testtraject-abcd1234/analyses/rapport.md',
        target_path: 'analyses/rapport.md',
        status: 'processing',
      }],
      { categorie: 'wachten' },
    );
    expect(wrapper.get('nldd-activity-indicator').attributes('text')).toBe('Wachten op conversie van rapport.md');
    expect(rowTitles(wrapper)).toEqual(['Wachten op conversie van rapport.md']);
  });

  it('has its own empty state under wachten', async () => {
    const wrapper = await mountPane([], [], { categorie: 'wachten' });
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Niets loopt op dit moment.');
  });

  it('shows no tasks under wachten, only running jobs', async () => {
    const wrapper = await mountPane([LAW_TASK], [{ job_id: 'j1', law_id: 'test_wet' }], { categorie: 'wachten' });
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(1);
  });

  // --- "Alle taken" is everything: tasks and what you are waiting for ---

  it('shows running jobs under alle too, below the tasks', async () => {
    const wrapper = await mountPane([LAW_TASK], [{ job_id: 'j1', law_id: 'test_wet' }]);
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(2);
    expect(rowTitles(wrapper)).toEqual(['Beoordeel het hele regelwerk', 'Wachten op verrijking']);
  });

  it('does not show the empty state under alle when only something is running', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j1', law_id: 'test_wet' }]);
    expect(wrapper.find('nldd-inline-dialog').exists()).toBe(false);
  });

  it('shows a running conversion under Werkdocumenten, after the tasks', async () => {
    const convertJob = {
      job_id: 'j2',
      job_type: 'document_convert',
      law_id: 'doc:traject-abcd1234/nota.md',
      target_path: 'nota.md',
    };
    const wrapper = await mountPane([DOC_TASK], [convertJob], { categorie: 'werkdocumenten' });
    expect(rowTitles(wrapper)).toEqual(['Beoordeel bijv-rapport.md', 'Wachten op conversie van nota.md']);
  });

  it('keeps a running enrichment out of Werkdocumenten', async () => {
    const wrapper = await mountPane([DOC_TASK], [{ job_id: 'j1', job_type: 'enrich', law_id: 'test_wet' }], {
      categorie: 'werkdocumenten',
    });
    expect(wrapper.findAll('nldd-activity-indicator')).toHaveLength(0);
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(1);
  });

  it('shows a running enrichment under the law it is about', async () => {
    const wrapper = await mountPane([LAW_TASK], [{ job_id: 'j1', job_type: 'enrich', law_id: 'test_wet' }], {
      categorie: 'wet',
      lawId: 'test_wet',
    });
    expect(rowTitles(wrapper)).toEqual(['Beoordeel het hele regelwerk', 'Wachten op verrijking']);
  });

  it('keeps a running enrichment out of another law', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j1', job_type: 'enrich', law_id: 'test_wet' }], {
      categorie: 'wet',
      lawId: 'andere_wet',
    });
    expect(wrapper.findAll('nldd-activity-indicator')).toHaveLength(0);
  });

  // --- Actions on a running job ---

  it('opens a running conversion from its row and cancels it from its menu', async () => {
    const convertJob = {
      job_id: 'j2',
      job_type: 'document_convert',
      law_id: 'doc:traject-abcd1234/nota.md',
      target_path: 'nota.md',
    };
    const wrapper = await mountPane([], [convertJob], { categorie: 'wachten' });

    await mainSegment(wrapper).trigger('click');
    // An emit rather than navigating: LibraryView sets viewingJobPath before
    // the navigation, so the job view appears deterministically.
    expect(wrapper.emitted('view-job')?.[0]).toEqual(['nota.md']);
    expect(pushMock).not.toHaveBeenCalled();

    expect(itemLabels(wrapper)).toEqual(['Annuleer conversie']);
    // Cancelling throws away the job and the uploaded source.
    const cancel = menuOf(wrapper).get('nldd-menu-item');
    expect(cancel.attributes('destructive')).toBeDefined();
    await selectItem(wrapper, 'Annuleer conversie');
    expect(wrapper.emitted('cancel-job')?.[0]).toEqual([convertJob]);
  });

  // A running enrichment opens its law from the main segment, and can be
  // stopped from its "more" menu.
  it('opens the law from a running enrichment, and offers to stop it', async () => {
    const wrapper = await mountPane([], [{ job_id: 'j1', job_type: 'enrich', law_id: 'test_wet', status: 'processing' }], {
      categorie: 'wachten',
    });
    click(mainSegment(wrapper));
    expect(pushMock).toHaveBeenCalledTimes(1);
    expect(appRouter.resolve(pushMock.mock.calls[0]![0]).params).toMatchObject({
      trajectRef: 'traject-abcd1234',
      lawId: 'test_wet',
    });
    expect(itemLabels(wrapper)).toEqual(['Stop verrijking']);
    expect(menuOf(wrapper).get('nldd-menu-item').attributes('destructive')).toBeDefined();
  });

  // Stopping asks first, like Verwerpen, and only the confirmation stops.
  it('stops a running enrichment after the confirmation', async () => {
    const job = { job_id: 'j1', job_type: 'enrich', law_id: 'test_wet', status: 'processing' };
    const wrapper = await mountPane([], [job], { categorie: 'wachten' });
    await selectItem(wrapper, 'Stop verrijking');
    expect(confirmShown).toBe(true);
    expect(apiFetch).not.toHaveBeenCalledWith(expect.stringContaining('/runs/'), expect.anything());

    apiFetch.mockResolvedValue({ status: 200, json: async () => ({ state: 'stopping', tasks: [], running: [] }) });
    const confirm = document.querySelector('[data-testid="confirm-stop-run"]');
    expect(confirm?.getAttribute('text')).toBe('Stop verrijking');
    confirm!.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();
    expect(confirmShown).toBe(false);
    expect(apiFetch).toHaveBeenCalledWith('/api/trajects/traject-abcd1234/runs/j1', { method: 'DELETE' });
    // The list is refreshed, so the row shows the run winding down.
    expect(apiFetch).toHaveBeenCalledWith('/api/tasks', expect.anything());
  });

  it('says so when stopping fails', async () => {
    const job = { job_id: 'j1', job_type: 'enrich', law_id: 'test_wet', status: 'processing' };
    const wrapper = await mountPane([], [job], { categorie: 'wachten' });
    await selectItem(wrapper, 'Stop verrijking');
    apiFetch.mockRejectedValue(new Error('403'));
    document.querySelector('[data-testid="confirm-stop-run"]')!.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await flushPromises();
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe('Stoppen is mislukt. Probeer het opnieuw.');
  });

  // --- An enrichment that waits for a held-back provider ---

  const waitingJob = {
    job_id: 'j1',
    job_type: 'enrich',
    law_id: 'test_wet',
    status: 'pending',
    waiting: { reason: 'hourly_limit', provider: 'claude', until: '2026-12-15T14:00:00Z', alternatives: ['opencode'] },
  };

  it('says what a waiting enrichment waits for, and offers the provider that is free', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    expect(wrapper.get('nldd-list-item nldd-text-cell').attributes('supporting-text')).toMatch(
      /^Wacht op de uurlimiet van Claude, kan om \d{2}:00 starten$/,
    );
    expect(itemLabels(wrapper)).toEqual(['Nu verrijken met VLAM', 'Stop verrijking']);
  });

  it('offers no other provider on an enrichment that just waits its turn', async () => {
    const wrapper = await mountPane([], [{ ...waitingJob, waiting: null }], { categorie: 'wachten' });
    expect(itemLabels(wrapper)).toEqual(['Stop verrijking']);
  });

  it('offers no other provider when none is free', async () => {
    const job = { ...waitingJob, waiting: { ...waitingJob.waiting, alternatives: [] } };
    const wrapper = await mountPane([], [job], { categorie: 'wachten' });
    expect(itemLabels(wrapper)).toEqual(['Stop verrijking']);
  });

  it('moves a waiting enrichment to the free provider, and shows the list as it is then', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    // The switch went through; the refreshed list has the run without its wait.
    apiFetch.mockResolvedValue({
      status: 200,
      json: async () => ({ provider: 'opencode', tasks: [], running: [{ ...waitingJob, waiting: null }] }),
    });
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    await flushPromises();
    expect(apiFetch).toHaveBeenCalledWith('/api/trajects/traject-abcd1234/runs/j1/provider', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ provider: 'opencode' }),
      allowStatuses: [409],
    });
    expect(wrapper.get('nldd-list-item nldd-text-cell').attributes('supporting-text')).toBe('In de wachtrij');
    expect(itemLabels(wrapper)).toEqual(['Stop verrijking']);
    expect(wrapper.find('nldd-inline-dialog').exists()).toBe(false);
  });

  it('says so when the enrichment already started or stopped, and refreshes', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    const started = { ...waitingJob, status: 'processing', waiting: null };
    apiFetch.mockImplementation(async (url: string) =>
      url.endsWith('/provider')
        ? { status: 409, ok: false, json: async () => ({}) }
        : { status: 200, json: async () => ({ tasks: [], running: [started] }) },
    );
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    await flushPromises();
    expect(wrapper.get('[data-testid="switch-notice"]').attributes('text')).toBe(
      'Deze verrijking is al gestart of gestopt.',
    );
    expect(itemLabels(wrapper)).toEqual(['Stop verrijking']);
  });

  // A refusal the editor-api explains in plain text is shown in its words.
  function refusal(text: string) {
    return {
      status: 409,
      ok: false,
      headers: { get: () => 'text/plain; charset=utf-8' },
      text: async () => text,
    };
  }

  it('gives the reason the server gives for a refusal, until the next refresh', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    const list = { status: 200, json: async () => ({ tasks: [], running: [waitingJob] }) };
    apiFetch.mockImplementation(async (url: string) =>
      url.endsWith('/provider') ? refusal('Dit taalmodel wacht nu zelf op zijn uurlimiet.') : list,
    );
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    await flushPromises();
    expect(wrapper.get('[data-testid="switch-notice"]').attributes('text')).toBe(
      'Dit taalmodel wacht nu zelf op zijn uurlimiet.',
    );

    // The next poll shows the list as it is; the notice was about the old one.
    await (await import('../composables/useTasks')).useTaskActions().refresh();
    await flushPromises();
    expect(wrapper.find('[data-testid="switch-notice"]').exists()).toBe(false);
  });

  it('sends one request when the action is selected twice in a row', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    apiFetch.mockClear();
    let answer: (res: unknown) => void = () => {};
    apiFetch.mockImplementation((url: string) =>
      url.endsWith('/provider')
        ? new Promise((resolve) => { answer = resolve; })
        : Promise.resolve({ status: 200, json: async () => ({ tasks: [], running: [waitingJob] }) }),
    );
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    const sent = () => apiFetch.mock.calls.filter(([url]) => String(url).endsWith('/provider')).length;
    expect(sent()).toBe(1);
    // While it is on its way the action is not on offer.
    const item = () => menuOf(wrapper).findAll('nldd-menu-item').find((i) => i.attributes('text') === 'Nu verrijken met VLAM');
    expect(item()?.attributes('disabled')).toBeDefined();

    answer({ status: 200, json: async () => ({ provider: 'opencode' }) });
    await flushPromises();
    expect(item()?.attributes('disabled')).toBeUndefined();
    expect(sent()).toBe(1);
  });

  it('says so when moving to another provider fails', async () => {
    const wrapper = await mountPane([], [waitingJob], { categorie: 'wachten' });
    apiFetch.mockRejectedValue(new Error('403'));
    await selectItem(wrapper, 'Nu verrijken met VLAM');
    await flushPromises();
    expect(wrapper.get('nldd-inline-dialog').attributes('text')).toBe(
      'Wisselen van taalmodel is mislukt. Probeer het opnieuw.',
    );
  });

  // A run asked to stop says so, and has nothing left to stop.
  it('shows a run that is winding down, without a second stop', async () => {
    const job = {
      job_id: 'j1',
      job_type: 'enrich',
      law_id: 'test_wet',
      status: 'processing',
      cancel_requested_at: '2026-12-03T10:00:00Z',
    };
    const wrapper = await mountPane([], [job], { categorie: 'wachten' });
    expect(wrapper.get('nldd-list-item nldd-text-cell').attributes('supporting-text')).toBe('Wordt gestopt');
    expect(menuOf(wrapper).get('nldd-menu-item').attributes('disabled')).toBeDefined();
  });

  // Both carry a law_id that names no law in the corpus: a synthetic key for a
  // law conversion, a BWB id for a harvest.
  it('files a law conversion and a harvest under Overig, as rows without a destination', async () => {
    const wrapper = await mountPane(
      [],
      [
        { job_id: 'j3', job_type: 'law_convert', law_id: 'lawdoc:traject-abcd1234/voorstel.pdf', target_path: 'voorstel.pdf' },
        { job_id: 'j4', job_type: 'traject_harvest', law_id: 'BWBR0002399' },
      ],
      { categorie: 'wachten' },
    );
    expect(headings(wrapper)).toEqual(['Overig']);
    // No law heading above them, so they keep their full title.
    expect(rowTitles(wrapper)).toEqual([
      'Wachten op conversie van voorstel.pdf naar een regelwerk',
      'Wachten op wet ophalen van BWBR0002399',
    ]);
    for (const row of wrapper.findAll('nldd-list-item')) {
      expect(row.attributes('button')).toBeUndefined();
      expect(row.find('nldd-icon-cell[icon="chevron-right"]').exists()).toBe(false);
      await row.trigger('click');
    }
    expect(pushMock).not.toHaveBeenCalled();
  });

  it('keeps running jobs out of Prioriteit - there is nothing to do', async () => {
    const failed = {
      id: 't7',
      task_type: 'job_failed',
      title: 'x',
      payload: { target_path: 'bijlage.md', error: 'boom' },
    };
    const wrapper = await mountPane([failed], [{ job_id: 'j1', job_type: 'enrich', law_id: 'x' }], {
      categorie: 'prioriteit',
    });
    expect(wrapper.findAll('nldd-activity-indicator')).toHaveLength(0);
    expect(wrapper.findAll('nldd-list-item')).toHaveLength(1);
  });
});

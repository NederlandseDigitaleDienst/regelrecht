// "Toevoegen aan traject" and "Haal uit dit traject" on the open rulework.
// Inside a traject, a rulework not yet under "In dit traject" can be added
// from the law view itself: one from the traject's own repository only goes on
// the list, one from another source is copied first. A rulework on the list
// without changes can be taken off it, and so can an unedited copy of a central
// one, whose files go too; one with edits stays.
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { shallowMount, type VueWrapper } from '@vue/test-utils';
import { nextTick, reactive } from 'vue';
import * as harness from './test-utils/libraryViewHarness';
import { installTestCorpus } from './test-utils/corpusSetup';
import type { CorpusLaw } from './corpus';

const TRAJECT = 'traject-aaaa1111';

const routeState: { name: string; params: Record<string, string>; query: Record<string, string>; fullPath: string; hash: string } = reactive({
  name: 'library-traject',
  params: { trajectRef: TRAJECT, lawId: 'wet_a' },
  query: {},
  fullPath: `/trajecten/${TRAJECT}/wet_a`,
  hash: '',
});
const push = vi.hoisted(() => vi.fn());
vi.mock('vue-router', () => harness.vueRouter(() => routeState, () => ({ push })));
vi.mock('./composables/useAuth', () => harness.auth());

// The traject's list and diff as the backend keeps them; the promote goes
// through apiFetchJson, the list writes through apiFetch.
const { ApiErrorStub, apiFetch, apiFetchJson, backend } = vi.hoisted(() => {
  class ApiErrorStub extends Error {
    status: number | undefined;
    code: string | undefined;
    constructor(message: string, { status, code }: { status?: number; code?: string } = {}) {
      super(message);
      this.name = 'ApiError';
      this.status = status;
      this.code = code;
    }
  }
  const backend = {
    promoteStatus: 200,
    listStatus: 200,
    listCode: undefined as string | undefined,
    entryFails: false,
    picked: [] as string[],
    changed: [] as string[],
    pickedFails: false,
    changedFails: false,
    removable: false,
    validity: { status: 'in_force' } as { status: string; last_day?: string | null },
    validityFails: false,
    onPromote: () => {},
  };
  const apiFetchJson = vi.fn(async (url: unknown, _init?: unknown): Promise<unknown> => {
    if (String(url).endsWith('/promote')) {
      if (backend.promoteStatus !== 200) {
        throw new ApiErrorStub(`promote failed: ${backend.promoteStatus}`, { status: backend.promoteStatus });
      }
      backend.onPromote();
    }
    if (String(url).endsWith('/removable')) return { removable: backend.removable };
    if (String(url).startsWith('/api/harvest/validity')) {
      if (backend.validityFails) throw new ApiErrorStub('BWB lookup failed', { status: 502 });
      return backend.validity;
    }
    return [];
  });
  const apiFetch = vi.fn(async (url: unknown, init?: { method?: string }) => {
    const match = String(url).match(/\/laws\/([^/]+)$/);
    if (match && !String(url).includes('/corpus/')) {
      if (backend.listStatus !== 200) {
        throw new ApiErrorStub(`list write failed: ${backend.listStatus}`, { status: backend.listStatus });
      }
      const id = decodeURIComponent(match[1]!);
      if (init?.method === 'PUT' && !backend.picked.includes(id)) backend.picked.push(id);
      if (init?.method === 'DELETE') backend.picked = backend.picked.filter((p) => p !== id);
    }
    if (/\/corpus\/laws\/[^/]+$/.test(String(url)) && init?.method === 'DELETE') {
      if (backend.listStatus !== 200) {
        throw new ApiErrorStub(`removing failed: ${backend.listStatus}`, { status: backend.listStatus, code: backend.listCode });
      }
      backend.picked = [];
      backend.changed = [];
    }
    return { ok: true, status: 200, json: async () => [] };
  });
  return { ApiErrorStub, apiFetch, apiFetchJson, backend };
});
vi.mock('./lib/apiFetch', () =>
  harness.apiFetchModule({
    apiFetch: (...a: Parameters<typeof apiFetch>) => apiFetch(...a),
    apiFetchJson: (...a: Parameters<typeof apiFetchJson>) => apiFetchJson(...a),
    ApiError: ApiErrorStub,
  }),
);
vi.mock('./composables/useDocumentsManager', () => harness.documentsManager());
vi.mock('./composables/useTrajectDocumentJobs', () => harness.trajectDocumentJobs());
vi.mock('./composables/useDocumentUpload', () => harness.documentUpload());
vi.mock('./composables/useDocumentTaskReview', () => harness.documentTaskReview());

import LibraryView from './LibraryView.vue';

// The open law's list entry: its `source_priority` says where it comes from.
const entries = { list: [] as CorpusLaw[] };

// Reads of the open law's body, and of its list entry (`?ids=`).
const reads = { body: 0, entry: 0 };

/** The open law's YAML. */
let lawYaml = '';

function mountLibrary() {
  const content = { laws: { wet_a: lawYaml }, list: entries.list };
  const { transport } = installTestCorpus({ '': content, [TRAJECT]: content }, routeState.params.trajectRef ?? null);
  const { law, list } = transport;
  transport.pickedLaws = async () => {
    if (backend.pickedFails) throw new ApiErrorStub('traject laws failed', { status: 502 });
    return [...backend.picked];
  };
  transport.changedLaws = async () => {
    if (backend.changedFails) throw new ApiErrorStub('changed-laws failed', { status: 502 });
    return [...backend.changed];
  };
  transport.law = (...args) => {
    reads.body++;
    return law(...args);
  };
  // The answer book as it stands at the time of the read, so a test can move
  // the law to the traject's own repository the way a promote does.
  transport.list = async (trajectRef, query) => {
    if (!query.ids) return list(trajectRef, query);
    reads.entry++;
    if (backend.entryFails) throw new ApiErrorStub('list failed', { status: 502 });
    const laws = entries.list.filter((l) => query.ids?.includes(l.law_id));
    return { laws, total: laws.length };
  };
  return shallowMount(LibraryView, { global: { stubs: { teleport: true, EndedLawDialog: false }, plugins: [harness.pinia()] } });
}
async function settle() {
  for (let i = 0; i < 16; i++) await nextTick();
}
const addButton = (wrapper: VueWrapper) => wrapper.find('nldd-icon-button[data-testid="add-open-law-to-traject"]');
const addError = (wrapper: VueWrapper) => wrapper.find('nldd-banner[data-testid="add-open-law-error"]');
const removeButton = (wrapper: VueWrapper) => wrapper.find('nldd-icon-button[data-testid="remove-open-law-from-traject"]');

const promoteCalls = () => apiFetchJson.mock.calls.filter(([url]) => String(url).endsWith('/promote'));
const listWrites = () =>
  apiFetch.mock.calls
    .filter(([url]) => String(url).startsWith(`/api/trajects/${TRAJECT}/laws/`))
    .map(([url, init]) => [String(url), init?.method]);
const OWN_ENTRY: CorpusLaw = { law_id: 'wet_a', source_name: 'Eigen traject-repo', source_priority: 0 };

beforeEach(() => {
  push.mockClear();
  apiFetch.mockClear();
  apiFetchJson.mockClear();
  backend.promoteStatus = 200;
  backend.listStatus = 200;
  backend.listCode = undefined;
  backend.entryFails = false;
  backend.picked = [];
  backend.changed = [];
  backend.pickedFails = false;
  backend.changedFails = false;
  backend.removable = false;
  backend.validity = { status: 'in_force' };
  backend.validityFails = false;
  lawYaml = '$id: wet_a\nname: Wet A\narticles: []\n';
  // What the backend does on a promote: the law sits in the own repository,
  // it is new on the branch, and it is on the list.
  backend.onPromote = () => {
    entries.list = [OWN_ENTRY];
    backend.changed.push('wet_a');
    backend.picked.push('wet_a');
  };
  reads.body = 0;
  reads.entry = 0;
  routeState.name = 'library-traject';
  routeState.params = { trajectRef: TRAJECT, lawId: 'wet_a' };
  entries.list = [{ law_id: 'wet_a', source_name: 'Centraal corpus', source_priority: 1 }];
});

describe('LibraryView - toevoegen aan traject vanaf het open regelwerk', () => {
  it('offers the button for a rulework from a source the traject reads along with', async () => {
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).attributes('text')).toBe('Toevoegen aan traject');
  });

  it('offers it for a rulework in the traject\'s own repository that is not in the section', async () => {
    entries.list = [OWN_ENTRY];
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(true);
  });

  it('does not offer it for a rulework that is picked or changed', async () => {
    entries.list = [OWN_ENTRY];
    backend.picked = ['wet_a'];
    let wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
    wrapper.unmount();

    backend.picked = [];
    backend.changed = ['wet_a'];
    wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
  });

  it('does not offer it while the source is unknown', async () => {
    entries.list = [];
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
  });

  it('does not offer it outside a traject', async () => {
    routeState.name = 'corpus-juris';
    routeState.params = { lawId: 'wet_a' };
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
    expect(removeButton(wrapper).exists()).toBe(false);
  });

  it('only lists a rulework from the own repository, without copying it', async () => {
    entries.list = [OWN_ENTRY];
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();

    expect(promoteCalls()).toHaveLength(0);
    expect(listWrites()).toEqual([[`/api/trajects/${TRAJECT}/laws/wet_a`, 'PUT']]);
    expect(addButton(wrapper).exists()).toBe(false);
    expect(removeButton(wrapper).exists()).toBe(true);
  });

  it('copies a rulework from another source and then stops offering the button', async () => {
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();

    const calls = promoteCalls();
    expect(calls).toHaveLength(1);
    expect(String(calls[0]![0])).toBe(`/api/trajects/${TRAJECT}/corpus/laws/wet_a/promote`);
    expect(calls[0]![1]).toMatchObject({ method: 'POST' });
    expect(addButton(wrapper).exists()).toBe(false);
    expect(addError(wrapper).exists()).toBe(false);
  });

  it('loads the traject\'s copy and its entry again after copying', async () => {
    const wrapper = mountLibrary();
    await settle();
    const before = { ...reads };
    await addButton(wrapper).trigger('click');
    await settle();

    expect(reads.body).toBe(before.body + 1);
    expect(reads.entry).toBeGreaterThan(before.entry);
  });

  it('offers the button again for the same rulework in another traject', async () => {
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);

    // The other traject reads the law from the central corpus still.
    entries.list = [{ law_id: 'wet_a', source_name: 'Centraal corpus', source_priority: 1 }];
    backend.picked = [];
    backend.changed = [];
    routeState.params = { trajectRef: 'traject-bbbb2222', lawId: 'wet_a' };
    await settle();
    expect(addButton(wrapper).exists()).toBe(true);
  });

  it('lists the rulework when the backend says it is in the repository already', async () => {
    backend.promoteStatus = 409;
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();

    expect(listWrites()).toEqual([[`/api/trajects/${TRAJECT}/laws/wet_a`, 'PUT']]);
    expect(addButton(wrapper).exists()).toBe(false);
    expect(addError(wrapper).exists()).toBe(false);
  });

  it('keeps the button and says so when adding fails', async () => {
    backend.promoteStatus = 502;
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();

    expect(addButton(wrapper).exists()).toBe(true);
    expect(addError(wrapper).attributes('text')).toContain('Toevoegen aan het traject is mislukt');
  });
});

describe('LibraryView - uit het traject halen vanaf het open regelwerk', () => {
  beforeEach(() => {
    entries.list = [OWN_ENTRY];
  });

  it('takes a picked rulework without changes off the list', async () => {
    backend.picked = ['wet_a'];
    const wrapper = mountLibrary();
    await settle();
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(listWrites()).toEqual([[`/api/trajects/${TRAJECT}/laws/wet_a`, 'DELETE']]);
    expect(removeButton(wrapper).exists()).toBe(false);
    expect(addButton(wrapper).exists()).toBe(true);
  });

  it('does not offer to take off a rulework with changes', async () => {
    backend.picked = ['wet_a'];
    backend.changed = ['wet_a'];
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
    expect(removeButton(wrapper).exists()).toBe(false);
  });

  it('does not offer to take off a rulework while its changes are unknown', async () => {
    backend.picked = ['wet_a'];
    backend.changedFails = true;
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
    expect(removeButton(wrapper).exists()).toBe(false);
  });

  it('offers neither button while the picked list is unknown', async () => {
    backend.pickedFails = true;
    const wrapper = mountLibrary();
    await settle();
    expect(addButton(wrapper).exists()).toBe(false);
    expect(removeButton(wrapper).exists()).toBe(false);
  });

  it('keeps the rulework and says so when taking it off fails', async () => {
    backend.picked = ['wet_a'];
    backend.listStatus = 502;
    const wrapper = mountLibrary();
    await settle();
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(removeButton(wrapper).exists()).toBe(true);
    expect(addError(wrapper).attributes('text')).toContain('Uit het traject halen is mislukt');
  });
});

describe('LibraryView - een ongewijzigde kopie uit het traject halen', () => {
  const fileDeletes = () =>
    apiFetch.mock.calls.filter(([url]) => /\/corpus\/laws\/[^/]+$/.test(String(url))).map(([url, init]) => [url, init?.method]);

  beforeEach(() => {
    entries.list = [OWN_ENTRY];
    backend.picked = ['wet_a'];
    backend.changed = ['wet_a'];
    backend.removable = true;
  });

  it('removes the copy and then shows the central rulework', async () => {
    const wrapper = mountLibrary();
    await settle();
    const before = { ...reads };
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(fileDeletes()).toEqual([[`/api/trajects/${TRAJECT}/corpus/laws/wet_a`, 'DELETE']]);
    expect(listWrites()).toEqual([]);
    expect(reads.body).toBe(before.body + 1);
    expect(removeButton(wrapper).exists()).toBe(false);
    expect(addButton(wrapper).exists()).toBe(true);
  });

  it('goes back to the traject when no other source has the rulework', async () => {
    const wrapper = mountLibrary();
    await settle();
    entries.list = [];
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(push).toHaveBeenCalledWith({ name: 'traject-home', params: { trajectRef: TRAJECT } });
  });

  it('does not take a failed lookup for a rulework that is gone', async () => {
    const wrapper = mountLibrary();
    await settle();
    backend.entryFails = true;
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(push).not.toHaveBeenCalled();
  });

  it('says so when an enrichment is not finished', async () => {
    backend.listStatus = 409;
    backend.listCode = 'enrichment_pending';
    const wrapper = mountLibrary();
    await settle();
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(addError(wrapper).attributes('text')).toContain('loopt een verrijking');
    expect(removeButton(wrapper).exists()).toBe(true);
  });

  it('says so when someone worked on it meanwhile', async () => {
    backend.listStatus = 409;
    const wrapper = mountLibrary();
    await settle();
    await removeButton(wrapper).trigger('click');
    await settle();

    expect(addError(wrapper).attributes('text')).toContain('in dit traject gewerkt');
    expect(removeButton(wrapper).exists()).toBe(true);
  });
});

describe('LibraryView - een regelwerk toevoegen dat niet meer geldt', () => {
  const dialog = (wrapper: VueWrapper) => wrapper.find('[data-testid="ended-law-dialog"]');
  const answer = (wrapper: VueWrapper, text: string) => dialog(wrapper).get(`nldd-button[text="${text}"]`).trigger('click');
  const validityCalls = () =>
    apiFetchJson.mock.calls.map(([url]) => String(url)).filter((url) => url.startsWith('/api/harvest/validity'));

  async function clickAdd() {
    const wrapper = mountLibrary();
    await settle();
    await addButton(wrapper).trigger('click');
    await settle();
    return wrapper;
  }

  beforeEach(() => {
    lawYaml = '$id: wet_a\nname: Wet A\nbwb_id: BWBR0000001\narticles: []\n';
  });

  it('adds without asking when BWB says the rulework is in force', async () => {
    await clickAdd();
    expect(validityCalls()).toContain('/api/harvest/validity?bwb_id=BWBR0000001');
    expect(promoteCalls()).toHaveLength(1);
  });

  it('asks first when it has ended, and adds after a yes', async () => {
    backend.validity = { status: 'ended', last_day: '2017-12-31' };
    const wrapper = await clickAdd();
    expect(promoteCalls()).toHaveLength(0);
    expect(dialog(wrapper).attributes('text')).toBe('Regeling vervallen per 1 januari 2018');
    expect(dialog(wrapper).attributes('supporting-text')).toContain('Je kunt Wet A nog wel toevoegen');

    await answer(wrapper, 'Toch toevoegen');
    await settle();
    expect(promoteCalls()).toHaveLength(1);
  });

  it('leaves it out after a no, or when the dialog is closed', async () => {
    backend.validity = { status: 'ended', last_day: null };
    const wrapper = await clickAdd();
    await answer(wrapper, 'Annuleer');
    await settle();
    expect(promoteCalls()).toHaveLength(0);
    expect(addError(wrapper).exists()).toBe(false);

    await addButton(wrapper).trigger('click');
    await settle();
    await dialog(wrapper).trigger('close');
    await settle();
    expect(promoteCalls()).toHaveLength(0);
    expect(addButton(wrapper).attributes('loading')).toBeUndefined();
  });

  it('says that it is unknown when BWB does not answer, and still offers to add', async () => {
    backend.validityFails = true;
    const wrapper = await clickAdd();
    expect(dialog(wrapper).attributes('text')).toBe('Geldt dit regelwerk nog?');
    await answer(wrapper, 'Toch toevoegen');
    await settle();
    expect(promoteCalls()).toHaveLength(1);
  });

  it('goes by the end date in the file for a rulework without a BWB id', async () => {
    lawYaml = "$id: wet_a\nname: Wet A\nvalid_to: '2017-12-31'\narticles: []\n";
    const wrapper = await clickAdd();
    expect(validityCalls()).toEqual([]);
    expect(dialog(wrapper).attributes('text')).toBe('Regeling vervallen per 1 januari 2018');
    expect(promoteCalls()).toHaveLength(0);
  });
});

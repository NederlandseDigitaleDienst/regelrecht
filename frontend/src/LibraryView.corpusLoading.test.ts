// Opening a law from the public corpus while the backend cannot give it: it
// is still loading the corpus, or has reached its hourly limit. Mounts
// LibraryView `shallow` with the stubs from test-utils/libraryViewHarness.ts.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { shallowMount } from '@vue/test-utils';
import { reactive } from 'vue';
import { ApiError } from '@regelrecht/frontend-shared';
import * as harness from './test-utils/libraryViewHarness';
import { installTestCorpus } from './test-utils/corpusSetup';
import { useCorpus } from './corpus';
import { LOADING_POLL_MS, LOADING_TIMEOUT_MS } from './corpus/loadingRetry';
import { LOCAL_FAVORITES_KEY } from './composables/useLocalFavorites';

const routeState: { name: string; params: Record<string, string>; query: Record<string, string>; fullPath: string; hash: string } = reactive({
  name: 'corpus-juris',
  params: { lawId: 'wet_a' },
  query: {},
  fullPath: '/corpus-juris/wet_a',
  hash: '',
});
vi.mock('vue-router', () => harness.vueRouter(() => routeState));
vi.mock('./composables/useAuth', async () => {
  const { ref } = await import('vue');
  return {
    useAuth: () => ({ authenticated: ref(false), loading: ref(false), login: vi.fn() }),
    ensureAuthReady: () => Promise.resolve(),
  };
});
vi.mock('./lib/apiFetch', async () =>
  harness.apiFetchModule({ ApiError: (await import('@regelrecht/frontend-shared')).ApiError }),
);
vi.mock('./composables/useDocumentsManager', () => harness.documentsManager());
vi.mock('./composables/useTrajectDocumentJobs', () => harness.trajectDocumentJobs());
vi.mock('./composables/useDocumentUpload', () => harness.documentUpload());
vi.mock('./composables/useDocumentTaskReview', () => harness.documentTaskReview());

import LibraryView from './LibraryView.vue';

function mountWith(failure: () => ApiError | null) {
  const { transport } = installTestCorpus({ '': { laws: { wet_a: '$id: wet_a\narticles: []\n' } } });
  for (const name of ['law', 'list'] as const) {
    const original = transport[name].bind(transport) as (...a: unknown[]) => Promise<unknown>;
    vi.spyOn(transport, name).mockImplementation((async (...args: unknown[]) => {
      const error = failure();
      if (error) throw error;
      return original(...args);
    }) as never);
  }
  const wrapper = shallowMount(LibraryView, { global: { stubs: { teleport: true }, plugins: [harness.pinia()] } });
  return { wrapper, transport };
}

beforeEach(() => {
  routeState.params = { lawId: 'wet_a' };
  localStorage.clear();
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('LibraryView when the public corpus cannot give a law', () => {
  it('says that the corpus is loading, and opens the law by itself once it is in', async () => {
    let loading = true;
    const { wrapper, transport } = mountWith(() =>
      loading ? new ApiError('laden', { status: 503, code: 'corpus_loading' }) : null,
    );
    await vi.advanceTimersByTimeAsync(10);
    const notice = wrapper.get('nldd-inline-dialog[variant="loading"]');
    expect(notice.attributes('text')).toBe('De regelwerken worden geladen');
    expect(notice.attributes('supporting-text')).toBe('Dit duurt meestal enkele seconden.');

    loading = false;
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS + 10);
    expect(vi.mocked(transport.law).mock.settledResults.at(-1)?.type).toBe('fulfilled');
    expect(wrapper.find('nldd-inline-dialog[variant="loading"]').exists()).toBe(false);
    expect(wrapper.find('nldd-inline-dialog[variant="alert"]').exists()).toBe(false);
    expect(wrapper.find('nldd-activity-indicator[text="Artikel laden"]').exists()).toBe(false);
    wrapper.unmount();
  });

  it.each([
    ['gives up', false],
    ['succeeds', true],
  ])('ignores a law that the user has left when its wait %s', async (_, succeeds) => {
    let loading = true;
    const { wrapper, transport } = mountWith(() =>
      loading ? new ApiError('laden', { status: 503, code: 'corpus_loading' }) : null,
    );
    await vi.advanceTimersByTimeAsync(10);
    routeState.params = {};
    await vi.advanceTimersByTimeAsync(10);
    const main = () => wrapper.get('nldd-page[slot="main"]').attributes('empty');
    const before = { empty: main(), title: document.title };
    expect(before.empty).toBeDefined();

    if (succeeds) loading = false;
    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS + LOADING_POLL_MS);
    expect(vi.mocked(transport.law).mock.settledResults.at(-1)?.type).toBe(succeeds ? 'fulfilled' : 'rejected');
    expect({ empty: main(), title: document.title }).toEqual(before);
    wrapper.unmount();
  });

  it('fetches the missing list entry when the law is opened again from the sidebar', async () => {
    localStorage.setItem('regelrecht-recent-laws:corpus', JSON.stringify([{ law_id: 'wet_a', name: 'Wet A' }]));
    let loading = true;
    const { wrapper, transport } = mountWith(() =>
      loading ? new ApiError('laden', { status: 503, code: 'corpus_loading' }) : null,
    );
    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS + 2 * LOADING_POLL_MS);
    expect(wrapper.find('nldd-inline-dialog[variant="alert"]').exists()).toBe(true);

    loading = false;
    const entryRequests = () =>
      vi.mocked(transport.list).mock.calls.filter(([, query]) => query?.ids?.includes('wet_a')).length;
    const before = entryRequests();
    await wrapper.get('nldd-list-item[data-law-id="wet_a"]').trigger('click');
    await vi.advanceTimersByTimeAsync(10);
    expect(entryRequests()).toBe(before + 1);
    wrapper.unmount();
  });

  it('leaves the empty library alone while a search waits for the corpus', async () => {
    routeState.params = {};
    const { wrapper } = mountWith(() => new ApiError('laden', { status: 503, code: 'corpus_loading' }));
    await vi.advanceTimersByTimeAsync(10);
    const search = useCorpus().searchLaws({ q: 'zorg' }).catch(() => {});
    await vi.advanceTimersByTimeAsync(10);
    expect(useCorpus().loading).toBe(true);
    expect(wrapper.find('nldd-inline-dialog[variant="loading"]').exists()).toBe(false);

    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS + LOADING_POLL_MS);
    await search;
    wrapper.unmount();
  });

  it('says that the corpus is loading while the favorites of the library wait for it', async () => {
    routeState.params = {};
    localStorage.setItem(LOCAL_FAVORITES_KEY, JSON.stringify(['wet_a']));
    let loading = true;
    const { wrapper } = mountWith(() =>
      loading ? new ApiError('laden', { status: 503, code: 'corpus_loading' }) : null,
    );
    await vi.advanceTimersByTimeAsync(10);
    expect(wrapper.find('nldd-inline-dialog[variant="loading"]').exists()).toBe(true);

    loading = false;
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS + 10);
    expect(wrapper.find('nldd-inline-dialog[variant="loading"]').exists()).toBe(false);
    expect(wrapper.find('nldd-list-item[data-section="favorites"][data-law-id="wet_a"]').exists()).toBe(true);
    wrapper.unmount();
  });

  it('shows the message of the backend when the hourly limit is reached', async () => {
    const body = 'Er worden nu te veel regelwerken opgevraagd. Probeer het later opnieuw.';
    const { wrapper } = mountWith(
      () => new ApiError('503', { status: 503, body, code: 'fetch_limit_reached' }),
    );
    await vi.advanceTimersByTimeAsync(10);
    const alerts = wrapper.findAll('nldd-inline-dialog[variant="alert"]');
    expect(alerts.map((a) => a.attributes('supporting-text'))).toContain(body);
    wrapper.unmount();
  });

  it('keeps the general message for a code whose message is technical', async () => {
    const body = 'Writable backend not initialised';
    const { wrapper } = mountWith(
      () => new ApiError('503', { status: 503, body, code: 'source_unavailable' }),
    );
    await vi.advanceTimersByTimeAsync(10);
    const texts = wrapper
      .findAll('nldd-inline-dialog[variant="alert"]')
      .map((a) => a.attributes('supporting-text'));
    expect(texts).toContain('De gegevens konden niet worden opgehaald.');
    expect(texts).not.toContain(body);
    wrapper.unmount();
  });

  it('keeps the general message for a 503 without a code', async () => {
    const { wrapper } = mountWith(() => new ApiError('503', { status: 503, body: '<html>503</html>' }));
    await vi.advanceTimersByTimeAsync(10);
    const alerts = wrapper.findAll('nldd-inline-dialog[variant="alert"]');
    expect(alerts.map((a) => a.attributes('supporting-text'))).toContain(
      'De gegevens konden niet worden opgehaald.',
    );
    wrapper.unmount();
  });
});

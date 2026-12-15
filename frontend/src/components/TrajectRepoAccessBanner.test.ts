import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { mount } from '@vue/test-utils';
import type { VueWrapper } from '@vue/test-utils';
import { reactive, ref } from 'vue';
import { testingPinia } from '../test-utils/testingPinia';
import TrajectRepoAccessBanner from './TrajectRepoAccessBanner.vue';
import type { GithubStatus } from '@regelrecht/frontend-shared';
import type { TrajectRepoAccess } from '../composables/useTrajectRepoAccess';

const apiFetchJson = vi.fn();
vi.mock('../lib/apiFetch', () => ({
  apiFetchJson: (...a: unknown[]) => apiFetchJson(...a),
}));

// The shared link status: a test changes it to play a connect or disconnect.
const githubStatus = ref<GithubStatus | null>(null);
// True until `/auth/github/status` has answered.
const githubLoading = ref(false);
vi.mock('../composables/useGithubAuth', () => ({
  useGithubAuth: () => ({ status: githubStatus, loading: githubLoading }),
}));

// The trajects store asks who is signed in; that is not what this test is about.
vi.mock('../composables/useAuth', () => ({
  useAuth: () => ({ authenticated: ref(true), oidcConfigured: ref(true) }),
}));

// The store reads the active traject from the route. Reactive, so a test can
// move to another traject; `reactive` hands out one proxy per object, so the
// store and the tests share it.
const plainRoute = vi.hoisted(() => ({ params: { trajectRef: 'voorbeeld-12345678' as string | undefined } }));
vi.mock('vue-router', async () => {
  const vue = await import('vue');
  return { useRoute: () => vue.reactive(plainRoute) };
});
const route = reactive(plainRoute);

// Fictional names: this is a public repository.
const TRAJECT_REF = 'voorbeeld-12345678';
const REPO = 'example-org/corpus-example';
const LOGIN = 'example-member';

function traject(trajectRef: string) {
  return {
    id: `id-${trajectRef}`,
    name: 'Voorbeeld',
    description: '',
    scope: '',
    status: 'active',
    role: 'contributor',
    enrich_provider: null,
    ref: trajectRef,
  };
}

function answer(status: TrajectRepoAccess['status'], over: Partial<TrajectRepoAccess> = {}): TrajectRepoAccess {
  return { status, repo: REPO, github_login: LOGIN, ...over };
}

async function flush(w: VueWrapper) {
  for (let i = 0; i < 6; i += 1) {
    await Promise.resolve();
    await w.vm.$nextTick();
  }
}

let mounted: VueWrapper | null = null;
async function mountBanner() {
  mounted = mount(TrajectRepoAccessBanner, {
    attachTo: document.body,
    global: {
      plugins: [
        testingPinia({
          initialState: {
            trajects: {
              trajects: [traject(TRAJECT_REF), traject('ander-87654321')],
              loading: false,
              error: null,
            },
          },
        }),
      ],
    },
  });
  await flush(mounted);
  return mounted;
}

function banner(w: VueWrapper) {
  return w.find('[data-testid="traject-repo-access-banner"]');
}

beforeEach(() => {
  apiFetchJson.mockReset();
  route.params.trajectRef = TRAJECT_REF;
  githubLoading.value = false;
  githubStatus.value = {
    connected: true,
    configured: true,
    expired: false,
    required: true,
    github_login: LOGIN,
  };
});

afterEach(() => {
  mounted?.unmount();
  mounted = null;
});

describe('TrajectRepoAccessBanner', () => {
  it('warns a member whose GitHub account has no write access, naming account and repository', async () => {
    apiFetchJson.mockResolvedValue(answer('no_access'));
    const w = await mountBanner();

    expect(apiFetchJson).toHaveBeenCalledWith(`/api/trajects/${TRAJECT_REF}/repo-access`);
    expect(banner(w).attributes('variant')).toBe('warning');
    expect(banner(w).attributes('text')).toBe('Je kunt in dit traject nog niet opslaan');
    expect(banner(w).attributes('supporting-text')).toBe(
      'Je GitHub-account example-member heeft geen schrijftoegang tot example-org/corpus-example. ' +
        'Vraag de eigenaar van het traject of een beheerder van de repository om dat account schrijftoegang te geven. ' +
        'Tot die tijd mislukt opslaan.',
    );
  });

  it('does without the login when the answer carries none', async () => {
    apiFetchJson.mockResolvedValue(answer('no_access', { github_login: null }));
    const w = await mountBanner();

    expect(banner(w).attributes('supporting-text')).toContain(
      'Je gekoppelde GitHub-account heeft geen schrijftoegang tot example-org/corpus-example.',
    );
  });

  it.each(['ok', 'not_applicable', 'not_linked', 'unknown'] as const)(
    'shows nothing when the answer is %s',
    async (status) => {
      apiFetchJson.mockResolvedValue(answer(status));
      const w = await mountBanner();

      expect(banner(w).exists()).toBe(false);
    },
  );

  it('shows nothing when the check itself fails', async () => {
    apiFetchJson.mockRejectedValue(new Error('network down'));
    const w = await mountBanner();

    expect(banner(w).exists()).toBe(false);
  });

  it('keeps the warning when a later check fails, and keeps asking', async () => {
    apiFetchJson.mockResolvedValueOnce(answer('no_access'));
    const w = await mountBanner();

    apiFetchJson.mockRejectedValueOnce(new Error('network down'));
    document.dispatchEvent(new Event('visibilitychange'));
    await flush(w);
    expect(banner(w).exists()).toBe(true);

    // Still refused as far as anyone knows, so the next return asks again.
    apiFetchJson.mockResolvedValueOnce(answer('ok'));
    document.dispatchEvent(new Event('visibilitychange'));
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(3);
    expect(banner(w).exists()).toBe(false);
  });

  it('keeps the warning when a later check answers unknown', async () => {
    apiFetchJson.mockResolvedValueOnce(answer('no_access'));
    const w = await mountBanner();

    apiFetchJson.mockResolvedValueOnce(answer('unknown'));
    document.dispatchEvent(new Event('visibilitychange'));
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(2);
    expect(banner(w).exists()).toBe(true);
  });

  it('does not carry a warning over to another GitHub account when the new check fails', async () => {
    apiFetchJson.mockResolvedValueOnce(answer('no_access'));
    const w = await mountBanner();

    apiFetchJson.mockRejectedValueOnce(new Error('network down'));
    githubStatus.value = { ...githubStatus.value!, github_login: 'example-other' }; // set in beforeEach
    await flush(w);

    expect(banner(w).exists()).toBe(false);
  });

  it('waits for the GitHub link status before it asks, and then asks once', async () => {
    githubLoading.value = true;
    githubStatus.value = null;
    apiFetchJson.mockResolvedValue(answer('no_access'));
    const w = await mountBanner();
    expect(apiFetchJson).not.toHaveBeenCalled();

    // The status arrives: both refs change in the same tick.
    githubStatus.value = { connected: true, configured: true, expired: false, required: true, github_login: LOGIN };
    githubLoading.value = false;
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(1);
    expect(banner(w).exists()).toBe(true);
  });

  it('drops a slow answer for a traject the member has already left', async () => {
    let answerFirst: (value: TrajectRepoAccess) => void = () => {};
    apiFetchJson.mockReturnValueOnce(
      new Promise<TrajectRepoAccess>((resolve) => {
        answerFirst = resolve;
      }),
    );
    const w = await mountBanner();

    // The member moves on before the first traject has answered.
    apiFetchJson.mockResolvedValueOnce(answer('ok'));
    route.params.trajectRef = 'ander-87654321';
    await flush(w);
    expect(apiFetchJson).toHaveBeenLastCalledWith('/api/trajects/ander-87654321/repo-access');

    answerFirst(answer('no_access'));
    await flush(w);

    expect(banner(w).exists()).toBe(false);
  });

  it('does not ask outside a traject', async () => {
    route.params.trajectRef = undefined;
    const w = await mountBanner();

    expect(apiFetchJson).not.toHaveBeenCalled();
    expect(banner(w).exists()).toBe(false);
  });

  it('asks again when the GitHub link changes, and drops the warning once access is there', async () => {
    apiFetchJson.mockResolvedValueOnce(answer('no_access'));
    const w = await mountBanner();
    expect(banner(w).exists()).toBe(true);

    // The member links the account that does have access.
    apiFetchJson.mockResolvedValueOnce(answer('ok', { github_login: 'example-other' }));
    githubStatus.value = { ...githubStatus.value!, github_login: 'example-other' }; // set in beforeEach
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(2);
    expect(banner(w).exists()).toBe(false);
  });

  it('asks again when the member returns to the tab while access is refused', async () => {
    apiFetchJson.mockResolvedValueOnce(answer('no_access'));
    const w = await mountBanner();

    // Back from asking the owner, who has added the account in the meantime.
    apiFetchJson.mockResolvedValueOnce(answer('ok'));
    document.dispatchEvent(new Event('visibilitychange'));
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(2);
    expect(banner(w).exists()).toBe(false);
  });

  it('does not ask again on returning to the tab when nothing was refused', async () => {
    apiFetchJson.mockResolvedValue(answer('ok'));
    const w = await mountBanner();

    document.dispatchEvent(new Event('visibilitychange'));
    await flush(w);

    expect(apiFetchJson).toHaveBeenCalledTimes(1);
  });
});

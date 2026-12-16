/**
 * Whether the signed-in member's own GitHub account may write to the
 * repository of the active traject
 * (`GET /api/trajects/:trajectRef/repo-access`).
 *
 * A check that fails or answers `unknown` is not a refusal and not a
 * clearance: it leaves the earlier answer for this traject and GitHub link in
 * place.
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { apiFetchJson } from '../lib/apiFetch';
import { useTrajectsStore } from '../stores/trajects';
import { useGithubAuth } from './useGithubAuth';

/** RepoAccessStatus in traject_repo_access.rs. */
export type RepoAccessStatus = 'not_applicable' | 'not_linked' | 'ok' | 'no_access' | 'unknown';

/** TrajectRepoAccess in traject_repo_access.rs. */
export interface TrajectRepoAccess {
  status: RepoAccessStatus;
  /** `owner/name`; null when the traject does not write to GitHub. */
  repo: string | null;
  /** The linked login the check ran as; null when no check ran. */
  github_login: string | null;
}

export function useTrajectRepoAccess() {
  const { activeTraject } = storeToRefs(useTrajectsStore());
  const { status: githubStatus, loading: githubLoading } = useGithubAuth();

  const access = ref<TrajectRepoAccess | null>(null);
  // Lets a slow answer for a previous traject or link be dropped.
  let latestCheck = 0;

  async function check(): Promise<void> {
    const sequence = ++latestCheck;
    const trajectRef = activeTraject.value?.ref;
    if (!trajectRef) {
      access.value = null;
      return;
    }
    let answer: TrajectRepoAccess;
    try {
      answer = await apiFetchJson<TrajectRepoAccess>(
        `/api/trajects/${encodeURIComponent(trajectRef)}/repo-access`,
      );
    } catch {
      return;
    }
    if (sequence !== latestCheck) return;
    if (answer.status === 'unknown' && access.value) return;
    access.value = answer;
  }

  // The first check waits for the link status: asking before it is known
  // would ask twice.
  watch(
    [
      () => activeTraject.value?.ref,
      () => githubLoading.value,
      () => githubStatus.value?.connected,
      () => githubStatus.value?.github_login,
    ],
    () => {
      access.value = null;
      latestCheck += 1;
      if (githubLoading.value) return;
      void check();
    },
    { immediate: true },
  );

  const refusal = computed(() => {
    const answer = access.value;
    if (answer?.status !== 'no_access' || !answer.repo) return null;
    return { repo: answer.repo, githubLogin: answer.github_login };
  });

  function onVisibilityChange(): void {
    if (document.visibilityState === 'visible' && refusal.value) void check();
  }
  onMounted(() => document.addEventListener('visibilitychange', onVisibilityChange));
  onBeforeUnmount(() => document.removeEventListener('visibilitychange', onVisibilityChange));

  return { access, refusal, check };
}

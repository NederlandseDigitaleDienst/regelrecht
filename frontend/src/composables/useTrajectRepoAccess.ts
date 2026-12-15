/**
 * useTrajectRepoAccess - whether the signed-in member's own GitHub account may
 * write to the repository of the active traject
 * (`GET /api/trajects/:trajectRef/repo-access`).
 *
 * A traject on a repository its creator chose is written with each member's
 * own GitHub token. Membership of the traject and rights on the repository
 * are two separate lists, so a member can open and edit a regelwerk and only
 * hear at the first save that GitHub refuses the account. This composable
 * asks when the traject opens, so the editor can say so beforehand.
 *
 * The check runs again when the traject changes, when the GitHub link changes
 * (connect, disconnect), and, while the answer is `no_access`, when the tab
 * becomes visible again: that is the moment a member comes back from asking
 * the owner for access.
 *
 * Only a `no_access` answer is a refusal. A check that fails, or answers
 * `unknown`, says nothing about the member's rights: it leaves the answer
 * there already was for this traject and this GitHub link in place. A warning
 * therefore stays up, and keeps asking, until a check says otherwise.
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { apiFetchJson } from '../lib/apiFetch';
import { useTrajectsStore } from '../stores/trajects';
import { useGithubAuth } from './useGithubAuth';

/** RepoAccessStatus in traject_repo_access.rs. */
export type RepoAccessStatus = 'not_applicable' | 'not_linked' | 'ok' | 'no_access' | 'unknown';

/** `GET /api/trajects/:ref/repo-access` (TrajectRepoAccess in traject_repo_access.rs). */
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
  // Counts the checks, so a slow answer for a traject the member has already
  // left cannot overwrite the answer for the one they are in.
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
      // No answer: what was known stays known.
      return;
    }
    if (sequence !== latestCheck) return;
    // `access` is cleared whenever the traject or the link changes, so an
    // answer still in it is about the same traject and the same account.
    if (answer.status === 'unknown' && access.value) return;
    access.value = answer;
  }

  // The answer for the previous traject or the previous link says nothing
  // about the new one, so it goes before the new check starts. The first
  // check waits for the link status: asking before it is known would ask
  // twice, and could show an answer for a link that is about to change.
  watch(
    [
      () => activeTraject.value?.ref,
      () => githubLoading.value,
      () => githubStatus.value?.connected,
      () => githubStatus.value?.github_login,
    ],
    () => {
      access.value = null;
      // Drops an answer that is still on its way for the previous key.
      latestCheck += 1;
      if (githubLoading.value) return;
      void check();
    },
    { immediate: true },
  );

  /** The answer, when it is a refusal with the names the banner needs. */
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

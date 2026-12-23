/**
 * Whether the regelwerken of a traject still apply: the ones shown in its list
 * and the one that is opened. Answers are remembered in this browser for a
 * week, so a list does not ask about everything on every visit; opening a
 * regelwerk asks again.
 */
import { computed, shallowRef, watch, type Ref } from 'vue';
import type { CorpusReader } from '../corpus';
import { todayLocalIso } from '../lib/localDate';
import { corpusLawValidity, type LawValidity } from './lawValidity';

export const CHECKS_AT_ONCE = 3;
const KEEP_DAYS = 7;

type Remembered = Record<string, { validity: LawValidity; day: string }>;

const storageKey = (trajectRef: string) => `regelrecht-law-validity:${trajectRef}`;

function load(trajectRef: string): Remembered {
  try {
    const stored: Remembered = JSON.parse(localStorage.getItem(storageKey(trajectRef)) || '{}');
    const today = Date.parse(todayLocalIso());
    return Object.fromEntries(
      Object.entries(stored).filter(([, { day }]) => today - Date.parse(day) < KEEP_DAYS * 86_400_000),
    );
  } catch {
    return {};
  }
}

export function useTrajectValidity(
  trajectRef: Ref<string | null | undefined>,
  shownLawIds: Ref<string[]>,
  corpus: Pick<CorpusReader, 'law'>,
) {
  const remembered = shallowRef<Remembered>({});
  /** Being checked, or checked without an answer to remember. */
  let asked = new Set<string>();
  let queue: string[] = [];
  let busy = 0;

  function keep(next: Remembered) {
    remembered.value = next;
    if (!trajectRef.value) return;
    try {
      localStorage.setItem(storageKey(trajectRef.value), JSON.stringify(next));
    } catch { /* ignore */ }
  }

  function forget(lawId: string) {
    asked.delete(lawId);
    const next = { ...remembered.value };
    delete next[lawId];
    keep(next);
  }

  async function check(lawId: string, ask: () => Promise<LawValidity>) {
    const ref = trajectRef.value;
    if (!ref) return;
    asked.add(lawId);
    const validity = await ask();
    if (ref !== trajectRef.value || validity.status === 'unknown') return;
    keep({ ...remembered.value, [lawId]: { validity, day: todayLocalIso() } });
  }

  function next() {
    while (busy < CHECKS_AT_ONCE && queue.length) {
      const lawId = queue.shift()!; // `!`: the queue is not empty.
      if (asked.has(lawId)) continue;
      busy += 1;
      check(lawId, () => corpusLawValidity(corpus, lawId)).finally(() => {
        busy -= 1;
        next();
      });
    }
  }

  watch(trajectRef, (ref) => {
    remembered.value = ref ? load(ref) : {};
    asked = new Set();
    queue = [];
  }, { immediate: true });
  watch(
    // A string, so that a reload with the same regelwerken asks nothing.
    [trajectRef, () => shownLawIds.value.join(',')],
    () => {
      // Only what is shown now: folding the list drops what was still waiting.
      queue = shownLawIds.value.filter((lawId) => !remembered.value[lawId]);
      next();
    },
    // After the watchers that empty the list of the previous traject.
    { immediate: true, flush: 'post' },
  );

  const answers = computed(() => Object.fromEntries(
    Object.entries(remembered.value).map(([lawId, { validity }]) => [lawId, validity]),
  ));

  return { answers, check, forget };
}

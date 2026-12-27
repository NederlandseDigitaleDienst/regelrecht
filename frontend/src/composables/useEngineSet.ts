/**
 * The set of regelwerken the editor runs, and the engine that follows from it.
 *
 * A set belongs to the open regelwerk. It is known in parts: the editor names
 * the open regelwerk with its versions, the scenario environment what that one
 * and its scenarios need, and later the regelwerken that implement it. Every
 * part can change the engine. `activeRelease` follows once that engine is
 * ready, and whoever loads regelwerken loads them again on that change.
 */
import { ref, shallowReactive } from 'vue';
import { useEngine } from './useEngine';
import { compareVersions, releaseFor, schemaVersionsOf } from '../lib/engineRelease';
import { useCorpus } from '../corpus';

type Part = 'open' | 'dependencies' | 'implementors';
type Versions = Partial<Record<Part, string[]>>;

const sets = shallowReactive(new Map<string, Versions>());
const openKey = ref<string | null>(null);
/** The release the open set runs on; null for the engine of this image. */
const activeRelease = ref<string | null>(null);

const keyOf = (trajectRef: string | null, lawId: string | null) => `${trajectRef ?? ''}::${lawId ?? ''}`;

function versionsIn(key: string | null): string[] {
  const parts = Object.values(sets.get(key ?? '') ?? {});
  return [...new Set(parts.flat())].sort(compareVersions);
}

/** Starts the engine the open set needs, and makes it the active one. */
async function activate(): Promise<void> {
  const release = releaseFor(versionsIn(openKey.value));
  if (release === activeRelease.value) return;
  await useEngine().initEngine(release);
  // The set may have changed while the engine was fetched.
  if (release !== releaseFor(versionsIn(openKey.value))) return activate();
  activeRelease.value = release;
}

/**
 * Says what one part of a set consists of. Resolves once the active engine is
 * the one the open set needs.
 */
async function describePart(
  trajectRef: string | null,
  lawId: string | null,
  part: Part,
  files: Iterable<string>,
): Promise<void> {
  const key = keyOf(trajectRef, lawId);
  sets.set(key, { ...sets.get(key), [part]: schemaVersionsOf(files) });
  if (part === 'open' && openKey.value !== key) {
    openKey.value = key;
    for (const other of [...sets.keys()]) if (other !== key) sets.delete(other);
  }
  await activate();
}

/**
 * The release a regelwerk is loaded on: that of the open set, or for another
 * regelwerk the one its own versions need.
 */
async function releaseOf(trajectRef: string | null, lawId: string): Promise<string | null> {
  const key = keyOf(trajectRef, lawId);
  if (sets.get(key)?.open) return releaseFor(versionsIn(key));
  const { yamls } = await useCorpus().versions(lawId);
  return releaseFor(schemaVersionsOf(yamls));
}

export function useEngineSet() {
  return {
    activeRelease,
    describePart,
    releaseOf,
    /** What runs in a traject: its schema versions, oldest first, and the engine. Null when nothing ran there. */
    runningIn: (trajectRef: string | null) => {
      const versions = versionsIn(openKey.value);
      const engine = useEngine().getEngine(activeRelease.value)?.version();
      if (!openKey.value?.startsWith(keyOf(trajectRef, null)) || versions.length === 0 || !engine) return null;
      return { versions, engine, release: activeRelease.value };
    },
  };
}

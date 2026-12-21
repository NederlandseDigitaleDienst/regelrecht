// Gedeelde "Toevoegen aan traject"-logica: één implementatie met per-wet
// busy-state en foutafhandeling, gebruikt door de AddLawSheet en de knop op het
// open regelwerk in LibraryView.
//
// Toevoegen zet een regelwerk op de lijst van het traject (PUT
// /api/trajects/{ref}/laws/{id}). Staat het nog niet in de eigen repository van
// het traject (source_priority != 0), dan kopieert de promote-endpoint het
// eerst; die zet het zelf op de lijst. Een 409 van de promote betekent dat het
// er al staat, en dan is de lijst het enige wat nog ontbreekt.
//
// Of een regelwerk al "in dit traject" staat (lijst plus diff) weet de
// aanroeper: LibraryView houdt die set bij.
import { ref, type Ref } from 'vue';
import { lawPromoteUrl, lawUneditedCopyUrl, trajectLawUrl } from './corpusUrls';
import { apiFetch, apiFetchJson, ApiError } from '../lib/apiFetch';

export const PROMOTE_ERROR_TEXT =
  'Toevoegen aan het traject is mislukt. Probeer het opnieuw of neem contact op.';
export const REMOVE_ERROR_TEXT =
  'Uit het traject halen is mislukt. Probeer het opnieuw of neem contact op.';

export const REMOVE_NOT_UNEDITED_TEXT =
  'Dit regelwerk is niet meer gelijk aan dat in het centrale corpus en kan er daarom niet uit.';

type PromoteState = 'busy' | 'done' | null;
export type PromoteOutcome = 'done' | 'error' | null;

/** The fields read from a traject-federated law entry. */
export interface AddableLaw {
  law_id: string;
  source_priority?: number | null;
}

/**
 * `confirmAdd` is asked before anything is written; `false` leaves the
 * regelwerk out.
 */
export function useLawPromote(
  activeTrajectRef: Readonly<Ref<string | null | undefined>>,
  confirmAdd: (lawId: string) => Promise<boolean>,
) {
  // Per law_id: 'busy' while adding or removing, 'done' after adding.
  const promoteState = ref<Record<string, PromoteState>>({});
  // One message for the last failed add or remove.
  const promoteError = ref<string | null>(null);

  function setState(lawId: string, state: PromoteState) {
    promoteState.value = { ...promoteState.value, [lawId]: state };
  }

  function clearPromoteError() {
    promoteError.value = null;
  }

  async function pick(trajectRef: string, lawId: string) {
    await apiFetch(trajectLawUrl(trajectRef, lawId), { method: 'PUT' });
  }

  async function copyAndPick(trajectRef: string, lawId: string) {
    try {
      await apiFetchJson(lawPromoteUrl(trajectRef, lawId), { method: 'POST' });
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 409)) throw e;
      await pick(trajectRef, lawId);
    }
  }

  /**
   * Add the regelwerk to the traject. Returns 'done' | 'error', or null when
   * the call was a no-op (no traject, already busy, or not confirmed).
   */
  async function addToTraject(law: AddableLaw): Promise<PromoteOutcome> {
    const trajectRef = activeTrajectRef.value;
    const lawId = law.law_id;
    if (!trajectRef || promoteState.value[lawId] === 'busy') return null;
    setState(lawId, 'busy');
    promoteError.value = null;
    try {
      if (!(await confirmAdd(lawId))) {
        setState(lawId, null);
        return null;
      }
      if (law.source_priority === 0) await pick(trajectRef, lawId);
      else await copyAndPick(trajectRef, lawId);
      setState(lawId, 'done');
      return 'done';
    } catch {
      setState(lawId, null);
      promoteError.value = PROMOTE_ERROR_TEXT;
      return 'error';
    }
  }

  /**
   * Take the regelwerk off the traject's list. Its files stay as they are,
   * unless `uneditedCopy`: then the backend deletes the copy too, or answers
   * 409 when it is not one any more. Returns 'done' | 'error', or null
   * when the call was a no-op.
   */
  async function removeFromTraject(
    lawId: string,
    { uneditedCopy = false }: { uneditedCopy?: boolean } = {},
  ): Promise<PromoteOutcome> {
    const trajectRef = activeTrajectRef.value;
    if (!trajectRef || promoteState.value[lawId] === 'busy') return null;
    setState(lawId, 'busy');
    promoteError.value = null;
    try {
      const url = uneditedCopy ? lawUneditedCopyUrl : trajectLawUrl;
      await apiFetch(url(trajectRef, lawId), { method: 'DELETE' });
      setState(lawId, null);
      return 'done';
    } catch (e) {
      setState(lawId, null);
      promoteError.value =
        e instanceof ApiError && e.status === 409 ? REMOVE_NOT_UNEDITED_TEXT : REMOVE_ERROR_TEXT;
      return 'error';
    }
  }

  return {
    promoteState,
    promoteError,
    clearPromoteError,
    addToTraject,
    removeFromTraject,
  };
}

<script setup lang="ts">
/**
 * AddLawSheet - "Regelwerk toevoegen" vanuit een traject, in één flow, gepresenteerd
 * als sheet (rechts; op klein scherm een bottom-sheet). Vervangt de eerdere
 * AddLawPopover, die de combobox-listbox van SearchPopover overnam voor iets
 * dat geen zoek-in-place maar een eigen taak is.
 *
 * 1. Zoek in het centrale corpus (op naam, law-id en BWB-id) via dezelfde
 *    traject-scoped zoek-API die de bibliotheekzoeker voedt - het traject
 *    federeert de centrale corpus-seed, dus die zoekt door het volledige
 *    centrale corpus en de eigen repo. Geen tweede zoekpad.
 * 2. Gevonden? "Toevoegen aan traject" zet het regelwerk op de lijst van het
 *    traject, en kopieert het eerst naar de traject-repo als het daar nog niet
 *    staat (useLawPromote). Staat het al onder "In dit traject" (de lijst of
 *    de diff, `trajectLawIds`), dan is de knop uitgeschakeld ("Al in dit
 *    traject").
 * 3. Niet gevonden? Met een BWB-id (direct getypt, of via de
 *    wetten.overheid.nl-zoeker) haalt "Ophalen naar traject" de tekst op en
 *    zet die meteen in het traject, zonder taalmodel. Verrijken is daarna een
 *    eigen aanvraag, vanaf het regelwerk.
 * 4. Staat de wet nergens (of alleen op papier)? Upload een PDF/DOCX; de
 *    conversie-naar-wet-keten levert het resultaat als review-taak.
 *
 * De sheet-opzet (nldd-sheet > nldd-page sticky-header > nldd-top-title-bar,
 * nldd-simple-section, footer) spiegelt EditSheet.vue en NewHarvestJobSheet.vue.
 */
import { ref, computed, watch, nextTick } from 'vue';
import { storeToRefs } from 'pinia';
import type { NLDDSheet } from '@nldd/design-system/sheet';
import type { NLDDTextField } from '@nldd/design-system/text-field';
import { useBwbSearch, MIN_QUERY_LENGTH } from '../composables/useBwbSearch';
import { useCorpus, type CorpusLaw } from '../corpus';
import { useTrajectsStore } from '../stores/trajects';
import { useLawPromote } from '../composables/useLawPromote';
import { bwbValidity, corpusLawValidity, type LawValidity } from '../composables/lawValidity';
import EndedLawDialog from './EndedLawDialog.vue';
import { fetchLawIntoTraject, type FetchStep } from '../composables/fetchLaw';
import { ApiError } from '../lib/apiFetch';
import { useLatest } from '../lib/useLatest';

const props = defineProps<{
  /** What "In dit traject" lists: picked and changed ids. Null while unknown. */
  trajectLawIds?: ReadonlySet<string> | null;
}>();

const emit = defineEmits<{
  /** The regelwerk is in the traject, from the central corpus or fetched. */
  promoted: [lawId: string];
  /** The same, but the sheet was closed before it was done; or it failed. */
  'finished-after-close': [error: string | null];
  'upload-requested': [];
}>();

/** An nldd input event: the value is on `detail` (CustomEvent) or on the target. */
type ValueEvent = Event & { detail?: { value?: string } | null };

/** What fetching a law came to, per bwb_id; no entry before and after. */
type FetchState = FetchStep | 'conflict' | 'no-text' | 'error' | { refusal: string };

const { activeTrajectRef, activeTraject } = storeToRefs(useTrajectsStore());
const corpus = useCorpus();
const { results: bwbResults, loading: bwbLoading, search: searchBwb, clear: clearBwb } = useBwbSearch();

const search = ref('');
const sheetRef = ref<NLDDSheet | null>(null);
const searchInputRef = ref<NLDDTextField | null>(null);

// 'search' | 'upload' - twee losse routes, gescheiden met een segmented control
// bovenin. Zonder die scheiding hing het uploaden als een full-width knop onder
// de zoeker, wat als submit-actie van het zoekformulier las.
const mode = ref<'search' | 'upload'>('search');
function onModeChange(e: Event) {
  const event = e as ValueEvent;
  const next = event.detail?.value ?? (event.target as { value?: string } | null)?.value;
  if (next === 'search' || next === 'upload') mode.value = next;
}

// Corpus-treffers (traject-gefedereerd: eigen repo + centrale seed) voor de
// huidige zoekterm.
const centralLaws = ref<CorpusLaw[]>([]);
const searching = ref(false);
const searchFailed = ref(false);

// The search is traject-scoped whenever a traject is active (see `runSearch`:
// it hits `/api/trajects/{ref}/corpus/laws`), so a failure is about *this
// traject's* library - its own repo could not be scanned - not the central
// corpus. What decides the scope is `activeTrajectRef` (read straight from the
// route, so it is there from the first render), NOT `activeTraject`: that one
// is looked up in the asynchronously loaded trajects list and is still null
// while the list is in flight, or when the list request itself failed. Keying
// the wording on the name alone would point the user at the central corpus for
// a request that never went there. So: name the traject when we know it, say
// "dit traject" when we only know there is one, and keep the central-corpus
// wording strictly for the no-traject search.
const searchFailedText = computed(() => {
  if (!activeTrajectRef.value) {
    return 'Het centrale corpus kon niet worden doorzocht. Probeer het opnieuw.';
  }
  const scope = activeTraject.value?.name
    ? `van ${activeTraject.value.name}`
    : 'van dit traject';
  return `De bibliotheek ${scope} kon niet worden doorzocht. Probeer het opnieuw.`;
});

// Shared add logic, also behind the button on the open rulework in LibraryView.
const { promoteState, promoteError, clearPromoteError, addToTraject } = useLawPromote(
  activeTrajectRef,
  async (lawId) => {
    const law = centralLaws.value.find((l) => l.law_id === lawId);
    const name = law ? displayName(law) : lawId;
    return confirmAdd(name, await corpusLawValidity(corpus, lawId));
  },
);
const endedLawDialog = ref<InstanceType<typeof EndedLawDialog> | null>(null);
async function confirmAdd(name: string, validity: LawValidity) {
  return (await endedLawDialog.value?.confirm(name, validity)) ?? false;
}

const fetchState = ref<Record<string, FetchState>>({});

// Adding goes on when the sheet is closed. Its result may then not open a
// regelwerk over what the reader is looking at, nor close a sheet that was
// opened again.
let opening = 0;
function stillOpen() {
  const { value: trajectRef } = activeTrajectRef;
  const started = opening;
  return {
    traject: () => activeTrajectRef.value === trajectRef,
    sheet: () => opening === started,
  };
}
// What a row says is about the traject it was fetched for.
watch(activeTrajectRef, () => {
  fetchState.value = {};
});

function displayName(law: CorpusLaw) {
  if (law.display_name) return law.display_name;
  if (law.name) return law.name;
  return law.law_id.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());
}

const sortedLaws = computed(() =>
  [...centralLaws.value].sort(
    (a, b) =>
      (a.source_priority ?? Number.MAX_SAFE_INTEGER) -
      (b.source_priority ?? Number.MAX_SAFE_INTEGER),
  ),
);

// Direct getypt BWB-id: bied ophalen aan zonder dat de externe zoeker het
// hoeft te vinden (acceptatie: "een BWB-id mag ook").
const bwbIdQuery = computed(() => {
  const term = search.value.trim().toUpperCase();
  return /^BWB[A-Z0-9]{3,17}$/.test(term) ? term : null;
});

// De directe rij alleen tonen zolang de externe zoeker hetzelfde id niet al
// als resultaat (met titel) toont - anders staan er twee rijen voor dezelfde
// wet met dezelfde harvest-knop.
const showDirectBwbRow = computed(
  () =>
    bwbIdQuery.value &&
    // The corpus may have it, and then it is there to add, not to fetch. So
    // only offer this once the corpus answered that it does not.
    !searching.value &&
    !searchFailed.value &&
    sortedLaws.value.length === 0 &&
    !bwbResults.value.some((r) => r.bwb_id === bwbIdQuery.value),
);

// Zijn er zichtbare resultaatrijen? Zo niet, dan tonen we een van de
// begeleidende toestanden (zoeken/mislukt/leeg) in plaats van de lijst.
const hasRows = computed(
  () => sortedLaws.value.length > 0 || showDirectBwbRow.value || bwbResults.value.length > 0,
);

const claimSearch = useLatest();
let debounceTimer: ReturnType<typeof setTimeout> | null = null;

watch(search, (q) => {
  clearBwb();
  searchFailed.value = false;
  clearPromoteError();
  if (debounceTimer) clearTimeout(debounceTimer);
  const term = q.trim();
  if (term.length < MIN_QUERY_LENGTH) {
    claimSearch();
    centralLaws.value = [];
    searching.value = false;
    return;
  }
  searching.value = true;
  debounceTimer = setTimeout(() => runSearch(term), 200);
});

async function runSearch(term: string) {
  const isCurrent = claimSearch();
  try {
    // Traject-scoped zoekopdracht: dekt de volledige centrale seed (het
    // traject federeert die) en de eigen repo.
    const { laws } = await corpus.searchLaws({ q: term, limit: 60 });
    if (!isCurrent()) return;
    centralLaws.value = laws;
    searchFailed.value = false;
    // Niets in het centrale corpus: val terug op wetten.overheid.nl zodat de
    // gebruiker een regeling kan ophalen.
    if (laws.length === 0) searchBwb(term);
  } catch {
    if (isCurrent()) {
      centralLaws.value = [];
      searchFailed.value = true;
    }
  } finally {
    if (isCurrent()) searching.value = false;
  }
}

function isInTraject(law: CorpusLaw) {
  return !!props.trajectLawIds?.has(law.law_id);
}

async function promote(law: CorpusLaw) {
  const still = stillOpen();
  const outcome = await addToTraject(law);
  if (!outcome || !still.traject()) return;
  if (!still.sheet()) {
    emit('finished-after-close', promoteError.value);
    clearPromoteError();
  } else if (outcome === 'done') {
    emit('promoted', law.law_id);
    close();
  }
}

function isFetching(bwbId: string) {
  const state = fetchState.value[bwbId];
  return state === 'waiting' || state === 'fetching';
}

function setFetchState(bwbId: string, state?: FetchState) {
  const { [bwbId]: _previous, ...rest } = fetchState.value;
  fetchState.value = state ? { ...rest, [bwbId]: state } : rest;
}

async function fetchToTraject(bwbId: string, lawName?: string) {
  const trajectRef = activeTrajectRef.value;
  if (!trajectRef || isFetching(bwbId)) return;
  const still = stillOpen();
  setFetchState(bwbId, 'fetching');
  if (!(await confirmAdd(lawName || bwbId, await bwbValidity(bwbId)))) {
    setFetchState(bwbId);
    return;
  }
  try {
    const lawId = await fetchLawIntoTraject(trajectRef, bwbId, (step) => {
      if (still.traject()) setFetchState(bwbId, step);
    });
    if (!still.traject()) return;
    setFetchState(bwbId);
    if (!still.sheet()) {
      emit('finished-after-close', null);
      return;
    }
    emit('promoted', lawId);
    close();
  } catch (e) {
    if (!still.traject()) return;
    const state = failedState(e);
    if (still.sheet()) {
      setFetchState(bwbId, state);
      return;
    }
    setFetchState(bwbId);
    emit('finished-after-close', `${lawName || bwbId}: ${fetchStateText(state)}`);
  }
}

/** What the row says about a fetch that ended with `error`. */
function failedState(error: unknown): FetchState {
  if (!(error instanceof ApiError)) return 'error';
  if (error.code === 'law_exists') return 'conflict';
  if (error.status === 422) return 'no-text';
  // These two have a body written for the reader, and trying again is no way out.
  const isExplained = error.code === 'repo_access_denied' || error.status === 429;
  return isExplained && error.body ? { refusal: error.body } : 'error';
}

function fetchStatusText(bwbId: string, fallback?: string) {
  return fetchStateText(fetchState.value[bwbId]) || fallback || '';
}

function fetchStateText(state?: FetchState) {
  if (typeof state === 'object') return state.refusal;
  switch (state) {
    case 'waiting':
      return 'In de wachtrij voor ophalen…';
    case 'fetching':
      return 'Ophalen van wetten.overheid.nl…';
    case 'conflict':
      return 'Staat al in dit traject of in het centrale corpus';
    case 'no-text':
      return 'wetten.overheid.nl heeft geen tekst van deze regeling';
    case 'error':
      return 'Ophalen mislukt. Probeer het opnieuw.';
    default:
      return '';
  }
}

function close() {
  // `?.` op hide zelf: in tests (happy-dom) is het custom element niet
  // geüpgraded en bestaat de methode niet.
  sheetRef.value?.hide?.();
}

// Vierde route naast promoten en harvest: een PDF/Word-document uploaden dat de
// conversie-naar-wet-keten start. De file-picker zelf leeft in LibraryView;
// eerst sluiten, anders opent de picker achter de sheet.
function requestUpload() {
  close();
  emit('upload-requested');
}

function onSearchInput(e: Event) {
  const event = e as ValueEvent;
  search.value = event.detail?.value ?? (event.target as { value?: string } | null)?.value ?? '';
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && !e.defaultPrevented) close();
}

function onSheetClose() {
  opening++;
  // A fetch that still runs keeps its row busy, so it is not asked for twice.
  fetchState.value = Object.fromEntries(
    Object.entries(fetchState.value).filter(([bwbId]) => isFetching(bwbId)),
  );
  search.value = '';
  mode.value = 'search';
  clearBwb();
  clearPromoteError();
}

/** Public API: open de sheet. De anchor uit de popover-tijd wordt genegeerd -
 *  een sheet plaatst zichzelf. */
async function show() {
  if (!sheetRef.value) return;
  sheetRef.value.show();
  await nextTick();
  searchInputRef.value?.focus?.();
}

defineExpose({ show });
</script>

<template>
  <!-- Geteleporteerd naar body door de aanroepende view (LibraryView), net als
       SearchPopover; een overlay die als split-view-sibling blijft staan erft
       ::slotted flex-grow en steelt paneelhoogte. -->
  <nldd-sheet
    ref="sheetRef"
    placement="right"
    width="480px"
    accessible-label="Regelwerk toevoegen aan traject"
    @close="onSheetClose"
  >
      <nldd-page sticky-header>
        <nldd-top-title-bar
          slot="header"
          text="Regelwerk toevoegen"
          dismiss-text="Annuleer"
          @dismiss="close"
        ></nldd-top-title-bar>

        <nldd-simple-section>
          <nldd-segmented-control
            size="md"
            width="full"
            :value="mode"
            accessible-label="Zoeken of uploaden"
            @change="onModeChange"
          >
            <nldd-segmented-control-item value="search" text="Zoeken"></nldd-segmented-control-item>
            <nldd-segmented-control-item value="upload" text="Uploaden"></nldd-segmented-control-item>
          </nldd-segmented-control>

          <nldd-spacer size="16"></nldd-spacer>

          <!-- Route 1: zoeken in het centrale corpus + BWB-harvest. -->
          <template v-if="mode === 'search'">
          <nldd-form-field
            label="Zoek een regelwerk"
            supporting-label="Op naam, law-id of BWB-id (bijv. BWBR0002399)"
          >
            <nldd-text-field
              ref="searchInputRef"
              size="md"
              width="full"
              :value="search"
              placeholder="Zoek een regelwerk of BWB-id…"
              @input="onSearchInput"
              @keydown="onKeydown"
            ></nldd-text-field>
          </nldd-form-field>

          <nldd-spacer size="16"></nldd-spacer>

          <!-- Fout bij promoten: banner boven de resultaten. -->
          <template v-if="promoteError">
            <nldd-inline-dialog variant="alert" :text="promoteError"></nldd-inline-dialog>
            <nldd-spacer size="12"></nldd-spacer>
          </template>

          <!-- Resultaatrijen: promoten (centraal corpus) of ophalen (BWB). -->
          <nldd-list v-if="hasRows" appearance="box-tinted">
            <!-- Centrale-corpus-treffers: promoten naar het traject. -->
            <nldd-list-item
              v-for="law in sortedLaws"
              :key="law.law_id"
              size="md"
              :data-law-id="law.law_id"
            >
              <nldd-text-cell
                :text="displayName(law)"
                :supporting-text="isInTraject(law) ? 'Al in dit traject' : law.source_name || undefined"
              ></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-cell>
                <nldd-button
                  size="sm"
                  appearance="primary"
                  text="Toevoegen aan traject"
                  :disabled="isInTraject(law) || undefined"
                  :loading="promoteState[law.law_id] === 'busy' || undefined"
                  @click="promote(law)"
                ></nldd-button>
              </nldd-cell>
            </nldd-list-item>

            <!-- Direct getypt BWB-id: ophalen zonder externe zoeker. -->
            <!-- `&& bwbIdQuery` changes nothing at runtime (showDirectBwbRow already
                 requires it); it narrows bwbIdQuery to a string for the type checker. -->
            <nldd-list-item v-if="showDirectBwbRow && bwbIdQuery" size="md" :data-bwb-id="bwbIdQuery">
              <nldd-icon-cell size="20"><nldd-icon icon="harvest"></nldd-icon></nldd-icon-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-text-cell
                :text="bwbIdQuery"
                :supporting-text="fetchStatusText(bwbIdQuery, 'Haal dit BWB-id op uit wetten.overheid.nl')"
              ></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-cell>
                <nldd-button
                  size="sm"
                  appearance="primary"
                  text="Ophalen naar traject"
                  :loading="isFetching(bwbIdQuery) || undefined"
                  @click="fetchToTraject(bwbIdQuery)"
                ></nldd-button>
              </nldd-cell>
            </nldd-list-item>

            <!-- Externe wetten.overheid.nl-treffers: ophalen. -->
            <nldd-list-item
              v-for="result in bwbResults"
              :key="result.bwb_id"
              size="md"
              :data-bwb-id="result.bwb_id"
            >
              <nldd-icon-cell size="20"><nldd-icon icon="harvest"></nldd-icon></nldd-icon-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-text-cell
                :text="result.title"
                :supporting-text="fetchStatusText(result.bwb_id, `${result.type} - ${result.bwb_id}`)"
              ></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-cell>
                <nldd-button
                  size="sm"
                  appearance="primary"
                  text="Ophalen naar traject"
                  :loading="isFetching(result.bwb_id) || undefined"
                  @click="fetchToTraject(result.bwb_id, result.title)"
                ></nldd-button>
              </nldd-cell>
            </nldd-list-item>
          </nldd-list>

          <!-- Toestanden zonder zichtbare resultaatrijen. -->
          <template v-else>
            <nldd-inline-dialog v-if="searching" text="Zoeken in het centrale corpus…"></nldd-inline-dialog>
            <nldd-inline-dialog
              v-else-if="searchFailed"
              variant="alert"
              text="Zoeken is mislukt"
              :supporting-text="searchFailedText"
            ></nldd-inline-dialog>
            <nldd-inline-dialog
              v-else-if="bwbLoading"
              text="Zoeken op wetten.overheid.nl..."
            ></nldd-inline-dialog>
            <nldd-inline-dialog
              v-else-if="search.length > 0 && search.length < MIN_QUERY_LENGTH"
              text="Typ minimaal drie tekens om te zoeken"
            ></nldd-inline-dialog>
            <nldd-inline-dialog
              v-else-if="search.length >= MIN_QUERY_LENGTH"
              text="Geen resultaten gevonden"
              supporting-text="Zoek op naam, law-id of BWB-id (bijv. BWBR0002399)"
            ></nldd-inline-dialog>
          </template>
          </template>

          <!-- Route 2: upload een PDF/DOCX wanneer de wet nergens (of alleen op
               papier) staat; de conversie-naar-wet-keten levert het resultaat
               als review-taak. -->
          <template v-else>
            <!-- No form field: the button is no input, it asks LibraryView
                 to open its file picker. -->
            <nldd-inline-dialog
              horizontal-alignment="left"
              text="Upload een document"
              supporting-text="PDF of Word. Bij deze conversie leest AI het document: er is geen route naar een regelwerk zonder taalmodel. De keten zet het om naar een eerste opzet van het regelwerk en verrijkt die; het resultaat komt terug als review-taak bij Taken."
            >
              <nldd-button
                slot="actions"
                appearance="secondary"
                start-icon="upload-to-cloud"
                text="Bestand kiezen…"
                data-testid="add-law-upload"
                @click="requestUpload"
              ></nldd-button>
            </nldd-inline-dialog>
          </template>
        </nldd-simple-section>
      </nldd-page>
  </nldd-sheet>
  <EndedLawDialog ref="endedLawDialog" />
</template>

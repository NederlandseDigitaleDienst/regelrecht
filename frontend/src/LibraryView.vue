<script setup lang="ts">
import { ref, computed, shallowRef, nextTick, watch, watchEffect, onBeforeUnmount, inject } from 'vue';
import { storeToRefs } from 'pinia';
import { useRoute, useRouter, onBeforeRouteUpdate, onBeforeRouteLeave } from 'vue-router';
import type { RouteLocationNormalized } from 'vue-router';
import type { NLDDButton } from '@nldd/design-system/button';
import type { NLDDModalDialog } from '@nldd/design-system/modal-dialog';
import type { NLDDSearchField } from '@nldd/design-system/search-field';
import type { NLDDTabBarItem } from '@nldd/design-system/tab-bar';
import ArticleText from './components/ArticleText.vue';
import MachineReadable from './components/MachineReadable.vue';
import YamlView from './components/YamlView.vue';
import ActionSheet from './components/ActionSheet.vue';
import SearchPopover from './components/SearchPopover.vue';
import AddLawSheet from './components/AddLawSheet.vue';
import EndedLawDialog from './components/EndedLawDialog.vue';
import EnrichSheet from './components/EnrichSheet.vue';
import { useLawPromote } from './composables/useLawPromote';
import { corpusLawValidity, lawValidity, validityNotice } from './composables/lawValidity';
import { useTrajectValidity } from './composables/useTrajectValidity';
import DocumentList from './components/DocumentList.vue';
import DocumentEditor from './components/DocumentEditor.vue';
import TrajectDetailsPane from './components/TrajectDetailsPane.vue';
import TrajectStructureSheet from './components/TrajectStructureSheet.vue';
import TrajectMembersPane from './components/TrajectMembersPane.vue';
import InviteMembersSheet from './components/InviteMembersSheet.vue';
import TasksCategoriesPane from './components/TasksCategoriesPane.vue';
import TasksListPane from './components/TasksListPane.vue';
import RunsListPane from './components/RunsListPane.vue';
import RunDetailSheet from './components/RunDetailSheet.vue';
import TasksSidebarItem from './components/TasksSidebarItem.vue';
import UploadConfirmDialog from './components/UploadConfirmDialog.vue';
import { useAuth, ensureAuthReady } from './composables/useAuth';
import {
  readLocalFavorites,
  toggleLocalFavorite,
  moveLocalFavoritesToAccount,
} from './composables/useLocalFavorites';
import { useCorpus } from './corpus';
// useEnrichState (bovenop useTaskActions), niet useTasks: LibraryView heeft
// alleen gerichte refreshes nodig - na een geannuleerde job, na een eigen
// aanvraag - en mag daarvoor niet de 30s-poll aanzetten (die hoort bij de
// taken-componenten, en anonieme bezoekers pollen nooit).
import { useEnrichState } from './composables/useEnrichState';
import { useTrajectsStore } from './stores/trajects';
import { useFeatureFlagsStore } from './stores/featureFlags';
import { useScenarios } from './composables/useScenarios';
import { lawRemovableUrl, lawUploadUrl, favoritesUrl, favoriteUrl } from './composables/corpusUrls';
import {
  CORPUS_LOADING_SUPPORTING_TEXT,
  CORPUS_LOADING_TEXT,
  SUPPORT_EMAIL,
  paneChromeVisible,
} from './constants';
import { useAppChromeStore } from './stores/appChrome';
import { homeTarget } from './composables/useLastVisitedRoute';
import { useDocumentsManager } from './composables/useDocumentsManager';
import { useTrajectDocumentJobs } from './composables/useTrajectDocumentJobs';
import { useDocumentUpload } from './composables/useDocumentUpload';
import { useAddActions } from './composables/useAddActions';
import { useDocumentTaskReview } from './composables/useDocumentTaskReview';
import { useVirtualRows } from './composables/useVirtualRows';
import type { PageScroller } from './composables/useVirtualRows';
import { formatLawDate } from './lib/lawDate';
import { humanizeLawId, resolveLawName } from './lib/lawName';
import { officialTextUrl } from './lib/searchResults';
import { sameTraject } from './lib/taskReview';
import { apiFetch, apiFetchJson, ApiError } from './lib/apiFetch';
import { uploadMultipart } from './lib/uploadMultipart';
import { useLatest } from './lib/useLatest';
import { holdRetryFloor, RETRY_MIN_SPINNER_MS } from './lib/retryFeedback';
import { singleParam } from './lib/routeParams';
import type { RequestError } from './lib/apiFetch';
import type { ExecutionAction, LawArticle, LawDocument } from './lib/lawFormat';
import type { CorpusLaw } from './corpus';
import type { RunningTaskJob } from './composables/useTasks';
import type { UploadResult } from './lib/uploadMultipart';
import { articleLabel, articleReference, articleShortLabel } from './lib/articleLabel';

/** What TasksCategoriesPane emits on `select` (its own key names). */
interface CategorySelection {
  categorie: string;
  lawId: string | null;
}

/** A "Recent bekeken" entry as stored in localStorage. */
interface RecentLaw {
  law_id: string;
  name: string;
}

/** One block of the primary sidebar. */
interface SidebarSection {
  key: string;
  title: string;
  laws: CorpusLaw[];
  empty?: boolean;
  /** What the section says instead of a list when it is `empty`. */
  emptyText?: string;
  /** The laws are the matches of the quick search, not the whole section. */
  filtered?: boolean;
}

/** A `legal_basis` entry of a rulework (the law format's keys). */
interface LegalBasisEntry {
  law_id: string;
  article?: string | number | null;
  description?: string | null;
}

/** The parsed rulework, with the extra top-level fields this view reads by name. */
interface LibraryLawDocument extends LawDocument {
  law_id?: string;
  legal_basis?: LegalBasisEntry[];
}

/** A paused navigation or an in-view action waiting on the unsaved-changes guard. */
type PendingLeave =
  | { type: 'inview'; run: () => void }
  | { type: 'route'; resolve: (proceed: boolean) => void };

const { authenticated, loading: authLoading } = useAuth();

// Provided by AppShell: shows the login-warning popover anchored to an element,
// so "Bewerken" gates on login the same way the Editor tab does.
const showLoginWarning = inject<((anchorEl: EventTarget | null | undefined, redirectHref?: string) => void) | null>(
  'showLoginWarning',
  null,
);
// Wire on the trigger's @pointerdown.capture so a re-tap on "Bewerken" toggles
// the login warning closed instead of reopening it (see AppShell). No-op default.
const onLoginTriggerPointerdown = inject('onLoginTriggerPointerdown', () => {});
// The detail-pane "Bewerken" button, used as the popover anchor for edit
// actions that don't originate from a click on the button itself.
const editButton = ref<NLDDButton | null>(null);


// Label of the back-button that returns to the Home sidebar from underlying
// pages. Kept fixed as "Home" even though the sidebar's own heading is now
// traject-aware (see sidebarTitle) - a back-button reads more naturally as
// "Home" than as the traject name.
const LIBRARY_HOME_BACK_TEXT = 'Home';

const route = useRoute();
const router = useRouter();

// Active traject (null = global browse). Derived from the URL via
// `route.params.trajectRef`, so the new `library-traject` route makes the
// bibliotheek traject-aware without any extra plumbing.
const trajectsStore = useTrajectsStore();
const { activeTrajectRef, activeTraject } = storeToRefs(trajectsStore);
const { refreshTrajects } = trajectsStore;
const { registerSearchPopover, setLibraryEmpty, openSearch } = useAppChromeStore();

// Favorites without an account live in this browser (useLocalFavorites), in
// Corpus juris only: a traject needs a login anyway. The sidebar says so, and
// points at an account, which keeps them for good.
// Only once /auth/status has answered: before that `authenticated` reads
// false, and a logged-in user would see the browser's star.
const localFavorites = computed(
  () => !authLoading.value && !authenticated.value && !activeTrajectRef.value,
);
// The public account-request page; a top-level route outside this view. A
// click that asks for a new tab or window keeps the link's own behavior.
const accountRequestHref = computed(() => router.resolve({ name: 'account-aanvragen' }).href);
function goToAccountRequest(event: MouseEvent) {
  if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  router.push({ name: 'account-aanvragen' });
}

// Primary-sidebar heading: the active traject's name, or 'Corpus juris' for the
// public/global corpus (logged-out, or logged-in without a chosen traject).
// Replaces the old fixed 'RegelRecht' now that Home is traject-aware.
const sidebarTitle = computed(() =>
  activeTrajectRef.value ? activeTraject.value?.name || 'Traject…' : 'Corpus juris',
);
// Laadtekst die aansluit op wat er stráks in de kop staat: binnen een traject
// laden we dat traject, daarbuiten de globale corpus. Gekoppeld aan
// activeTrajectRef (niet aan ingelogd-zijn): ingelogd zonder gekozen traject is
// nog steeds de Corpus juris-scope, en de kop zegt dat ook.
const sidebarLoadingText = computed(() =>
  activeTrajectRef.value ? 'Traject laden' : 'Corpus juris laden',
);

// --- Werkdocumenten (folded into Home) ----------------------------------
// The active traject's werkdocumenten live inside Home: a "Werkdocumenten"
// entry in the primary sidebar opens the document list in the secondary sidebar
// and the editor in main (route `werkdocumenten-traject`). Ported from the old
// standalone WerkdocumentenView; DocumentEditor self-contains the rename / save
// / delete / conflict UI, so LibraryView only wires the manager, list and the
// unsaved-changes guard.
// Werkdocumenten upload (ported from main #918): file picker -> server-side
// markdown conversion -> poll the conversion jobs. Created before the manager
// so it can reserve converting target names against create/rename collisions.
const docJobs = useTrajectDocumentJobs(activeTrajectRef);
const { jobs: conversionJobs, cancelJob: cancelConversionJob } = docJobs;
// Verrijken kan ook vanuit de corpusweergave, met dezelfde twee knoppen als in
// een traject. De knop staat er dus altijd zodra er een wet is; ontbreekt de
// login of het traject, dan routeert hij net als "Bewerken" ernaast in plaats
// van te verdwijnen. Zonder traject is er namelijk niets om het voorstel ín te
// landen: het endpoint hangt onder /api/trajects/{ref}/.
const canEnrich = computed(() => !!selectedLawId.value);

// Wat er nog ontbreekt voordat verrijken hier kan. Loopt gelijk op met de gate
// in `enrichSelectedLaw`, zodat de tekst boven de knoppen belooft wat de klik
// daarna doet. De lege staat gebruikt het voor de uitleg en voor de vorm van
// het knoplabel.
const enrichNeeds = computed(() => {
  if (!authenticated.value) return 'login';
  if (!activeTrajectRef.value) return 'traject';
  return '';
});


// The sheet asks what to enrich and with which model, sends the request and
// reports a refusal itself. requestEnrich refreshes the task list, so after a
// request the pane shows the busy state without anything said here.
const enrichSheetRef = ref<InstanceType<typeof EnrichSheet> | null>(null);
function enrichSelectedLaw(anchorEl: EventTarget | null) {
  if (!selectedLawId.value) return;
  if (!authenticated.value || !activeTrajectRef.value) {
    // openEditor regelt beide: login-popover op deze knop, of de editor-route
    // die de trajectkiezer toont.
    openEditor(anchorEl);
    return;
  }
  enrichSheetRef.value?.show();
}

const docsMgr = useDocumentsManager(
  activeTrajectRef,
  // A job without a target path reserves nothing: the manager only asks
  // whether a given string path is reserved, so leaving the nulls out matches.
  () => conversionJobs.value.map((j) => j.target_path).filter((p): p is string => p !== null),
);
const {
  documents: docList,
  listLoading: docsLoading,
  listError: docsError,
  currentPath: openDocPath,
  hasChanges: docHasChanges,
  saving: docSaving,
  open: openDoc,
  startNew: startNewDoc,
  close: closeDoc,
  refreshList: refreshDocList,
} = docsMgr;

const isWerkdocMode = computed(() => route.name === 'werkdocumenten-traject');
const hasOpenDoc = computed(() => !!openDocPath.value);
// A conversion job has no .md to open yet; clicking its row "opens" it in the
// main pane — a loading state while running, a failure + retry when failed.
// This holds that job's target path; viewedJob resolves it to the job.
const viewingJobPath = ref<string | null>(null);
const viewedJob = computed(() => conversionJobs.value.find((j) => j.target_path === viewingJobPath.value));
// A failure never stays in the polled jobs: the endpoint returns
// pending/processing only (failures surface as a job_failed task instead - see
// list_traject_document_jobs, which the editor-api always calls with
// include_failed = false since #939 dropped the tasks.job_review flag), so the
// job simply vanishes and `viewedJob` goes undefined. Set by the jobs watcher
// when a viewed job disappeared without leaving its .md behind. Resets whenever
// the viewed path changes, so it can't leak onto the next job.
const viewingJobFailed = ref(false);
watch(viewingJobPath, () => { viewingJobFailed.value = false; });
const viewedJobFailed = computed(() => viewingJobFailed.value || viewedJob.value?.status === 'failed');
// Highlight either the open document or the conversion job being viewed.
const docSelectedPath = computed(() => openDocPath.value || viewingJobPath.value);
// When conversion jobs change: refresh the list so a finished job's .md replaces
// its pending row. If the user is viewing that job, keep the view while the job
// is still listed (running, or failed while the flag keeps failures here); once
// it drops out, open the freshly converted document - but only once the .md is
// actually there, because dropping out means completed OR failed.
watch(conversionJobs, async (now, prev) => {
  // Any job leaving the list can have produced a document, so refresh on a
  // departure rather than on a shrinking count - a job leaving and another
  // starting in the same poll keeps the length equal.
  const departed = prev.some((j) => !now.some((n) => n.target_path === j.target_path));
  if (departed) await refreshDocList();
  // Deep-link / refresh: the URL may address a path that only now turns out to be
  // a conversion job (jobs load a tick after the page). Switch from the failing
  // real-doc open to its job view.
  const routed = isWerkdocMode.value && route.params.docPath ? String(route.params.docPath) : null;
  if (routed && viewingJobPath.value !== routed && now.some((j) => j.target_path === routed)) {
    viewingJobPath.value = routed;
    if (openDocPath.value === routed) closeDoc();
  }
  const p = viewingJobPath.value;
  if (!p) return;
  if (now.some((j) => j.target_path === p)) return; // still listed — keep its view
  // Gone from the polled jobs. Only a written .md proves it completed: a failed
  // conversion drops out too and never wrote one, so opening it would 404 into
  // a generic load error instead of saying it failed.
  if (!docList.value.some((d) => d.path === p)) {
    viewingJobFailed.value = true;
    return;
  }
  viewingJobPath.value = null;
  openDoc(p);
});

// Resolve a werkdoc URL path to a view: a conversion job (running/failed) shows
// its job view (no fetch); anything else opens as a real document. On a fresh
// deep-link the jobs aren't loaded yet, so a job path first opens as a doc and
// the watcher above corrects it once the jobs arrive.
function showWerkdocPath(p: string | null) {
  if (!p) { viewingJobPath.value = null; closeDoc(); return; }
  // Al bewust op de job-weergave gezet (bijv. "Bekijk document" vanuit een
  // lopende taak, of de conversionJobs-watcher): behoud die, ook al is de
  // jobs-lijst nog niet gepolld - anders zou dit 'm als gewoon document openen
  // en de 404/‘mislukt’-staat laten opflitsen. De watcher bevestigt de job
  // zodra de poll landt, of opent de .md zodra de conversie klaar is.
  if (viewingJobPath.value === p) return;
  if (conversionJobs.value.some((j) => j.target_path === p)) {
    viewingJobPath.value = p;
    if (openDocPath.value) closeDoc();
    return;
  }
  viewingJobPath.value = null;
  if (openDocPath.value !== p) openDoc(p);
}
// `confirm: true`: het gekozen bestand wacht in `pendingDocUpload` op de
// bevestigingsdialoog, die vertelt of er AI aan te pas komt en (waar er iets te
// kiezen valt) om toestemming vraagt.
const {
  fileInput: docFileInput,
  uploadError: docUploadError,
  uploadRetryable: docUploadRetryable,
  pendingFile: pendingDocUpload,
  onUpload: onDocUpload,
  onFileChange: onDocFileChange,
  confirmUpload: confirmDocUpload,
  cancelUpload: cancelDocUpload,
} = useDocumentUpload(docsMgr.uploadDocument, (result) => {
  docJobs.refresh();
  // De conversie is ook een wacht-taak. Zonder deze refresh wacht de takenlijst
  // op zijn eigen 30s-poll en staat de taak die je zojuist in gang zette er nog
  // niet in als je er meteen naartoe navigeert.
  refreshTasks();
  // Only called on success; the failure branch of the union has no targetPath.
  const targetPath = result?.ok ? result.targetPath : undefined;
  if (!targetPath) return;
  // Vanuit de takenlijst ("Probeer opnieuw") staan we niet in werkdoc-modus, en
  // `showUploadedJob` zet alleen state die dáár rendert - de gebruiker zou dan
  // op zijn takenlijst blijven staan zonder enig teken dat de upload aankwam.
  // Navigeer in dat geval naar de job-weergave, dezelfde bestemming die
  // "Bekijk document" opent.
  if (!isWerkdocMode.value) {
    if (activeTrajectRef.value) {
      router.push({
        name: 'werkdocumenten-traject',
        params: { trajectRef: activeTrajectRef.value, docPath: targetPath },
      });
    }
    return;
  }
  showUploadedJob(targetPath);
}, { confirm: true });
// Poll conversion jobs only while the werkdocumenten sidebar is open.
watch(
  isWerkdocMode,
  (on) => {
    if (on) { docJobs.startPolling(); }
    else { docJobs.stopPolling(); viewingJobPath.value = null; }
  },
  { immediate: true },
);
onBeforeUnmount(() => docJobs.stopPolling());

// Surface an upload failure in a modal (not inline); dismissing clears it.
const uploadErrorModalEl = ref<NLDDModalDialog | null>(null);
watch(docUploadError, async (err) => {
  await nextTick();
  if (err) uploadErrorModalEl.value?.show?.();
  else uploadErrorModalEl.value?.hide?.();
});
function dismissUploadError() {
  docUploadError.value = null;
}

// A failed cancel gets a word too: the job is still converting, so leaving
// the user back at the list with no word would have the UI claim something it
// didn't do. A critical notification, which stays until dismissed: with one
// way out there is nothing to choose, so it is no dialog.
const jobCancelError = ref<string | null>(null);
function dismissJobCancelError() {
  jobCancelError.value = null;
}
function retryUpload() {
  docUploadError.value = null;
  nextTick(() => onDocUpload());
}

// --- Wet of regel toevoegen uit een geüpload document ----------------------
// De "+" onder de wettenlijst (alleen in een traject): upload een PDF/Word-
// document dat de backend omzet naar een basis-wet en automatisch verrijkt;
// het resultaat komt terug als law_create-taak in het Taken-paneel. De
// multipart-POST en foutclassificatie delen we met de werkdocument-upload
// via `uploadMultipart`.
async function uploadLawDocument(file: File): Promise<UploadResult> {
  if (!activeTrajectRef.value) {
    return { ok: false, error: 'Geen actief traject.', retryable: false };
  }
  return uploadMultipart(lawUploadUrl(activeTrajectRef.value), file);
}
const lawUploadStarted = ref(false);
function dismissLawUploadStarted() {
  lawUploadStarted.value = false;
}
const {
  fileInput: lawFileInput,
  uploadError: lawUploadError,
  uploadRetryable: lawUploadRetryable,
  onUpload: onLawUpload,
  onFileChange: onLawFileChange,
} = useDocumentUpload(uploadLawDocument, () => {
  lawUploadStarted.value = true;
  refreshTasks();
});
// Zelfde modal-behandeling als de werkdocument-upload, met een eigen modal
// zodat de retry-actie de juiste picker heropent.
const lawUploadErrorModalEl = ref<NLDDModalDialog | null>(null);
watch(lawUploadError, async (err) => {
  await nextTick();
  if (err) lawUploadErrorModalEl.value?.show?.();
  else lawUploadErrorModalEl.value?.hide?.();
});
function dismissLawUploadError() {
  lawUploadError.value = null;
}
function retryLawUpload() {
  lawUploadError.value = null;
  nextTick(() => onLawUpload());
}

// --- Wet toevoegen uit het centrale corpus (kopiëren of ophalen) -----------
// De zoek-flow achter "Zoeken in het centrale corpus…": promoten kopieert de
// wet naar de traject-repo, en een niet-gevonden wet wordt met een BWB-id van
// wetten.overheid.nl opgehaald (AddLawSheet).
const addLawSheetRef = ref<InstanceType<typeof AddLawSheet> | null>(null);
const inviteMembersSheetRef = ref<InstanceType<typeof InviteMembersSheet> | null>(null);
function openAddLawSearch() {
  addLawSheetRef.value?.show();
}

// De universele "Toevoegen"-knop in de header (AppShell) vuurt intenties; hier
// worden ze omgezet in de bestaande acties. LibraryView is altijd gemount binnen
// een traject, dus de tellers worden altijd opgevangen.
const addActions = useAddActions();
watch(() => addActions.addLaw.value, () => openAddLawSearch());
watch(() => addActions.newWerkdoc.value, () => headerAddWerkdoc('new'));
watch(() => addActions.uploadWerkdoc.value, () => headerAddWerkdoc('upload'));
// Alleen de sheet openen, geen navigatie: de InviteMembersSheet leeft hier en is
// altijd bereikbaar. Na een geslaagde invite seint hij membersChanged, waar de
// leden-pane op herlaadt.
watch(() => addActions.inviteMembers.value, () => inviteMembersSheetRef.value?.show());

// Werkdocument nieuw/upload vanuit de header: zorg eerst voor werkdoc-modus (de
// nieuw-document-editor en de file-picker leven daar), voer daarna de actie uit.
async function headerAddWerkdoc(kind: 'new' | 'upload') {
  if (!isWerkdocMode.value) {
    goToWerkdocumenten();
    await nextTick();
  }
  if (kind === 'new') onDocNew();
  else onDocUpload();
}
// Na een geslaagde toevoeging (via de AddLawSheet): index verversen (de wet
// staat nu onder "In dit traject") en de wet openen.
async function onLawPromoted(lawId: string) {
  // It may have been in the traject before, as another regelwerk.
  trajectValidity.forget(lawId);
  const trajectRef = activeTrajectRef.value;
  await loadIndex();
  if (activeTrajectRef.value === trajectRef) selectLaw(lawId);
}
// The reader closed the sheet before it was done and may be reading something
// else: list the regelwerk without opening it, or say that adding it failed.
const lateAddError = ref<string | null>(null);
function onAddFinishedAfterClose(error: string | null) {
  lateAddError.value = error;
  if (!error) loadIndex();
}
watch(activeTrajectRef, () => {
  lateAddError.value = null;
});

// "Toevoegen aan traject" on the open rulework: someone who found it through
// search, or followed a link, can bring it into the traject from where they
// are, without looking it up again in the sheet behind "+".
const {
  promoteState,
  promoteError,
  addToTraject,
  removeFromTraject,
  clearPromoteError,
} = useLawPromote(activeTrajectRef, async (lawId) => {
  // Before the wait: the reader may open another rulework meanwhile.
  const name = lawTitle.value;
  const validity = await corpusLawValidity(corpus, lawId);
  return (await endedLawDialog.value?.confirm(name, validity)) ?? false;
});
const endedLawDialog = ref<InstanceType<typeof EndedLawDialog> | null>(null);
// Offered for any rulework not yet under "In dit traject". Until the entry and
// the picked list are known both buttons stay away: the entry's
// `source_priority` decides between only listing it (0, the traject's own
// repository) and copying it first.
const canAddOpenLawToTraject = computed(() => {
  const lawId = selectedLawId.value;
  return !!activeTrajectRef.value && !!lawId && lawEntry.value?.source_priority != null
    && !!pickedLawIds.value && !trajectLawIds.value.has(lawId);
});
// Not offered for a rulework with edits, which the diff keeps in the section,
// nor while the diff is unknown.
const canRemoveOpenLawFromTraject = computed(() => {
  const lawId = selectedLawId.value;
  if (!activeTrajectRef.value || !lawId || !changedLawIds.value) return false;
  return changedLawIds.value.has(lawId)
    ? openLawIsRemovable.value
    : !!pickedLawIds.value?.has(lawId);
});
const openLawBusyInTraject = computed(
  () => !!selectedLawId.value && promoteState.value[selectedLawId.value] === 'busy',
);
async function addOpenLawToTraject() {
  const lawId = selectedLawId.value;
  const trajectRef = activeTrajectRef.value;
  const entry = lawEntry.value;
  if (!lawId || !trajectRef || !entry) return;
  const outcome = await addToTraject({ law_id: lawId, source_priority: entry.source_priority });
  // The reader may have moved to another rulework or traject meanwhile; what
  // follows is about the one this started on.
  const stillHere = selectedLawId.value === lawId && activeTrajectRef.value === trajectRef;
  if (outcome === 'error' && !stillHere) clearPromoteError();
  if (outcome !== 'done' || activeTrajectRef.value !== trajectRef) return;
  const copied = entry.source_priority !== 0;
  await loadIndex();
  if (!copied || selectedLawId.value !== lawId || activeTrajectRef.value !== trajectRef) return;
  // The traject now holds its own copy: show that one, and where it lives.
  refreshLawEntry();
  loadLaw(lawId);
}
async function removeOpenLawFromTraject() {
  const lawId = selectedLawId.value;
  const trajectRef = activeTrajectRef.value;
  if (!lawId || !trajectRef) return;
  const deleteFiles = openLawIsRemovable.value;
  const outcome = await removeFromTraject(lawId, { deleteFiles });
  const stillHere = selectedLawId.value === lawId && activeTrajectRef.value === trajectRef;
  if (outcome === 'error' && !stillHere) clearPromoteError();
  if (outcome !== 'done' || activeTrajectRef.value !== trajectRef) return;
  if (deleteFiles) trajectValidity.forget(lawId);
  await loadIndex();
  if (!deleteFiles || selectedLawId.value !== lawId || activeTrajectRef.value !== trajectRef) return;
  // The files are gone: show the central rulework, and where it lives. One that
  // was fetched has no other source, so there is nothing left to show.
  const answered = await refreshLawEntry();
  if (selectedLawId.value !== lawId || activeTrajectRef.value !== trajectRef) return;
  if (lawEntry.value || !answered) {
    loadLaw(lawId);
    return;
  }
  forgetRecentLaw(lawId);
  router.push(libraryRouteFor());
}

// Name the open document in the unsaved-changes guard so it's clear what's at
// risk (falls back to a generic phrasing if the name isn't resolved yet).
const docNavGuardText = computed(() => {
  const name = docsMgr.displayTitle(openDocPath.value);
  return name
    ? `'${name}' heeft wijzigingen die nog niet zijn opgeslagen. Als je verdergaat, gaan ze verloren.`
    : 'Dit document heeft wijzigingen die nog niet zijn opgeslagen. Als je verdergaat, gaan ze verloren.';
});

// Enter the werkdocumenten section (from the primary sidebar / traject menu).
function goToWerkdocumenten() {
  if (!activeTrajectRef.value) return;
  router.push({ name: 'werkdocumenten-traject', params: { trajectRef: activeTrajectRef.value } });
}

// --- Taken (folded into Home) -----------------------------------------------
// The user's taken live inside Home too: a "Taken"-item in the primary sidebar
// (below Instellingen and Werkdocumenten) opens the categories in the secondary
// sidebar (route `taken-traject`), and the chosen category's task list in main -
// the Instellingen shape, not the werkdocumenten one. A task itself still never
// opens in main: "Beoordelen" navigates to the editor or the addressed
// werkdocument.
const isTakenMode = computed(() => route.name === 'taken-traject');
const takenCategorie = computed(() => singleParam(route.params.categorie) || null);
// Only meaningful under `wet`; the route allows the segment either way, so pin
// it here rather than let a stray /taken/alle/kieswet filter anything. Note the
// param is `contextLawId`, not `lawId` - see the route comment: `lawId` would
// make this view open the law as well as filter by it.
const takenLawId = computed(() =>
  takenCategorie.value === 'wet' ? (singleParam(route.params.contextLawId) || null) : null,
);
function goToTaken() {
  if (!activeTrajectRef.value) return;
  router.push({ name: 'taken-traject', params: { trajectRef: activeTrajectRef.value } });
}
// "Annuleer conversie" vanuit de takenlijst. Hergebruikt de foutmodal van de
// job-weergave: een mislukte cancel mag niet stil blijven, want de rij blijft
// dan staan terwijl de UI doet alsof er iets gebeurde. `useTasks` merkt de
// verdwenen job pas op bij zijn volgende poll (30s), dus refresh meteen.
async function onCancelTaskJob(job: RunningTaskJob) {
  const res = await cancelConversionJob(job.job_id);
  if (!res?.ok) {
    jobCancelError.value = res?.error || 'Annuleren mislukt.';
    return;
  }
  await refreshTasks();
}

// "Bekijk document" vanuit een lopende conversie-taak. Zet viewingJobPath vóór
// de navigatie, zodat de resolutie het pad niet eerst als gewoon document opent
// (de jobs-lijst is bij binnenkomst nog niet gepolld) - dat gaf de flits tussen
// "aan het converteren" en "mislukt". showWerkdocPath respecteert een al
// gezette viewingJobPath, dus de job-weergave staat er meteen; de
// conversionJobs-watcher bevestigt de job zodra de poll landt.
function onViewTaskJob(path: string) {
  if (!activeTrajectRef.value || !path) return;
  viewingJobPath.value = path;
  router.push({ name: 'werkdocumenten-traject', params: { trajectRef: activeTrajectRef.value, docPath: path } });
}

function goToTakenCategorie({ categorie, lawId }: CategorySelection) {
  if (!activeTrajectRef.value) return;
  router.push({
    name: 'taken-traject',
    params: { trajectRef: activeTrajectRef.value, categorie, contextLawId: lawId || undefined },
  });
}
// Title of the chosen category, for both the top title bar and the heading in
// main. A law context carries the display name (the route carries only the
// law_id); the corpus reader shares its names list with TasksCategoriesPane,
// so this is not a second fetch.
const corpus = useCorpus();
const corpusLawName = corpus.displayName;
const TAKEN_TITELS: Record<string, string> = {
  alle: 'Alle taken',
  prioriteit: 'Prioriteit',
  wachten: 'Wachten op',
  werkdocumenten: 'Werkdocumenten',
  // Alleen bereikbaar via een handmatig getypte /taken/wet zonder id; het panel
  // linkt altijd naar één wet.
  wet: 'Regelwerken',
};
const takenTitle = computed(() => {
  if (!takenCategorie.value) return undefined;
  if (takenLawId.value) return corpusLawName(takenLawId.value);
  return TAKEN_TITELS[takenCategorie.value];
});

// --- Instellingen (traject details + leden, folded into Home) ---------------
// De structuurcontrole is dezelfde Instellingen-plek met een sheet erover, dus
// hij telt hier als Instellingen > Algemeen: die pane hoort onder de sheet te
// staan, en het adres is meteen de open-stand van de sheet.
const isStructureCheck = computed(() => route.name === 'traject-structuur-controle');
const isInstellingenMode = computed(
  () => route.name === 'instellingen-traject' || isStructureCheck.value,
);
const instellingenTab = computed(
  () => (isStructureCheck.value ? 'details' : singleParam(route.params.tab) || null),
);

// True on the library routes proper (/trajecten/{ref} and /corpus/…) - i.e.
// none of the sibling non-corpus modes that LibraryView also hosts. Kept as one
// computed so the "no usable content" states below (initial-loading,
// empty-library and, crucially, the index-error takeover) can't drift apart:
// a failed corpus index must only take over the library itself, never /taken,
// /instellingen or /werkdocumenten, which don't read the wettenindex at all.
const isLibraryMode = computed(
  () => !isWerkdocMode.value && !isInstellingenMode.value && !isTakenMode.value,
);
function goToInstellingen(tab?: string) {
  if (!activeTrajectRef.value) return;
  router.push({ name: 'instellingen-traject', params: { trajectRef: activeTrajectRef.value, tab } });
}
// Sluiten vervangt het adres in plaats van er een stap aan toe te voegen: de
// knop pushte al, dus Terug hoort de sheet te sluiten en niet opnieuw te openen.
function closeStructureCheck() {
  if (!activeTrajectRef.value) return;
  router.replace({
    name: 'instellingen-traject',
    params: { trajectRef: activeTrajectRef.value, tab: 'details' },
  });
}

// Deleting or leaving the traject drops your access - go to the public Home
// (Corpus juris) and refresh the traject list.
function onTrajectGone() {
  refreshTrajects();
  router.push({ name: 'home' });
}

// Mirror the open document OR the conversion job being viewed into the URL
// (refresh / bookmark / back), so a converting/failed werkdocument has its own
// address and survives a refresh. Guard the redundant replace the initial open
// would trigger (URL already names it). Only the PATH is normalized: de query
// rijdt mee, anders zou deze mirror een binnenkomende `?task=<id>`
// (document-review-taak) direct weer strippen voordat de review-activatie hem
// heeft kunnen lezen.
watch(docSelectedPath, (p) => {
  if (!isWerkdocMode.value) return;
  const target = {
    name: 'werkdocumenten-traject',
    params: { trajectRef: activeTrajectRef.value, docPath: p || '' },
    query: route.query,
  };
  if (router.resolve(target).href !== route.fullPath) {
    router.replace(target).catch(() => {});
  }
});

// Unsaved-changes guard for in-view document navigation (pick another document,
// "nieuw", back). Mirrors the old WerkdocumentenView.
const docNavGuardEl = ref<NLDDModalDialog | null>(null);
const docEditorEl = ref<InstanceType<typeof DocumentEditor> | null>(null);
// One guard, two triggers, one modal (blijven / opslaan / negeren): in-view
// actions (pick another document, "nieuw", back) queue a `run` callback;
// route-level leaves (pick a law, switch tab/traject, browser back) queue a
// `resolve` for the paused navigation.
let pendingLeave: PendingLeave | null = null; // { type: 'inview', run } | { type: 'route', resolve }
function guardedDocNavigate(run: () => void) {
  if (hasOpenDoc.value && docHasChanges.value) {
    pendingLeave = { type: 'inview', run };
    docNavGuardEl.value?.show?.();
  } else {
    run();
  }
}
// Route guard: true = proceed now, Promise<boolean> = ask first (the modal
// resolves it). Lets the open document's own URL sync (same doc) through.
function guardDirtyDoc(to: RouteLocationNormalized): true | Promise<boolean> {
  // Guard ONLY when a werkdocument is actually open in werkdoc mode AND dirty -
  // i.e. exactly "an open, edited document, navigating away". Never on the
  // document list, never in corpus mode, never on a stale in-memory doc (the
  // manager can keep a left-open doc's state without it being on screen).
  if (!isWerkdocMode.value || !hasOpenDoc.value || !docHasChanges.value) return true;
  if (to.name === 'werkdocumenten-traject'
      && String(to.params.docPath || '') === (openDocPath.value || '')) {
    return true;
  }
  return new Promise<boolean>((resolve) => {
    pendingLeave = { type: 'route', resolve };
    docNavGuardEl.value?.show?.();
  });
}
function resolveDocGuard(proceed: boolean) {
  const p = pendingLeave;
  pendingLeave = null;
  docNavGuardEl.value?.hide?.();
  if (!p) return;
  if (p.type === 'route') p.resolve(proceed);
  else if (proceed) p.run();
}
function cancelDocLeave() { resolveDocGuard(false); }
function confirmDocLeave() {
  // "Negeer wijzigingen en sluit" = truly discard: drop the local draft and
  // revert the body, so reopening the document doesn't resurrect the changes.
  docsMgr.dropDraft();
  resolveDocGuard(true);
}
async function saveDocAndLeave() {
  const ok = await docEditorEl.value?.saveDocument();
  if (!ok) return; // save failed - stay open, DocumentEditor shows the error
  resolveDocGuard(true);
}
function onDocSelect(path: string | null) {
  // A conversion job (running or failed) has no .md to open: show its state in
  // the main pane instead of fetching (which would 404). The conversion watcher
  // opens the real document once a running job finishes.
  if (conversionJobs.value.some((j) => j.target_path === path)) {
    if (viewingJobPath.value === path) return;
    guardedDocNavigate(() => { closeDoc(); viewingJobPath.value = path; });
    return;
  }
  if (path === openDocPath.value) return;
  // A null path is a job row's (DocumentList emits a job's target_path), and
  // took the job branch above; a document row always carries a path.
  guardedDocNavigate(() => { viewingJobPath.value = null; openDoc(path as string); });
}
function onDocNew() {
  guardedDocNavigate(() => { viewingJobPath.value = null; startNewDoc(); });
}
// A fresh upload arrives as a conversion job, not a document - its .md only
// exists once the conversion finishes. Select it anyway, so the main pane shows
// the upload the user just made (converting, then the document itself via the
// jobs watcher, or the failure) instead of leaving them on whatever was open.
// `targetPath` comes from the upload response; only it knows where the
// conversion will land. Same navigation as clicking the row, so same guard.
function showUploadedJob(path: string) {
  guardedDocNavigate(() => { closeDoc(); viewingJobPath.value = path; });
}
// Cancel the conversion the user is currently viewing (from its loading view).
// Clear viewingJobPath first so the conversion watcher doesn't mistake the
// cancelled (vanished) job for a job that failed - it leaves the list either
// way, and without its .md the watcher would otherwise report a failure the
// user caused on purpose.
async function onCancelViewingJob() {
  const p = viewingJobPath.value;
  if (!p) return;
  const job = conversionJobs.value.find((j) => j.target_path === p);
  viewingJobPath.value = null;
  if (!job) return;
  const res = await cancelConversionJob(job.id);
  if (!res?.ok) jobCancelError.value = res?.error || 'Annuleren mislukt.';
}
// Retry a failed conversion the user is viewing: discard the failed attempt and
// reopen the upload picker so they can pick the file again. A cancel that fails
// stops the retry: the old attempt still holds its name (the upload derives a
// collision-free one against reserved paths), so carrying on would quietly file
// the retry under a different name next to the attempt it was meant to replace.
async function onRetryViewingJob() {
  const job = conversionJobs.value.find((j) => j.target_path === viewingJobPath.value);
  viewingJobPath.value = null;
  if (job) {
    const res = await cancelConversionJob(job.id);
    if (!res?.ok) {
      jobCancelError.value = res?.error || 'Annuleren mislukt.';
      return;
    }
  }
  onDocUpload();
}
function onDocBack() {
  // closeDoc nult currentPath; de docSelectedPath-mirror (zie boven) vervangt de
  // URL dan naar de kale lijst. Geen expliciete navigatie nodig - dat zou de
  // mirror alleen dubbelen.
  guardedDocNavigate(() => { viewingJobPath.value = null; closeDoc(); });
}

// --- Review-modus (job_review-taak, payload.kind === 'document') --------
// `?task=<id>` on the werkdocumenten route:
// show a document-conversion job_review task's proposed markdown as an
// unsaved edit on the addressed document, the same way EditorView seeds a
// law-review proposal into the article panes. Mirrors how
// useProposalReview seeds a law proposal; see the comment on useDocumentTaskReview.ts for
// why the fetch/resolve logic lives in the composable while the seeding
// (this component's job, since it owns `docsMgr`) lives here.
const {
  reviewTask: docReviewTask,
  proposedContent: docReviewProposedContent,
  loadError: docReviewLoadError,
  loadReview: loadDocReview,
  approveAfterSave: docReviewApproveAfterSave,
  reject: docReviewRejectInternal,
} = useDocumentTaskReview();
const docReviewActive = computed(() => !!docReviewTask.value);
// Guards against re-firing loadDocReview for a task id already attempted -
// approve/reject null out `docReviewTask`, which would otherwise look
// indistinguishable from "not loaded yet" and re-trigger against the task
// we just resolved.
let docReviewAttemptedForTaskId: string | null = null;

const docReviewTaskIdParam = computed(() =>
  isWerkdocMode.value && typeof route.query.task === 'string' ? route.query.task : null,
);

// Het geadresseerde werkdocument bestaat niet: openDoc's 404-tak liet een
// 'not-found' docError achter (useTrajectDocuments.js). Toon dan een eigen
// centrale melding i.p.v. de kale editor-body. Niet tijdens een review: een
// review wijst normaal naar een nog-niet-bestaand document, en dan is de
// 'not-found' juist het startpunt voor het voorstel (zie de watcher hierboven,
// die 'm wist zodra er een voorstel is). Zolang er nog een ?task= loopt, laten
// we de review-flow het scherm bezitten - mislukt die, dan haalt hij ?task=
// eruit en valt het alsnog hier naartoe.
const docNotFoundActive = computed(() =>
  isWerkdocMode.value
  && docsMgr.docError.value?.kind === 'not-found'
  && !docReviewActive.value
  && !docReviewTaskIdParam.value,
);

// Fires once the addressed document has finished its (possibly 404) open -
// `openDoc(docPath)` (route-driven, see the initial-load/onBeforeRouteUpdate
// wiring below) already sets `currentPath`/`docError` before this can act,
// so this only has to wait for the per-document `docLoading` to clear (not
// `docsLoading`, which tracks the sidebar's document *list* fetch).
watch(
  [docsMgr.docLoading, openDocPath, docReviewTaskIdParam],
  ([isDocLoading, docPath, taskId]) => {
    if (isDocLoading || !docPath || !taskId) return;
    if (docReviewAttemptedForTaskId === taskId) return;
    docReviewAttemptedForTaskId = taskId;
    loadDocReview(taskId).then(() => {
      if (!docReviewProposedContent.value) {
        // Geen voorstel om te seeden. Alleen als de load écht faalde (de
        // composable laat `reviewTask` dan leeg) halen we ?task= uit de URL en
        // laten we de natuurlijke document-staat het overnemen - voor het
        // normaal niet-bestaande doeldocument is dat de 404-melding, geen
        // sticky foutbanner die daarna elk document vervuilt.
        if (!docReviewTask.value) {
          docReviewLoadError.value = null;
          clearDocReviewQuery();
        }
        return;
      }
      // Stale-callback guard: `docPath`/`activeTrajectRef` may have moved on
      // (another document opened, or the traject switched) while the fetch
      // was in flight. Re-check against the task's own payload - a mismatch
      // means this response no longer addresses what's on screen, so leave
      // both the body and any docError alone rather than seeding the wrong
      // document (or wiping a real 'not-found'/'load-error' for it).
      const payload = docReviewTask.value?.payload;
      if (
        payload?.target_path !== openDocPath.value ||
        !sameTraject(payload?.traject_ref, activeTrajectRef.value)
      ) {
        return;
      }
      // The target document doesn't exist yet on the branch (the usual
      // case - a conversion is never pushed) - openDoc's 404 branch left a
      // 'not-found' docError blocking the editor body (see
      // useTrajectDocuments.js); clear it so the proposal renders as a
      // brand-new document instead of a blocking "Document niet gevonden".
      // When the document DOES already exist, docError is left as-is
      // (openDoc already loaded the real savedBody/etag) and the proposal
      // simply overwrites currentBody as a draft-seed, so the existing
      // conflict mechanism (currentEtag as If-Match on save) keeps working.
      if (docsMgr.docError.value?.kind === 'not-found') {
        docsMgr.docError.value = null;
      }
      docsMgr.currentBody.value = docReviewProposedContent.value;
    });
  },
  { immediate: true },
);

// Drop `?task=` from the URL once the review is resolved (approved or
// rejected) so a refresh/back-navigation doesn't re-open review mode. Guarded
// on still being on the werkdocumenten route with a `?task=` query: a
// save-and-leave (saveDocAndLeave below) already lets the user's chosen
// navigation through before this resolves (`onDocSaved` awaits the task
// resolve, which finishes after `resolveDocGuard` has moved the route/doc
// on) - without the guard this `replace` would stomp that navigation and
// drag the user back to the just-approved document.
function clearDocReviewQuery() {
  if (route.name !== 'werkdocumenten-traject' || typeof route.query.task !== 'string') return;
  router.replace({
    name: 'werkdocumenten-traject',
    params: { trajectRef: activeTrajectRef.value, docPath: openDocPath.value || '' },
  });
}

// "Verwerpen" in the review banner: resolve the task as rejected and
// re-fetch the document's real server state (whichever it is - still
// nonexistent, or its unmodified saved body) so the seeded proposal is
// thrown away, mirroring EditorView's `discardArticle()` on reject. Wrapped
// in try/catch (EditorView's law-review reject doesn't need this - it has no
// resolve-failure path exercised in practice - but this one does): a failed
// resolve must NOT be treated as a successful reject, so the seeded proposal
// stays in place and `openDoc`/`clearDocReviewQuery` are skipped entirely -
// otherwise the banner would disappear while the task is still open,
// leaving the user with no way back to it.
async function rejectDocReview() {
  const path = docReviewTask.value?.payload?.target_path;
  // Clear a prior failure so a retry (or a later success) drops the stale
  // critical banner instead of leaving it up after the reject succeeds.
  docReviewLoadError.value = null;
  try {
    await docReviewRejectInternal();
  } catch (e) {
    console.warn('Verwerpen van documentvoorstel mislukt:', e);
    docReviewLoadError.value = 'Verwerpen van het voorstel is mislukt. Probeer het opnieuw.';
    return;
  }
  // Drop the seeded proposal's draft (localStorage + in-memory body) BEFORE
  // re-opening: `openDoc` re-reads the server state, but the debounced draft
  // persistence in useTrajectDocuments already wrote the seeded proposal to
  // localStorage by the time the user clicks Verwerpen - without this,
  // reopening the (still-nonexistent, for the common case) document would
  // resurrect the rejected proposal as a 'draft-present' notice, and a
  // rejected proposal for a document that never existed would leave an
  // orphan draft behind indefinitely.
  docsMgr.dropDraft();
  if (path) await openDoc(path);
  clearDocReviewQuery();
}

// A successful save of the exact document under review IS the approval
// (spec: save first, then resolve) - hooked onto DocumentEditor's 'saved'
// event, its existing save-success point, rather than duplicating the save
// path. `savedPath` is the path DocumentEditor actually just saved (see its
// `emit('saved', savedPath)` call sites) - falls back to `openDocPath.value`
// for safety, though every emitter passes it explicitly. Also gates on the
// traject: `docReviewTask` is a task fetched for a specific traject_ref, so
// a traject switch that happens to land on a document with the same path
// must not resolve a review that belongs to the other traject. Wrapped in
// try/catch: a failed resolve leaves the task open (by design - the assignee
// still has to act on it) without crashing the save flow, which already
// succeeded on the server.
async function onDocSaved(savedPath?: string | null) {
  if (!docReviewActive.value) return;
  const path = savedPath ?? openDocPath.value;
  const payload = docReviewTask.value?.payload;
  if (payload?.target_path !== path || !sameTraject(payload?.traject_ref, activeTrajectRef.value))
    return;
  try {
    await docReviewApproveAfterSave();
  } catch (e) {
    console.warn('Goedkeuren van documentvoorstel mislukt:', e);
    return;
  }
  // A successful approval clears any stale reject-failure banner too.
  docReviewLoadError.value = null;
  clearDocReviewQuery();
}

const docReviewBannerVariant = computed(() => (docReviewLoadError.value ? 'critical' : 'neutral'));
// Hoe het voorstel tot stand kwam. Dit is nadrukkelijk iets anders dan het
// vinkje bij de upload: dat zei wat mócht, dit zegt wat er is gebeurd - alleen
// de pipeline weet dat (een .docx die pandoc niet aankon kan alsnog via het
// taalmodel zijn gegaan). Een oudere taak draagt het veld niet; dan zwijgen we
// erover in plaats van iets te beweren.
const DOC_CONVERSION_ORIGIN: Record<string, string> = {
  llm: 'Omgezet met AI.',
  pandoc: 'Omgezet met pandoc, zonder AI.',
  pdftotext: 'Omgezet met pdftotext, zonder AI.',
};
const docReviewBannerSupportingText = computed(() => {
  if (docReviewLoadError.value) return docReviewLoadError.value;
  // `converted_with` is a document-conversion field the shared payload type does not list.
  const convertedWith = (docReviewTask.value?.payload as { converted_with?: string | null } | null | undefined)
    ?.converted_with;
  const origin = convertedWith ? DOC_CONVERSION_ORIGIN[convertedWith] : undefined;
  const action = 'Opslaan keurt het voorstel goed, Verwerpen wijst af.';
  return origin ? `${origin} ${action}` : action;
});

// Keep the user's traject scope across in-app navigations. A traject with a law
// stays on `library-traject`, a traject without one on `traject-home`; publicly,
// a law drills into `corpus-juris`, otherwise the bare `home`. See homeTarget.
function libraryRouteFor(params: { lawId?: string | null; articleNumber?: string } = {}) {
  return homeTarget({
    trajectRef: activeTrajectRef.value || undefined,
    lawId: params.lawId,
    articleNumber: params.articleNumber,
  });
}
function editorRouteFor(lawIdVal: string | null, articleNumber: string | null | undefined) {
  // Without an active traject the editor isn't reachable directly - the
  // editor requires a traject. Send the user to the chooser, carrying the
  // law as query so it opens right after a traject is picked.
  return activeTrajectRef.value
    ? { name: 'editor-traject', params: { trajectRef: activeTrajectRef.value, lawId: lawIdVal, articleNumber } }
    : { name: 'editor', query: { law: lawIdVal || undefined, article: articleNumber || undefined } };
}

const laws = ref<CorpusLaw[]>([]);
const favorites = ref<Set<string> | null>(null);
// Law ids edited in the active traject (branch-vs-base diff). `null` until
// loaded, when no traject is active, or when the fetch failed; a Set once the
// endpoint resolves.
const changedLawIds = ref<Set<string> | null>(null);
// Law ids the traject's members picked to work on, with the same `null`.
const pickedLawIds = ref<Set<string> | null>(null);
// De sectie "In dit traject" toont de lijst die de leden samen bijhouden plus
// wat de trajectbranch tegenover zijn base veranderde. Een gekozen regelwerk
// blijft staan als zijn wijzigingen ongedaan zijn; een gewijzigd regelwerk
// staat er ook zonder dat iemand het koos. Wat de branch van zijn base erfde
// staat er niet in: een traject op het centrale corpus zou anders elk
// regelwerk tonen.
const trajectLawIds = computed(
  () => new Set([...(pickedLawIds.value ?? []), ...(changedLawIds.value ?? [])]),
);

// Boven TRAJECT_LAWS_COLLAPSED wordt het een muur tekst, dus dan de eerste
// twintig met een uitklapknop.
const TRAJECT_LAWS_COLLAPSED = 20;
// Up to this many articles the article list renders every row; above it only
// the rows in view (see useVirtualRows). Most regelwerken stay well under it.
const ARTICLE_LIST_FULL_UP_TO = 200;
// Staat de lijst uitgeklapt? Per traject, dus gereset bij een wissel.
const trajectLawsExpanded = ref(false);
// Alfabetisch op weergavenaam. De backend ordent op law_id, en dat is een
// andere string dan wat de gebruiker leest.
const trajectSectionLaws = computed(() => {
  const ids = trajectLawIds.value;
  if (!activeTrajectRef.value || !ids.size) return [];
  return laws.value
    .filter(law => ids.has(law.law_id))
    .sort((a, b) => displayName(a).localeCompare(displayName(b), 'nl'));
});
// Quick search within "In dit traject". Offered from the same count at which
// the section folds: below it the whole list is in view and there is nothing
// to search for.
const trajectLawFilter = ref('');
const trajectFilterShown = computed(
  () => !!activeTrajectRef.value && trajectSectionLaws.value.length > TRAJECT_LAWS_COLLAPSED,
);
const trajectFilterTerm = computed(() =>
  trajectFilterShown.value ? trajectLawFilter.value.trim().toLocaleLowerCase('nl') : '',
);
// A term typed while the field was there must not come back to filter the
// list unseen once the section grows past the threshold again.
watch(trajectFilterShown, (shown) => {
  if (!shown) trajectLawFilter.value = '';
});
function matchesTrajectFilter(law: CorpusLaw, term: string) {
  return displayName(law).toLocaleLowerCase('nl').includes(term) || law.law_id.toLowerCase().includes(term);
}
/** "1 regelwerk" / "3 regelwerken": what the quick search left. */
function lawCountText(count: number) {
  return count === 1 ? '1 regelwerk' : `${count} regelwerken`;
}
const loading = ref(true);
// Whatever the failed index load threw (an ApiError, or a network error).
const indexError = ref<unknown>(null);
// Whether the latest loadIndex is still running; unlike `loading`, also on a
// load after the first.
const indexPending = ref(false);
const searchPopoverRef = ref<InstanceType<typeof SearchPopover> | null>(null);
// The toolbar search control lives in the AppShell; register our popover so
// the shell's search button/field opens it.
registerSearchPopover(searchPopoverRef);

const selectedLawId = ref<string | null>(null);

// The selected regelwerk's scenario files, in a traject: each opens in its own
// editor tab. Without a traject there is nothing to edit them in.
const featureFlags = useFeatureFlagsStore();
const scenariosShown = computed(() => !!activeTrajectRef.value && featureFlags.isEnabled('panel.scenario_form'));
const { scenarios: scenarioFiles } = useScenarios(
  computed(() => (scenariosShown.value ? selectedLawId.value : null)),
  activeTrajectRef,
);
function openScenarioFile(filename: string) {
  if (!activeTrajectRef.value || !selectedLawId.value) return;
  router.push({
    name: 'editor-scenario-traject',
    params: { trajectRef: activeTrajectRef.value, lawId: selectedLawId.value, filename },
  });
}
// Which sidebar section the law was opened from, so only that instance is
// highlighted (a law can sit in both Favorieten and Recent bekeken). Cleared on
// non-sidebar selects (search / deep-link); highlightSection then falls back to
// the law's first occurrence.
const selectedSection = ref<string | null>(null);
const selectedLaw = shallowRef<LibraryLawDocument | null>(null);
// The law's YAML as the server sent it, for the YAML entry; cleared with the
// parsed law.
const selectedLawText = shallowRef('');
watch(selectedLaw, (law) => {
  if (!law) selectedLawText.value = '';
});
const selectedLawLoading = ref(false);
const lawError = ref<RequestError | null>(null);

const selectedArticleNumber = ref<string | null>(null);

// De verrijk-/beoordeel-staat van de geselecteerde wet, gedeeld met EditorView:
// wat de lege Machine-/YAML-pane meldt en waar zijn knoppen heen gaan. Hier en
// niet bovenaan het bestand: de composable legt meteen een watch op zijn bron,
// dus selectedLawId/selectedArticleNumber moeten al bestaan - eerder aanroepen
// gooit een ReferenceError in setup en dan rendert de hele view niets.
const {
  isEnriching,
  reviewReady,
  reviewArticleForPane,
  openReviewForLaw,
  openTasksForLaw,
  requestEnrich,
  loadReaders,
  refreshTasks,
} = useEnrichState({
  trajectRef: activeTrajectRef,
  lawId: selectedLawId,
  articleNumber: selectedArticleNumber,
});

// Recently-viewed laws (most-recent-first), persisted across sessions. Stored
// as { law_id, name } so a law that fails to load in the active traject - and
// therefore never enters the corpus index - still stays reachable + labelled.
//
// One list per traject, plus one for the global corpus. Two trajects hold
// different laws, so a law you opened in the one has no business turning up
// under "Recent bekeken" in the other - it would point at something that
// corpus may not even have.
const RECENT_LAWS_KEY = 'regelrecht-recent-laws';
const MAX_RECENT_LAWS = 12;
function recentLawsKey(trajectRef: string | null | undefined) {
  return `${RECENT_LAWS_KEY}:${trajectRef || 'corpus'}`;
}
function loadRecentLaws(trajectRef: string | null | undefined): RecentLaw[] {
  try {
    const raw = JSON.parse(localStorage.getItem(recentLawsKey(trajectRef)) || '[]');
    return Array.isArray(raw) ? raw.filter(r => r && r.law_id) : [];
  } catch {
    return [];
  }
}
// The list from before this was scoped mixed every traject together, so there
// is nothing to migrate it into. Drop it instead of leaving it behind forever.
try { localStorage.removeItem(RECENT_LAWS_KEY); } catch { /* ignore */ }
const recentLaws = ref(loadRecentLaws(activeTrajectRef.value));
// Switching traject keeps this view mounted (same route, other param), so the
// list has to follow the switch itself; there is no remount to reload it.
watch(activeTrajectRef, (trajectRef) => {
  recentLaws.value = loadRecentLaws(trajectRef);
});
// Whether "Recent bekeken" also lists what "In dit traject" already shows.
// Off by default: in a small traject the repeat only adds noise. In a large
// one, someone working on a handful of its regelwerken wants those few at
// hand, and turns it on. A preference of the person, so one value for every
// traject, kept in this browser.
const RECENT_INCLUDES_TRAJECT_KEY = 'regelrecht-recent-includes-traject';
function loadRecentIncludesTraject(): boolean {
  try { return localStorage.getItem(RECENT_INCLUDES_TRAJECT_KEY) === 'true'; } catch { return false; }
}
const recentIncludesTraject = ref(loadRecentIncludesTraject());
function toggleRecentIncludesTraject() {
  recentIncludesTraject.value = !recentIncludesTraject.value;
  try {
    localStorage.setItem(RECENT_INCLUDES_TRAJECT_KEY, String(recentIncludesTraject.value));
  } catch { /* storage unavailable - the choice holds for this visit */ }
}
function recordRecentLaw(lawId: string, name: string | null | undefined) {
  if (!lawId) return;
  const entry = { law_id: lawId, name: name || humanizeLawId(lawId) };
  saveRecentLaws([entry, ...recentLaws.value.filter(r => r.law_id !== lawId)].slice(0, MAX_RECENT_LAWS));
}
function forgetRecentLaw(lawId: string) {
  saveRecentLaws(recentLaws.value.filter(r => r.law_id !== lawId));
}
function saveRecentLaws(recent: RecentLaw[]) {
  recentLaws.value = recent;
  try {
    localStorage.setItem(recentLawsKey(activeTrajectRef.value), JSON.stringify(recentLaws.value));
  } catch { /* storage unavailable - keep the in-memory list */ }
}
// Detail view (tekst/machine/yaml) is reflected in the URL hash so the
// state is bookmarkable and shareable. English keys in the hash because
// they're stable identifiers, not labels.
const VIEW_TO_HASH: Record<string, string> = { tekst: '#text', machine: '#machine', yaml: '#yaml' };
const HASH_TO_VIEW: Record<string, string> = { '#text': 'tekst', '#machine': 'machine', '#yaml': 'yaml' };

// The detail views in tab order: the tab bar and its overflow alternative are
// both rendered from this list.
const DETAIL_VIEWS = [
  { key: 'tekst', label: 'Tekst' },
  { key: 'machine', label: 'Machine' },
  { key: 'yaml', label: 'YAML' },
];

const detailView = computed<string>({
  get() {
    return HASH_TO_VIEW[route.hash] ?? 'tekst';
  },
  set(value: string) {
    // Reject anything we don't recognise rather than silently stripping
    // the hash - every call site today hard-codes a literal, so an
    // unknown value is a programmer error. Warn in dev so a future
    // contributor adding a tab without updating VIEW_TO_HASH catches
    // it immediately; production silently no-ops to avoid console noise.
    const hash = VIEW_TO_HASH[value];
    if (!hash) {
      if (import.meta.env.DEV) {
        console.warn(`[detailView] ignoring unknown value: ${value}`);
      }
      return;
    }
    if (hash !== route.hash) {
      router.replace({ path: route.path, query: route.query, hash });
    }
  },
});
// nldd-tab-bar fires `tab-change` on BOTH pointer click and arrow-key
// activation (content-switching tabs auto-activate on arrow - the ARIA
// pattern). Driving detailView from this single event keeps the keyboard, the
// selected tab, and the visible panel in lockstep; a per-item @click never
// fired on arrow, which is why the highlight moved but the view lagged.
// `:selected` stays the controlled-in binding so a hash-driven detailView
// change (e.g. a deep link to #yaml) still reflects on the tabs.
function onDetailTabChange(e: CustomEvent<{ item?: NLDDTabBarItem } | null>) {
  const view = e.detail?.item?.dataset?.view;
  if (view) detailView.value = view;
}

// --- Machine views in Corpus juris ------------------------------------------
// Corpus juris shows a law's machine and YAML views only when its current
// version is enriched, with a label that says it is an example and not
// established; a text-only law shows its text, and says so when another
// version does have a machine version. The list entry carries both facts
// (`enriched`, `enriched_version`), so fetch it for the open law. A traject is
// a place of work: there every law keeps all three views, as before. The
// entry is fetched there too, for the GitHub link on Algemeen (`source_url`).
const lawEntry = shallowRef<CorpusLaw | null>(null);
const claimLawEntry = useLatest();
/** Whether the corpus answered; without an entry the law is then nowhere. */
async function refreshLawEntry() {
  const isCurrent = claimLawEntry();
  const lawId = selectedLawId.value;
  lawEntry.value = null;
  if (!lawId) return false;
  try {
    const { laws: list } = await corpus.searchLaws({ ids: [lawId] });
    if (isCurrent()) lawEntry.value = list.find((l) => l.law_id === lawId) ?? null;
    return true;
  } catch {
    // Unknown, so treat it as text only: the safe side for a public page.
    return false;
  }
}
// The traject is a trigger only: the corpus reader reads the active one.
watch([selectedLawId, activeTrajectRef], () => refreshLawEntry(), { immediate: true });
// A failed "Toevoegen aan traject" is about the rulework it was tried on.
watch([selectedLawId, activeTrajectRef], () => clearPromoteError());
// A copy from the central corpus or a fetched text counts as changed too,
// because its files are new on the branch. As long as nobody worked on it, it
// can go again.
const openLawIsRemovable = ref(false);
const claimRemovable = useLatest();
watch([selectedLawId, activeTrajectRef, changedLawIds], async ([lawId, trajectRef, changed]) => {
  const isCurrent = claimRemovable();
  openLawIsRemovable.value = false;
  if (!lawId || !trajectRef || !changed?.has(lawId)) return;
  try {
    const { removable } = await apiFetchJson<{ removable: boolean }>(lawRemovableUrl(trajectRef, lawId));
    if (isCurrent()) openLawIsRemovable.value = removable;
  } catch {
    // Unknown, so not offered.
  }
});
const showMachineViews = computed(() => !!activeTrajectRef.value || !!lawEntry.value?.enriched);
// The view to render: a deep link to #machine on a text-only law shows the text.
const shownDetailView = computed(() => (showMachineViews.value ? detailView.value : 'tekst'));
const exampleSupportingText = computed(() => {
  const source = lawEntry.value?.source_name;
  return `De machineversie${source ? ` komt uit ${source} en` : ''} laat zien hoe dit regelwerk uitgevoerd kan worden. Ze is niet vastgesteld: de wettekst blijft leidend.`;
});
const otherEnrichedVersion = computed(() =>
  !activeTrajectRef.value && lawEntry.value && !lawEntry.value.enriched
    ? formatLawDate(lawEntry.value.enriched_version ?? null)
    : null,
);

const activeAction = ref<ExecutionAction | null>(null);

// Curated sidebar sections (in render order). Each entry is
// `{ key, title, laws }`; a section with nothing to list is either left out
// or marked `empty` with the text to show instead.
//
//   - "Favorieten": the user's personal favorites.
//   - "In dit traject" (in a traject only): the picked and the changed
//     regelwerken, see `trajectLawIds`.
//   - "Recent bekeken": the view history.
//
// There is deliberately NO full-corpus fallback: the central corpus is the
// full BWB corpus (thousands of laws), so dumping it into the sidebar isn't
// useful and is exactly the "huge pile" we don't want loaded here. When
// nothing is curated yet, the template shows a search CTA instead - full
// browse lives in the search popover.
const sidebarSections = computed(() => {
  const list = laws.value;
  const sections: SidebarSection[] = [];

  // Favorieten eerst. Het is jouw bewuste selectie, en sinds die per traject
  // wordt bewaard hoort hij net zo bij deze plek als de sectie eronder.
  const favs = favorites.value;
  if (favs) {
    const favList = list.filter(law => favs.has(law.law_id));
    if (favList.length > 0) {
      sections.push({ key: 'favorites', title: 'Favorieten', laws: favList });
    }
  }

  // "In dit traject" staat er ook als hij leeg is: de kop hoort bij de plek en
  // eronder staat dan wat je moet doen om hem te vullen. Als sectie in de lijst
  // en niet als los blok, zodat de volgorde op één plek geregeld is.
  if (activeTrajectRef.value) {
    const all = trajectSectionLaws.value;
    const term = trajectFilterTerm.value;
    if (term) {
      // The quick search looks through the whole list, also the part folded
      // away, and stays in place when nothing matches: the field is the way
      // back to the rows.
      const matches = all.filter(law => matchesTrajectFilter(law, term));
      sections.push({ key: 'traject', title: 'In dit traject', laws: matches, filtered: true });
    } else if (all.length > 0) {
      const shown = trajectLawsExpanded.value ? all : all.slice(0, TRAJECT_LAWS_COLLAPSED);
      sections.push({ key: 'traject', title: 'In dit traject', laws: shown });
    } else if (!loading.value && changedLawIds.value && pickedLawIds.value) {
      // Alleen als de diff en de lijst allebei echt zijn opgehaald. De
      // ophaalfuncties slikken elke fout en geven dan `null`, en dat is iets
      // anders dan een lege set: bij een 500 of een netwerkfout zou de lege
      // staat een uitspraak doen die de backend juist niet kon doen. Dan valt
      // de sectie weg.
      sections.push({
        key: 'traject',
        title: 'In dit traject',
        laws: [],
        empty: true,
        emptyText: 'Nog geen regelwerken in dit traject.',
      });
    }
  }

  // "Recent bekeken" sits below the curated groups and shows the view
  // history, minus what "In dit traject" already lists: those laws have a
  // fixed place one section up, and repeating them here made this list
  // reshuffle on every click there. They stay in the stored history, so a law
  // that leaves the section is back here, and the section's menu can
  // turn the repeat back on (`recentIncludesTraject`). A favorite does stay in both
  // sections (favoriting a law must not remove it from recent). Each id
  // resolves to its richer index entry when available, otherwise to the stored
  // { law_id, name } (e.g. a law not present in the active traject).
  const inTraject = new Set(trajectSectionLaws.value.map(law => law.law_id));
  const recent = recentLaws.value
    .filter(r => recentIncludesTraject.value || !inTraject.has(r.law_id))
    .map(r => indexedLaw(r.law_id) || r);
  if (recent.length > 0) {
    sections.push({ key: 'recent', title: 'Recent bekeken', laws: recent });
  } else if (recentLaws.value.length > 0) {
    // Everything viewed is in the traject. The section stays, so the menu
    // that brings those regelwerken back is still there.
    sections.push({
      key: 'recent',
      title: 'Recent bekeken',
      laws: [],
      empty: true,
      emptyText: 'Alles wat je recent bekeek staat onder "In dit traject".',
    });
  }


  return sections;
});

// Whether regelwerken still apply: asked for the rows in view under "In dit
// traject", and again for the one that is opened.
const trajectValidity = useTrajectValidity(
  activeTrajectRef,
  computed(() => sidebarSections.value.find(section => section.key === 'traject')?.laws.map(law => law.law_id) ?? []),
  corpus,
);
watch(selectedLaw, (law) => {
  if (law?.$id) trajectValidity.check(law.$id, () => lawValidity(law));
});
const validityNotices = computed(
  () => new Map(Object.entries(trajectValidity.answers.value).flatMap(([lawId, validity]) => {
    const notice = validityNotice(validity);
    return notice ? [[lawId, notice] as const] : [];
  })),
);
function listNotice(lawId: string, sectionKey: string) {
  const notice = sectionKey === 'traject' ? validityNotices.value.get(lawId) : undefined;
  return notice?.inList ? notice : undefined;
}
const openLawNotice = computed(
  () => (selectedLawId.value ? validityNotices.value.get(selectedLawId.value) : undefined),
);

// A law opened from elsewhere (search, deep link) can sit past the collapsed
// slice, leaving the selection with no visible anchor anywhere in the menu.
// Unfold only then: `highlightSection` reads the sections as they are shown,
// so a law that is also starred or recently viewed is already highlighted in
// one of those - expanding the whole list for it would be exactly the wall of
// text the collapsing exists to prevent.
// The quick search is a source too: a law picked from its matches is in view
// until the field is emptied, and may then sit past the slice.
watch([selectedLawId, trajectSectionLaws, trajectFilterTerm], ([lawId, all]) => {
  if (!lawId || trajectLawsExpanded.value || !all) return;
  // Reading a computed inside a watcher with explicit sources adds no
  // dependency, so this cannot feed back into the watcher.
  if (highlightSection.value) return;
  if (all.findIndex(law => law.law_id === lawId) >= TRAJECT_LAWS_COLLAPSED) {
    trajectLawsExpanded.value = true;
  }
});

// Label of the collapse toggle under "In dit traject", or `null` when the list
// fits and there is nothing to fold. Counts the laws the section actually
// holds, so the button promises exactly what clicking it reveals.
const trajectExpanderText = computed(() => {
  const total = trajectSectionLaws.value.length;
  if (!activeTrajectRef.value || total <= TRAJECT_LAWS_COLLAPSED) return null;
  // While the quick search is in use the list shows its matches, and folding
  // has nothing to say about those.
  if (trajectFilterTerm.value) return null;
  return trajectLawsExpanded.value ? 'Toon minder' : `Toon alle ${total}`;
});

// "No usable content" states, shown full-page (like EditorView's no-content
// states) instead of inside the split-view, so the error/CTA spans the full
// width rather than the narrow sidebar. isInitialLoading covers the first load
// before anything resolves; indexError is handled at the same top level. Also
// a later load that waits for the corpus, such as after leaving a traject,
// which can take a minute. Not any read that waits: a search from the empty
// library says so in its own popover.
const isInitialLoading = computed(
  () => (loading.value || (indexPending.value && corpus.loading)) && !selectedLawId.value
    && sidebarSections.value.length === 0 && isLibraryMode.value,
);

// De paginabrede lege staat vervangt de split-view, dus hij mag alleen aan als
// er echt niets te tonen is. In een traject is dat nooit zo: Instellingen,
// Werkdocumenten en Taken staan altijd in het menu, los van welke wetten er
// zijn. Zonder deze uitzondering krijgt een traject waarin nog niets is
// bewerkt een lege pagina in plaats van zijn eigen menu.
const isEmptyLibrary = computed(
  () => !isInitialLoading.value && !loading.value && !indexError.value && !selectedLawId.value && sidebarSections.value.length === 0 && !activeTrajectRef.value && isLibraryMode.value,
);


// Longest backend explanation we'll surface verbatim before clamping. The real
// 502 body is the backend's own Dutch sentence ("De bibliotheek van dit traject
// is niet beschikbaar: de traject-repo kon niet worden gescand (…)") with
// GitHub's Trees error interpolated, which comfortably exceeds a few hundred
// chars; the old 300 cap silently dropped the whole thing to the useless
// generic fallback. Clamp-with-ellipsis instead so the reason still reaches the
// user while a runaway body can't flood the dialog.
const INDEX_ERROR_MAX_CHARS = 600;

// Supporting text for the index-error surfaces (fullscreen pane + non-library
// warning banner): prefer the backend's own (Dutch) explanation over the
// generic fallback. The `<`/`{` guard still rejects an HTML/JSON body from an
// intermediary proxy (those start with those chars) so a raw proxy dump never
// leaks; a human-readable sentence with JSON interpolated *inside* it does not
// start with either and comes through, clamped to a clean length.
const indexErrorSupportingText = computed(() => {
  const err = indexError.value;
  const body = err && typeof err === 'object' ? (err as { body?: unknown }).body : undefined;
  if (typeof body === 'string') {
    const text = body.trim();
    if (text && !text.startsWith('<') && !text.startsWith('{')) {
      return text.length <= INDEX_ERROR_MAX_CHARS
        ? text
        : `${text.slice(0, INDEX_ERROR_MAX_CHARS).trimEnd()}…`;
    }
  }
  return 'De gegevens konden niet worden opgehaald.';
});

// Tell the shell whether the library is empty so it can show the just-in-time
// search coach-mark on the toolbar field; reset on unmount so it doesn't linger
// on the editor route.
watchEffect(() => setLibraryEmpty(isEmptyLibrary.value));
onBeforeUnmount(() => setLibraryEmpty(false));

const articles = computed(() => selectedLaw.value?.articles ?? []);

// "Algemeen", "YAML" and "Verwerkingen" ride the existing :articleNumber
// segment as reserved values, so deep-linking and the browser back button work
// without a new route. The schema types article numbers as free-form strings,
// so a real article could in theory be called 'algemeen' or 'yaml' too; when
// that happens the real article wins and the pane is simply not reachable for
// that law.
const ALGEMEEN_KEY = 'algemeen';
const YAML_KEY = 'yaml';
const VERWERKINGEN_KEY = 'verwerkingen';
const LAW_PAGE_KEYS: readonly string[] = [ALGEMEEN_KEY, YAML_KEY, VERWERKINGEN_KEY];
function isReservedEntry(key: string) {
  return computed(
    () =>
      selectedArticleNumber.value === key &&
      !articles.value.some((article) => String(article.number) === key),
  );
}
const isAlgemeen = isReservedEntry(ALGEMEEN_KEY);
// The whole file, for every law.
const isYaml = isReservedEntry(YAML_KEY);
// The runs of the law in this traject: its enrichments and the harvest that
// fetched it. Runs belong to a traject, so outside one there is no such page.
const isVerwerkingenEntry = isReservedEntry(VERWERKINGEN_KEY);
const isVerwerkingen = computed(() => isVerwerkingenEntry.value && !!activeTrajectRef.value);
// Algemeen, YAML or Verwerkingen: a page about the law as a whole, not one of
// its articles.
const isLawPage = computed(() => isAlgemeen.value || isYaml.value || isVerwerkingen.value);

// A Verwerkingen address without a traject: switching to Corpus juris from the
// page keeps the article segment, and a link can carry it too. Runs belong to a
// traject, so show the law rather than "Artikel verwerkingen bestaat niet".
// Waits for the law, so a real article called 'verwerkingen' still wins.
watch([isVerwerkingenEntry, activeTrajectRef, selectedLaw], () => {
  if (isVerwerkingenEntry.value && !activeTrajectRef.value && selectedLaw.value && selectedLawId.value) {
    router.replace(libraryRouteFor({ lawId: selectedLawId.value }));
  }
});

// The run whose details are open in the sheet over Verwerkingen. Not in the
// route, like the open task in the task list; leaving the page closes it.
const openRunId = ref<string | null>(null);
watch(isVerwerkingen, (open) => {
  if (!open) openRunId.value = null;
});
// The harvest that fetched the law carries its BWB id, not its $id.
const selectedLawBwbId = computed(() => {
  const bwbId = selectedLaw.value?.bwb_id;
  return typeof bwbId === 'string' && bwbId ? bwbId : null;
});
// From a run to what is left to do: the open review tasks of this law.
function goToRunTasks(lawId: string) {
  goToTakenCategorie({ categorie: 'wet', lawId });
}

// A header field may be an internal reference like '#wet_naam': the value is
// produced by an action in one of the articles, not written in the header.
function resolveLawReference(value: unknown): unknown {
  if (typeof value !== 'string' || !value.startsWith('#')) return value ?? null;
  const outputName = value.slice(1);
  for (const article of articles.value) {
    const actions = article.machine_readable?.execution?.actions;
    if (!actions) continue;
    for (const action of actions) {
      if (action.output === outputName) return action.value;
    }
  }
  return null;
}

// The same name the editor shows: a reference resolves only to a literal string.
const lawName = computed(() => (selectedLaw.value ? resolveLawName(selectedLaw.value as LawDocument) : ''));

/**
 * Metadata for a law id from whatever the sidebar has loaded: the `?ids=` set
 * (favorites + edits) first, then the traject's own list.
 *
 * The second lookup matters because the "Traject" section makes laws clickable
 * that are in neither of those id sets. Without it they resolve to
 * `humanizeLawId`, which is wrong for every law whose YAML carries a dynamic
 * `name: '#output_ref'` - the backend resolves those into `display_name`, and
 * the humanized id is a different string entirely.
 */
function indexedLaw(lawId: string): CorpusLaw | null {
  return laws.value.find(l => l.law_id === lawId) ?? null;
}

// Display name resolved from the index. Used in the load-error state where
// `selectedLaw` is null and `lawName` would be empty.
const indexedLawName = computed(() => {
  if (!selectedLawId.value) return '';
  const law = indexedLaw(selectedLawId.value);
  return law ? displayName(law) : humanizeLawId(selectedLawId.value);
});

// Title for the law pane. While loading, `lawName` (derived from the still-loaded
// PREVIOUS law) is stale, so the old title would linger when switching laws;
// `indexedLawName` tracks `selectedLawId` and updates immediately, so use it
// during load and the fully-resolved `lawName` once the new law is in.
const lawTitle = computed(() =>
  selectedLawLoading.value ? indexedLawName.value : (lawName.value || indexedLawName.value),
);

// Track the active law in "Recent bekeken" - including one that fails to load,
// so the sidebar reflects what the user is looking at even when nothing is
// curated yet. Re-runs as the name resolves to upgrade the label from the
// humanized id to the real name.
//
// Switching traject keeps the open law on screen and re-resolves its name, so
// this watch fires again. That is a switch and not a visit: without the guard
// below, every switch prepends the law you were already looking at to the list
// of the corpus you just moved into, and the two lists converge again.
let lastRecorded: { trajectRef: string | null; lawId: string | null } = { trajectRef: null, lawId: null };
watch([selectedLawId, lawName, indexedLawName], () => {
  const lawId = selectedLawId.value;
  if (!lawId) return;
  const trajectRef = activeTrajectRef.value ?? null;
  const switchedContext = lawId === lastRecorded.lawId && trajectRef !== lastRecorded.trajectRef;
  lastRecorded = { trajectRef, lawId };
  if (switchedContext) return;
  recordRecentLaw(lawId, lawName.value || indexedLawName.value);
}, { immediate: true });

const selectedArticle = computed(() => {
  if (!selectedArticleNumber.value || isLawPage.value) return null;
  return articles.value.find(
    (a) => String(a.number) === String(selectedArticleNumber.value)
  ) ?? null;
});

// The general-information rows, built from what the corpus document actually
// carries. Fields the law leaves empty are dropped rather than shown blank:
// across the corpus only the first handful is filled everywhere. Identifiers
// that belong to an external source (bwb_id, and the source url) stay out:
// RegelRecht is meant to become the record itself, not a view onto another one.
const REGULATORY_LAYER_LABELS: Record<string, string> = {
  GRONDWET: 'Grondwet',
  WET: 'Wet',
  AMVB: 'Algemene maatregel van bestuur',
  KONINKLIJK_BESLUIT: 'Koninklijk besluit',
  MINISTERIELE_REGELING: 'Ministeriële regeling',
  BELEIDSREGEL: 'Beleidsregel',
  EU_VERORDENING: 'EU-verordening',
  EU_RICHTLIJN: 'EU-richtlijn',
  VERDRAG: 'Verdrag',
  UITVOERINGSBELEID: 'Uitvoeringsbeleid',
  GEMEENTELIJKE_VERORDENING: 'Gemeentelijke verordening',
  PROVINCIALE_VERORDENING: 'Provinciale verordening',
  WATERSCHAPS_VERORDENING: 'Waterschapsverordening',
  REDUCTIE: 'Reductie',
};

const algemeenRows = computed(() => {
  const law = selectedLaw.value;
  if (!law) return [];
  const rows = [
    { label: 'Naam', value: lawName.value || indexedLawName.value },
    { label: 'Soort regeling', value: REGULATORY_LAYER_LABELS[law.regulatory_layer as string] || law.regulatory_layer },
    { label: 'Officiële titel', value: law.officiele_titel },
    { label: 'Bevoegd gezag', value: resolveLawReference(law.competent_authority) },
    { label: 'Publicatiedatum', value: formatLawDate(law.publication_date) },
    { label: 'Inwerkingtreding', value: formatLawDate(resolveLawReference(law.valid_from)) },
    { label: 'Geldig tot en met', value: formatLawDate(law.valid_to) },
    { label: 'Gemeentecode', value: law.gemeente_code },
    { label: 'Provinciecode', value: law.provincie_code },
    { label: 'Waterschapscode', value: law.waterschap_code },
    { label: 'CELEX-nummer', value: law.celex_nummer },
    { label: 'ELI', value: law.eli },
    { label: 'Tractatenblad', value: law.tractatenblad_id },
    { label: 'UNTS-nummer', value: law.unts_nummer },
    { label: 'Staatscourant', value: law.stcrt_id },
    { label: 'Organisatie', value: law.organisation },
    { label: 'Aantal artikelen', value: articles.value.length ? String(articles.value.length) : null },
  ];
  return rows.filter((row) => row.value);
});

// Where the law comes from: the published text, and the folder of versions
// on GitHub when the law lives in a GitHub source.
const algemeenLinks = computed(() => {
  const law = selectedLaw.value;
  if (!law) return [];
  const links: { key: string; text: string; supportingText: string; href: string }[] = [];
  // The law file's own `url` points at its version, but the file is written
  // by people (traject members, the harvester), so only a web address may
  // become a link; anything else falls back to the BWB id.
  const official = webUrl(law.url) ?? (typeof law.bwb_id === 'string' && law.bwb_id ? webUrl(officialTextUrl(law.bwb_id)) : null);
  if (official) {
    links.push({ key: 'official', text: official.hostname, supportingText: 'Officiële tekst', href: official.href });
  }
  const sourceUrl = lawEntry.value?.source_url;
  if (sourceUrl) {
    links.push({
      key: 'github',
      text: 'GitHub',
      supportingText: 'De map met de versies van dit regelwerk',
      href: sourceUrl,
    });
  }
  return links;
});

/** `value` as a URL when it is an http(s) address, else null. */
function webUrl(value: unknown): URL | null {
  if (typeof value !== 'string') return null;
  try {
    const url = new URL(value);
    return url.protocol === 'https:' || url.protocol === 'http:' ? url : null;
  } catch {
    return null;
  }
}

// `legal_basis` points at other laws in the corpus, so these become links.
const algemeenLegalBasis = computed(() => selectedLaw.value?.legal_basis ?? []);

// True when the URL points at an article that doesn't exist in the
// loaded law. Distinct from "no article selected" (where no article
// number is in the URL).
const articleNotFound = computed(() =>
  !!(selectedLaw.value && selectedArticleNumber.value && !isLawPage.value && !selectedArticle.value)
);

// 404 means the law isn't in the active traject's corpus; the error UI shows a traject-specific message.
const lawErrorIs404 = computed(() => lawError.value?.status === 404);

// The codes whose message is written for the user, such as that the hourly
// limit on opening ruleworks is reached. Other codes can come with a technical
// message, which is for operators.
const USER_FACING_ERROR_CODES = new Set(['corpus_loading', 'fetch_limit_reached']);
const lawErrorSupportingText = computed(
  () =>
    (USER_FACING_ERROR_CODES.has(lawError.value?.code ?? '') && lawError.value?.body) ||
    'De gegevens konden niet worden opgehaald.',
);

// Reflect navigation depth in the document title, most-specific first so the
// browser tab keeps the deepest level when truncated:
//   "Art. 5 · Wet op de zorgtoeslag · 15 juni test · RegelRecht"
//   "beleidsnota · 15 juni test · RegelRecht"      (open werkdocument)
//   "Werkdocumenten · 15 juni test · RegelRecht"   (werkdoc list, none open)
//   "Leden · 15 juni test · RegelRecht"            (traject-instellingen)
// The traject name is appended on a traject-scoped browse (like the editor) so
// the tab and history show which traject you are in; it is null on the public
// no-traject library, so it drops out there. Bare "RegelRecht" is the fallback
// (the Home landing). We omit the "Bibliotheek:" prefix (unlike the editor) - browsing is
// the implicit default and the leaf name carries enough context.
// Always set (no early return) - router.afterEach used to set a static
// fallback but it raced with this effect on tab/article switches.
watchEffect(() => {
  const detail = [];
  if (isWerkdocMode.value) {
    // Leaf-first with a leading status glyph, so it stays visible when the tab
    // strip truncates: ○ converting, △ failed, ● unsaved edits. Alle drie
    // geometrische markers van gelijke grootte (○/● zijn een ontworpen paar,
    // open vs gevuld), bewust geen ⋯-leesteken ertussen. A viewed conversion job
    // names the tab by its target, an open document by its name, else the section.
    if (viewingJobPath.value) {
      const glyph = viewedJobFailed.value ? '△' : '○';
      detail.push(`${glyph} ${docsMgr.displayTitle(viewingJobPath.value)}`);
    } else if (hasOpenDoc.value && openDocPath.value) {
      detail.push(`${docHasChanges.value ? '● ' : ''}${docsMgr.displayTitle(openDocPath.value)}`);
    } else {
      detail.push('Werkdocumenten');
    }
  } else if (isInstellingenMode.value) {
    detail.push(
      instellingenTab.value === 'leden' ? 'Leden'
        : instellingenTab.value === 'details' ? 'Algemeen'
          : 'Instellingen',
    );
  } else {
    if (selectedArticle.value) detail.push(articleShortLabel(selectedArticle.value.number));
    // Use lawTitle so a law switch shows the new law immediately (lawName is
    // stale mid-load); it also falls back to the index/URL name on a load error.
    const name = lawTitle.value;
    if (name) detail.push(name);
  }
  if (activeTraject.value?.name) detail.push(activeTraject.value.name);
  document.title = detail.length > 0
    ? `${detail.join(' · ')} · RegelRecht`
    : 'RegelRecht';
});

function displayName(law: CorpusLaw): string {
  // Prefer the API's resolved `display_name`: laws can have a dynamic
  // `name: "#output_ref"` in YAML that the backend resolves via the
  // matching action output. Without this check we'd render the raw
  // `#output_ref` string for those laws.
  if (law.display_name) return law.display_name;
  if (law.name) return law.name;
  return humanizeLawId(law.law_id);
}

function articleDescription(article: LawArticle): string {
  if (!article.text) return '';
  // split() always returns at least one element.
  const firstLine = article.text.split('\n')[0]!.replace(/^#+ |\*\*/g, '');
  return firstLine.length > 80 ? firstLine.slice(0, 80) + '...' : firstLine;
}

// Favorieten zijn per plek: de set van het actieve traject, of die van Corpus
// juris als je nergens in zit. `trajectRef` komt uit de aanroeper zodat een
// laadronde en de toewijzing erna over dezelfde scope gaan.
// Schrijft zodra zijn eigen antwoord binnen is, en niet pas als de traagste van
// de twee ophaalacties klaar is: changed-laws gaat langs GitHub en favorieten
// niet, dus daarop wachten zou de sterren onnodig laat laten verschijnen.
//
// Daarom draagt hij de staleness-check van `loadIndex` zelf. Sinds favorieten
// per traject zijn kunnen twee antwoorden het oneens zijn, en zonder deze
// controle overschrijft een traag antwoord van het vórige traject dat van het
// huidige.
async function loadFavorites(trajectRef: string | null | undefined, isCurrent: () => boolean) {
  // Settle the login state first: before /auth/status answers, `authenticated`
  // reads false, and a logged-in user would briefly see the browser's set.
  if (authLoading.value) {
    await ensureAuthReady();
    if (!isCurrent()) return;
  }
  // Not logged in: Corpus juris favorites live in this browser.
  if (!authenticated.value) {
    favorites.value = trajectRef ? new Set() : readLocalFavorites();
    return;
  }
  try {
    // Logged in: whatever was starred in this browser goes to the account
    // first, so the list below already holds it.
    if (!trajectRef) await moveLocalFavoritesToAccount();
    const favIds = await apiFetchJson<string[]>(favoritesUrl(trajectRef), {
      errorMessage: (status) => `Failed to load favorites: ${status}`,
    });
    if (!isCurrent()) return;
    favorites.value = new Set(favIds);
  } catch (e) {
    // Endpoint unavailable (403, or 503 without a database) - no favorites.
    // Only server errors are worth a console trace.
    if (e instanceof ApiError && e.status >= 500) console.warn(e.message);
  }
}

// Fetch the set of law ids edited in the active traject. Returns `null`
// when there's no traject (global browse has no "changed" notion) or on
// any failure: the "In dit traject" section then shows what it does know,
// without claiming to be empty. The backend returns an empty array (not an
// error) when nothing has been saved yet, which maps to an empty Set.
async function fetchChangedLawIds(): Promise<Set<string> | null> {
  try {
    const ids = await corpus.changedLaws();
    return ids ? new Set(ids) : null;
  } catch {
    return null;
  }
}

// The same for the law ids the traject's members picked, with the same `null`.
async function fetchPickedLawIds(): Promise<Set<string> | null> {
  try {
    const ids = await corpus.pickedLaws();
    return ids ? new Set(ids) : null;
  } catch {
    return null;
  }
}

const togglingFavorites = ref(new Set<string>());

function onFavoriteClick() {
  toggleFavorite(selectedLawId.value);
}

async function toggleFavorite(lawId: string | null) {
  if (!lawId) return;
  // The login state decides where the favorite goes; until it is known, the
  // star is not offered (see localFavorites).
  if (authLoading.value) return;
  // Not logged in: star in this browser, then refresh the sidebar so the law
  // shows under Favorieten.
  if (!authenticated.value) {
    if (activeTrajectRef.value) return;
    favorites.value = toggleLocalFavorite(lawId);
    loadIndex();
    return;
  }
  if (togglingFavorites.value.has(lawId)) return;

  togglingFavorites.value.add(lawId);
  const isFav = favorites.value?.has(lawId);

  // Optimistic update
  const updated = new Set(favorites.value || []);
  if (isFav) updated.delete(lawId);
  else updated.add(lawId);
  favorites.value = updated;

  const revert = () => {
    const reverted = new Set(favorites.value);
    if (isFav) reverted.add(lawId);
    else reverted.delete(lawId);
    favorites.value = reverted;
  };

  try {
    const method = isFav ? 'DELETE' : 'PUT';
    await apiFetch(favoriteUrl(activeTrajectRef.value, lawId), { method });
    // Re-resolve the sidebar's id-set so a newly-favorited law (whose
    // metadata isn't loaded yet, since we only fetch favorites + edits by
    // id) appears in the Favorieten section without a manual reload. The
    // traject's own laws are untouched by starring, so they are not refetched.
    loadIndex();
  } catch {
    // HTTP or network failure - roll the optimistic toggle back.
    revert();
  } finally {
    togglingFavorites.value.delete(lawId);
  }
}

const claimLoadIndex = useLatest();

/**
 * Reload what the sidebar needs.
 */
async function loadIndex() {
  const isCurrent = claimLoadIndex();
  // Drop any previous scope's failure before we start. The error describes one
  // specific index load, so it must not outlive the run that produced it:
  // besides `retryLoadCorpus`, `loadIndex` is also reached from the
  // `activeTrajectRef` watcher, and without this a broken traject's error would
  // ride along to the next traject the user switches to - warning about (or,
  // on the library routes, blocking) a traject whose wetten loaded fine. The
  // `catch` below re-raises it for this run if this load fails too.
  indexError.value = null;
  indexPending.value = true;
  // Snapshot the traject so the changed-laws fetch and its assignment below
  // both refer to the scope this run started in.
  const trajectRef = activeTrajectRef.value;
  try {
    // Resolve the small id sets the sidebar actually needs: the user's
    // personal favorites and (in a traject) the laws its members picked and
    // the laws changed on its branch. All are id-only.
    const [, changedIds, pickedIds] = await Promise.all([
      loadFavorites(trajectRef, isCurrent),
      fetchChangedLawIds(),
      fetchPickedLawIds(),
    ]);
    if (!isCurrent()) return;
    changedLawIds.value = changedIds;
    pickedLawIds.value = pickedIds;

    // Fetch metadata for just those ids via `?ids=` - never the whole corpus.
    // The central corpus is the full BWB corpus (thousands of laws); loading
    // it here only to filter out a handful would be wasteful and would miss
    // any favorite/edit that sorts past a page cap. Full browse lives in the
    // search popover instead.
    const ids = new Set([...(favorites.value || []), ...(changedIds || []), ...(pickedIds || [])]);
    if (ids.size === 0) {
      // In een traject is "niets samengesteld" niet hetzelfde als "alles in
      // orde": als de traject-repo niet gescand kan worden weigert de backend
      // de traject-bibliotheek expliciet (428 koppel-flow / 502 met uitleg).
      // Probe die status ook zonder ids, zodat de gebruiker de foutstatus
      // ziet in plaats van een normaal ogende lege bibliotheek.
      if (trajectRef) {
        await corpus.searchLaws({ limit: 1 });
        if (!isCurrent()) return;
      }
      laws.value = [];
      return;
    }
    const { laws: corpusLaws } = await corpus.searchLaws({ ids: [...ids], limit: 1000 });
    if (!isCurrent()) return;
    laws.value = corpusLaws.sort((a, b) => a.law_id.localeCompare(b.law_id));
  } catch (e) {
    if (!isCurrent()) return;
    indexError.value = e;
  } finally {
    if (isCurrent()) {
      loading.value = false;
      indexPending.value = false;
    }
  }
}

const claimLoadLaw = useLatest();

async function loadLaw(lawId: string, { minLoadingMs = 0 }: { minLoadingMs?: number } = {}) {
  const isCurrent = claimLoadLaw();
  const startedAt = Date.now();
  let failed = false;
  try {
    selectedLawLoading.value = true;
    // Fresh: the library shows what the traject holds now, including edits
    // by others since this rulework was last opened here.
    const body = await corpus.law(lawId, { fresh: true });
    if (!isCurrent()) return;
    selectedLawText.value = body.rawYaml;
    // Unchecked YAML: the types say what the view reads, nothing validates it.
    selectedLaw.value = body.law as LibraryLawDocument | null;
    // selectedArticleNumber is set from the route on initial mount and via
    // onBeforeRouteUpdate; we don't validate here so an invalid number
    // surfaces as the articleNotFound error state instead of being silently
    // stripped from the URL.
  } catch (e) {
    if (!isCurrent()) return;
    failed = true;
    selectedLaw.value = null;
    // The reader throws an ApiError (with status), a network failure a TypeError,
    // a bad YAML body a YAMLException: all Errors.
    lawError.value = e as RequestError;
  } finally {
    if (isCurrent()) {
      // On a failed retry, hold the spinner briefly so the click reads as
      // feedback instead of the error dialog snapping straight back.
      await holdRetryFloor({ startedAt, minMs: minLoadingMs, failed });
      if (isCurrent()) selectedLawLoading.value = false;
    }
  }
}

function retryLoadLaw() {
  if (!selectedLawId.value) return;
  // No explicit selectedLawLoading.value = true here (unlike
  // retryLoadCorpus → loadIndex): loadLaw sets it as the first
  // statement inside its try block, which runs synchronously before
  // any await yields. The next reactivity flush sees both
  // lawError = null and selectedLawLoading = true together, so the
  // template can't briefly fall through to the "Selecteer een wet"
  // empty state.
  lawError.value = null;
  loadLaw(selectedLawId.value, { minLoadingMs: RETRY_MIN_SPINNER_MS });
  refreshMissingLawEntry(selectedLawId.value);
}

// For a law that is opened again after an error. What made it fail (a corpus
// that was loading) can have cost its list entry too, which decides whether
// the machine views show. The id stays the same, so no watcher fetches it.
function refreshMissingLawEntry(lawId: string) {
  if (lawId === selectedLawId.value && !lawEntry.value) refreshLawEntry();
}

// Deselect the open law. A load that is still going, such as one that waits
// for the corpus, no longer counts: it would put its law or error on the page
// after the user has left it.
function clearSelection() {
  claimLoadLaw();
  selectedLawLoading.value = false;
  selectedLawId.value = null;
  selectedLaw.value = null;
  selectedArticleNumber.value = null;
  activeAction.value = null;
  lawError.value = null;
}

function retryLoadCorpus() {
  // Clearing indexError is loadIndex's job (it does so for every caller, not
  // just this one). loading is not: loadIndex only flips it back to false in
  // its finally block, it never sets it to true. So after the first failure
  // (loading is false, indexError is truthy) we have to flip the spinner back
  // on here, otherwise the retry shows the error pane until the next
  // round-trip resolves.
  loading.value = true;
  loadIndex();
}

function editInEditor() {
  if (!selectedLawId.value || !selectedArticleNumber.value) return;
  activeAction.value = null;
  if (!authenticated.value) {
    gateEditorLogin(editButton.value);
    return;
  }
  // Carry the active traject so "Bewerken" opens the editable
  // editor-traject view instead of the read-only editor.
  router.push(editorRouteFor(selectedLawId.value, selectedArticleNumber.value));
}

// "Bewerken" button in the detail pane: same traject-aware target as
// editInEditor, exposed as a location + href so the anchor is real (and
// middle-click / open-in-new-tab works) while the click stays SPA.
const editLawTarget = computed(() =>
  editorRouteFor(selectedLawId.value, selectedArticleNumber.value || undefined),
);
const editLawHref = computed(() => router.resolve(editLawTarget.value).href);

// Editor requires login. Instead of letting the route guard bounce an
// unauthenticated user to SSO, show the same login-warning popover the Editor
// tab uses (anchored to `anchorEl`), returning to this article after login.
function gateEditorLogin(anchorEl: EventTarget | null | undefined) {
  showLoginWarning?.(anchorEl, editLawHref.value);
}

// Open the editor for the selected article, gating on login. `anchorEl` is the
// button that was clicked - it anchors the login popover. Shared by "Bewerken"
// and by the Machine/YAML empty-state "aanmaken" button: this pane is
// read-only, so creating a machine-readable version means going to the editor.
function openEditor(anchorEl: EventTarget | null) {
  if (!authenticated.value) {
    gateEditorLogin(anchorEl);
    return;
  }
  router.push(editLawTarget.value);
}

function onEditClick(e: MouseEvent) {
  openEditor(e.currentTarget);
}

// "Bewerken" from the toolbar's overflow menu. Its `select` arrives on the
// original menu item, hidden in the collapsed toolbar item, so the login
// heads-up anchors to the toolbar instead.
function onEditOverflow(e: Event) {
  openEditor((e.currentTarget as Element | null)?.closest?.('nldd-toolbar') ?? null);
}

function selectLaw(lawId: string, focusAfter = false) {
  // Default to no section context (search / programmatic); selectLawFromSection
  // re-sets it after this call for sidebar clicks.
  selectedSection.value = null;
  if (lawId !== selectedLawId.value || lawError.value) {
    refreshMissingLawEntry(lawId);
    selectedLawId.value = lawId;
    selectedArticleNumber.value = null;
    activeAction.value = null;
    lawError.value = null;
    router.push(libraryRouteFor({ lawId }));
    loadLaw(lawId);
  }

  // When triggered from the search popover we want focus to land on the
  // newly-selected sidebar item - not on the popover trigger that
  // popover._returnFocus restores to. Schedule on nextTick so the popover
  // has fully closed (sync) and Vue has rendered the selected state, then
  // walk the list-item shadow DOM to focus its inner button (the host
  // doesn't delegate focus). Scope by section so a law present in two sections
  // focuses the clicked instance (selectedSection is set by the time this runs).
  if (focusAfter) {
    nextTick(() => {
      const sectionSel = selectedSection.value ? `[data-section="${CSS.escape(selectedSection.value)}"]` : '';
      const item = document.querySelector(`${sectionSel}[data-law-id="${CSS.escape(lawId)}"]`);
      const action = item?.shadowRoot?.querySelector<HTMLElement>('.list-item__action');
      action?.focus?.();
    });
  }
}

// Sidebar click: record which section it came from, then select (keeping the
// focus-restore that recent-reordering needs).
function selectLawFromSection(lawId: string, sectionKey: string) {
  selectLaw(lawId, sectionKey === 'recent');
  selectedSection.value = sectionKey;
}

// The single sidebar instance to highlight: the clicked section (when it still
// holds the law), else the law's first occurrence - so exactly one instance is
// selected, including on a deep-link where no section was clicked.
const highlightSection = computed(() => {
  const id = selectedLawId.value;
  if (!id) return null;
  const sections = sidebarSections.value;
  const clicked = sections.find(s => s.key === selectedSection.value);
  if (clicked?.laws.some(l => l.law_id === id)) return clicked.key;
  return sections.find(s => s.laws.some(l => l.law_id === id))?.key ?? null;
});

// A Grondslag entry points at an article in another law: select that law and
// land on the authorizing article itself, instead of dropping the reader at
// the law's front door to re-find it. A dangling article reference degrades
// to the law's own empty state.
function selectLawArticle(lawId: string, articleNumber: string | number | null | undefined) {
  if (!articleNumber) {
    selectLaw(lawId);
    return;
  }
  const articleStr = String(articleNumber);
  selectedSection.value = null;
  if (lawId !== selectedLawId.value || lawError.value) {
    refreshMissingLawEntry(lawId);
    selectedLawId.value = lawId;
    lawError.value = null;
    loadLaw(lawId);
  }
  selectedArticleNumber.value = articleStr;
  activeAction.value = null;
  router.push(libraryRouteFor({ lawId, articleNumber: articleStr }));
}

function selectArticle(number: string | number) {
  const articleStr = String(number);
  if (articleStr === selectedArticleNumber.value) return;
  selectedArticleNumber.value = articleStr;
  activeAction.value = null;
  // An article keeps the open tab (#machine, #yaml); Algemeen and YAML have no
  // tabs, so their address carries none.
  const lawPage = LAW_PAGE_KEYS.includes(articleStr);
  router.replace({
    ...libraryRouteFor({ lawId: selectedLawId.value, articleNumber: articleStr }),
    hash: lawPage ? '' : route.hash,
  });
}

function selectAlgemeen() {
  selectArticle(ALGEMEEN_KEY);
}

function selectYaml() {
  selectArticle(YAML_KEY);
}

function selectVerwerkingen() {
  selectArticle(VERWERKINGEN_KEY);
}

// Article filter: a toolbar toggle reveals the field, so the list stays
// undisturbed until someone asks for it.
const articleFilterOpen = ref(false);
const articleFilter = ref('');
const articleFilterField = ref<NLDDSearchField | null>(null);

function toggleArticleFilter() {
  articleFilterOpen.value = !articleFilterOpen.value;
  if (articleFilterOpen.value) {
    nextTick(() => articleFilterField.value?.focus?.());
  } else {
    articleFilter.value = '';
  }
}

// Machine-uitvoerbaar = het artikel draagt een uitvoerbare regel, niet alleen
// een definitie: `execution` is wat de engine kan draaien.
function isMachineReadable(article: LawArticle): boolean {
  // The Machine tab renders whatever machine_readable holds, and a machine
  // version with only definitions (no execution yet) is still a machine
  // version - the tag and the filter follow that same notion.
  const mr = article.machine_readable;
  if (!mr) return false;
  return !!mr.execution || Object.keys(mr.definitions ?? {}).length > 0;
}

const ARTICLE_FILTERS = [
  { key: 'alles', label: 'Alles' },
  { key: 'machine', label: 'Met machine-versie' },
  { key: 'geen-machine', label: 'Zonder machine-versie' },
];
const articleTypeFilter = ref('alles');

function setArticleTypeFilter(key: string) {
  articleTypeFilter.value = key;
}

function resetArticleFilters() {
  articleTypeFilter.value = 'alles';
  articleFilter.value = '';
}

// Zeg wát er niets opleverde, niet alleen dát er niets is: de zoekterm en het
// typefilter kunnen allebei de oorzaak zijn en vragen om een ander antwoord.
const articleEmptyText = computed(() => {
  const term = articleFilter.value.trim();
  if (term) return `Geen artikelen gevonden voor "${term}"`;
  if (articleTypeFilter.value === 'machine') return 'Geen machine-uitvoerbare artikelen';
  if (articleTypeFilter.value === 'geen-machine') return 'Alle artikelen zijn machine-uitvoerbaar';
  return 'Geen artikelen';
});

// Alleen het typefilter krijgt een token: een zoekterm staat al zichtbaar in
// het veld, terwijl de filterkeuze anders onzichtbaar in een menu verdwijnt.
const activeTypeFilterLabel = computed(() =>
  articleTypeFilter.value === 'alles'
    ? ''
    : ARTICLE_FILTERS.find((f) => f.key === articleTypeFilter.value)?.label ?? ''
);

const articleFiltersActive = computed(
  () => articleTypeFilter.value !== 'alles' || !!articleFilter.value.trim()
);

// Filters horen bij de wet die je bekijkt, niet bij de sessie: van wet wisselen
// wist ze, ongeacht de route ernaartoe (klik, deeplink of de backknop).
watch(selectedLawId, () => {
  resetArticleFilters();
  articleFilterOpen.value = false;
});

const filteredArticles = computed(() => {
  const term = articleFilter.value.trim().toLowerCase();
  const byType = articles.value.filter((article) => {
    if (articleTypeFilter.value === 'machine') return isMachineReadable(article);
    if (articleTypeFilter.value === 'geen-machine') return !isMachineReadable(article);
    return true;
  });
  if (!term) return byType;
  return byType.filter((article) => {
    const number = articleReference(article.number).toLowerCase();
    const description = (articleDescription(article) || '').toLowerCase();
    return number.includes(term) || description.includes(term) || String(article.text || '').toLowerCase().includes(term);
  });
});

// The article list of a large regelwerk renders only the rows in view: the
// Wet op het financieel toezicht has 6,263 articles, and rendering them all
// froze the library for minutes (see useVirtualRows).
const lawPage = ref<(HTMLElement & Partial<PageScroller>) | null>(null);
const articleList = ref<HTMLElement | null>(null);
const {
  active: articleListWindowed,
  rows: articleRows,
  listStyle: articleListStyle,
} = useVirtualRows(filteredArticles, (article) => String(article.number), lawPage, articleList, {
  threshold: ARTICLE_LIST_FULL_UP_TO,
  estimate: 64,
  margin: 800,
});

// Web Share is absent on most desktop browsers, so the button only appears
// where the OS can actually take over. Checked once: it cannot change at runtime.
const canShare = typeof navigator !== 'undefined' && typeof navigator.share === 'function';

async function shareLaw() {
  if (!canShare) return;
  try {
    await navigator.share({ title: lawName.value || lawTitle.value, url: window.location.href });
  } catch (err) {
    // An abort is the user closing the sheet, not a failure worth surfacing.
    if ((err as Error | null | undefined)?.name !== 'AbortError') console.warn('Delen is niet gelukt', err);
  }
}

/**
 * Pane back-button handlers - URL-driven so browser back works the same
 * way as clicking the in-pane back button. Pushing the URL one level up
 * lets `onBeforeRouteUpdate` reactively pull the right local state into
 * sync. On sm the navigation-split-view shows the deepest pane that is
 * not marked `empty`, based on those state values.
 *
 * Listening at the nldd-navigation-split-view level (rather than per pane)
 * is more reliable: bubbling always reaches there. We use composedPath
 * to identify which pane the back originated from and route accordingly.
 *
 * `back` is the event fired by nldd-top-title-bar's back-button (not
 * `dismiss` - that's the X-style close button on the right).
 */
function onPaneBack(e: Event) {
  const path = e.composedPath();
  // The pane is the element slotted straight into the split view.
  const pane = path.find((el): el is Element => (el as Element).parentElement === e.currentTarget);
  if (!pane) return;
  const slot = pane.getAttribute('slot');
  // On any error state - corpus load failed (indexError) or this
  // specific law failed (lawError) - back from the main pane should
  // return to the library root, not /library/<lawId>. The latter would
  // route the user back into the same error they just dismissed.
  if (slot === 'main') {
    // Instellingen: back from a tab's content returns to the tab list
    // (bare /instellingen), which collapses to the secondary sidebar on narrow.
    if (isInstellingenMode.value) return goToInstellingen();
    // Taken: same shape, back from a category returns to the category list.
    // Without this the shared fallback below ran, and that routes on a law id
    // that taken mode does not have, so the button did nothing at all.
    if (isTakenMode.value) return goToTaken();
    return (lawError.value || indexError.value) ? goToLibraryRoot() : goToLawRoot();
  }
  if (slot === 'secondary-sidebar') return goToLibraryRoot();
}

function goToLawRoot() {
  if (selectedLawId.value) {
    router.push(libraryRouteFor({ lawId: selectedLawId.value }));
  }
}

function goToLibraryRoot() {
  router.push(libraryRouteFor());
}

function clearRecent() {
  // Deselect only if the open law was reachable *solely* via "Recent bekeken"
  // (not also a favorite / traject edit), so clearing the list doesn't leave a
  // selected-but-invisible law. Then return to the library home.
  const sel = selectedLawId.value;
  const stillShown =
    !!sel && ((favorites.value && favorites.value.has(sel)) ||
              trajectLawIds.value.has(sel));
  const deselect = !!sel && recentLaws.value.some(r => r.law_id === sel) && !stillShown;
  recentLaws.value = [];
  try { localStorage.removeItem(recentLawsKey(activeTrajectRef.value)); } catch { /* ignore */ }
  if (deselect) {
    // Clear the open law up front so the article sidebar + main reflow to the
    // empty state now. `selectedLawId` is a manual ref, not route-derived; a
    // plain router.push doesn't re-run setup (only a refresh does), so without
    // this the deselected law would linger until reload.
    clearSelection();
    goToLibraryRoot();
  }
}

// Handle browser back/forward navigation
onBeforeRouteUpdate(async (to) => {
  if (!(await guardDirtyDoc(to))) return false;

  // Werkdocumenten section: open the addressed document (or clear to the list).
  // The corpus state falls through to the no-lawId branch below and is cleared.
  if (to.name === 'werkdocumenten-traject') {
    const p = to.params.docPath ? String(to.params.docPath) : null;
    if (p !== docSelectedPath.value) showWerkdocPath(p);
  }

  const newLawId = singleParam(to.params.lawId);
  const newArticle = singleParam(to.params.articleNumber);

  if (!newLawId) {
    // Navigated to /library with no lawId - clear state. No auto-select:
    // the empty state (Wetten Browser only) is a valid landing view.
    clearSelection();
  } else if (newLawId !== selectedLawId.value) {
    selectedLawId.value = newLawId;
    selectedArticleNumber.value = null;
    activeAction.value = null;
    lawError.value = null;
    loadLaw(newLawId);
  } else if (newLawId === selectedLawId.value) {
    if (newArticle) {
      const articleStr = String(newArticle);
      if (articleStr !== selectedArticleNumber.value) {
        selectedArticleNumber.value = articleStr;
        activeAction.value = null;
      }
    } else {
      selectedArticleNumber.value = null;
      activeAction.value = null;
    }
  }
});

// Leaving a dirty document by any route change (a law in the sidebar, the tab
// bar, browser back) prompts the same save/discard guard as the in-view actions.
onBeforeRouteLeave(async (to) => {
  if (!(await guardDirtyDoc(to))) return false;
});

// selectedLawId is a manual ref, not route-derived. onBeforeRouteUpdate only
// fires for same-record param changes, so navigating to a no-law route
// (traject-home / corpus home) via the back button or a tab switch - a
// different route record - leaves the ref set and the article list lingers
// until refresh. Sync it reactively so the view reflows on any such navigation.
// Symmetrisch: een wet die uit de route verdwijnt ruimt op, een wet die erin
// verschijnt wordt geopend. Dat tweede stond alleen in de initiële load
// hieronder, en die draait niet opnieuw wanneer je vanuit de takenlijst hierheen
// navigeert: `taken-traject` en `library-traject` worden door dezelfde
// LibraryView gerenderd, dus Vue hergebruikt de instantie. Zonder deze tak bleef
// de view op "Geen selectie" staan terwijl de URL de wet wél noemde.
//
// Niet via selectLaw(): die doet een router.push naar de route waar we al zijn.
watch(() => singleParam(route.params.lawId), (lawId) => {
  if (!lawId) {
    if (selectedLawId.value) {
      clearSelection();
    }
    return;
  }
  if (lawId === selectedLawId.value && !lawError.value) return;
  selectedSection.value = null;
  selectedLawId.value = lawId;
  selectedArticleNumber.value = route.params.articleNumber
    ? String(route.params.articleNumber)
    : null;
  activeAction.value = null;
  lawError.value = null;
  loadLaw(lawId);
});

// Initial load from route
const initialLawId = singleParam(route.params.lawId);
if (initialLawId) {
  selectedLawId.value = initialLawId;
  if (route.params.articleNumber) {
    selectedArticleNumber.value = String(route.params.articleNumber);
  }
  loadLaw(initialLawId);
}
// Werkdocumenten deep-link on first load: restore the addressed document, or a
// converting/failed job's view once the jobs load (the conversionJobs watcher).
if (isWerkdocMode.value && route.params.docPath) {
  showWerkdocPath(String(route.params.docPath));
}
loadIndex();

// The bibliotheek reads through the active traject's corpus
// (`/api/trajects/{ref}/corpus/...`) or the global corpus (`/api/corpus/...`)
// depending on `activeTrajectRef`. When the user switches traject in-place
// (e.g. picking another traject from the TrajectMenu while staying in the
// library, or "Geen traject"), the route param changes but the component
// stays mounted - so refetch the index and the open law through the new
// scope. Mirrors EditorApp's `watch(activeTrajectRef)`.
watch(activeTrajectRef, () => {
  // Drop the previous traject's sets immediately so the
  // "In dit traject" section doesn't briefly show stale entries
  // (filtered against the also-stale corpus) while the new index loads.
  // `loadIndex` repopulates it for the new scope, or leaves it null in
  // global browse.
  changedLawIds.value = null;
  pickedLawIds.value = null;
  // Favorieten zijn nu ook per traject, dus de set van het vorige mag hier niet
  // blijven staan terwijl de nieuwe onderweg is.
  favorites.value = null;
  // Ook de uitklapstand hoort bij het vórige traject: zonder deze reset opent
  // het volgende traject uitgeklapt omdat je hier ooit op de knop drukte.
  trajectLawsExpanded.value = false;
  trajectLawFilter.value = '';
  loadIndex();
  if (selectedLawId.value) {
    lawError.value = null;
    loadLaw(selectedLawId.value);
  }
});
</script>

<template>
        <!-- Buiten de panes: de bestandskiezer wordt vanuit twee modi geopend
             (de werkdocumenten-toolbar en "Probeer opnieuw" in de takenlijst).
             Stond hij in het werkdocumenten-paneel, dan is `docFileInput` in
             taken-modus null en klikt `onUpload()` stilletjes niets aan -
             optional chaining slikt dat zonder een kik. -->
        <!-- No `accept` filter: werkdocumenten accept any format. Markdown is
             stored as-is; every other format is converted server-side (a
             deterministic tool when one fits, otherwise the enricher) and comes
             back as a reviewable markdown werkdocument. -->
        <input ref="docFileInput" type="file" hidden @change="onDocFileChange" />

        <!-- Non-blocking corpus warning for the non-library modes (/taken,
             /instellingen, /werkdocumenten): those don't read the wettenindex,
             so a corpus 502 leaves their panes standing (the fullscreen page
             below is gated to library mode) and they get this banner instead.
             Een notificatie plaatst zichzelf in de gedeelde regio, dus hij
             hangt boven alle panes zonder dat dit component iets over layout
             hoeft te zeggen. `duration="0"` houdt hem staan tot je hem wegdoet:
             de melding beschrijft een toestand, geen gebeurtenis, en wegtellen
             zou de retry-knop met zich meenemen.
             Hij verdwijnt vanzelf zodra een index-load opnieuw begint - een
             retry hier, of een wissel naar een ander traject - en blijft weg
             tenzij die load ook faalt (loadIndex reset indexError vooraf). -->
        <nldd-notification
          v-if="indexError && !isLibraryMode"
          variant="warning"
          duration="0"
          text="De regelwerken van dit traject zijn niet geladen"
          :supporting-text="indexErrorSupportingText"
        >
          <nldd-button slot="actions" appearance="secondary" text="Probeer opnieuw" @click="retryLoadCorpus"></nldd-button>
        </nldd-notification>

        <!-- Full-page "no usable content" states (matching EditorView): shown
             instead of the split-view so the error / CTA spans the full width,
             not the narrow sidebar. The index-error takeover is gated to
             library mode: /taken, /instellingen and /werkdocumenten don't read
             the wettenindex, so a corpus 502 must leave them standing (they get
             the non-blocking warning banner above instead). -->
        <nldd-page v-if="indexError && isLibraryMode">
          <nldd-simple-section width="full">
            <nldd-inline-dialog
              variant="alert"
              text="De regelwerken zijn niet geladen"
              :supporting-text="indexErrorSupportingText"
            >
              <nldd-button slot="actions" appearance="primary" text="Probeer opnieuw" @click="retryLoadCorpus"></nldd-button>
              <nldd-button slot="actions" appearance="secondary" text="Neem contact op via e-mail" :href="`mailto:${SUPPORT_EMAIL}`"></nldd-button>
            </nldd-inline-dialog>
          </nldd-simple-section>
        </nldd-page>

        <nldd-page v-else-if="isInitialLoading">
          <nldd-simple-section width="full">
            <nldd-inline-dialog
              v-if="corpus.loading"
              variant="loading"
              :text="CORPUS_LOADING_TEXT"
              :supporting-text="CORPUS_LOADING_SUPPORTING_TEXT"
            ></nldd-inline-dialog>
            <nldd-activity-indicator v-else text="Laden" show-text></nldd-activity-indicator>
          </nldd-simple-section>
        </nldd-page>

        <!-- Nothing curated yet (no favorites, no traject edits, no open law):
             leave the canvas blank - the just-in-time coach-mark on the toolbar
             search field (AppShell) points the user at search. -->
        <nldd-page v-else-if="isEmptyLibrary"></nldd-page>

        <nldd-navigation-split-view v-else @back="onPaneBack">

          <nldd-page slot="primary-sidebar" sticky-header :accessible-label="sidebarTitle">
            <nldd-top-title-bar v-if="!loading" slot="header" :text="sidebarTitle" heading-level="3" collapse-anchor="home-titel"></nldd-top-title-bar>

            <nldd-simple-section width="full">
              <nldd-title v-if="!loading" id="home-titel" size="display-3"><h3>{{ sidebarTitle }}</h3></nldd-title>
              <nldd-spacer v-if="!loading" size="16"></nldd-spacer>
              <nldd-activity-indicator v-if="loading" :text="sidebarLoadingText" show-text></nldd-activity-indicator>
              <template v-else>
                <!-- Werkdocumenten (in a traject): a single entry that opens
                     the document list in the secondary sidebar + editor in
                     main, mirroring how a law drills into its articles. -->
                <template v-if="activeTrajectRef">
                  <nldd-list appearance="simple">
                    <nldd-list-item size="md" button :current="isInstellingenMode || undefined" @click="goToInstellingen()">
                      <nldd-icon-cell size="20"><nldd-icon icon="gear"></nldd-icon></nldd-icon-cell>
                      <nldd-spacer-cell size="8"></nldd-spacer-cell>
                      <nldd-text-cell text="Instellingen"></nldd-text-cell>
                      <nldd-spacer-cell size="8"></nldd-spacer-cell>
                      <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
                    </nldd-list-item>
                    <nldd-list-item size="md" button :current="isWerkdocMode || undefined" @click="goToWerkdocumenten">
                      <nldd-icon-cell size="20"><nldd-icon icon="documents"></nldd-icon></nldd-icon-cell>
                      <nldd-spacer-cell size="8"></nldd-spacer-cell>
                      <nldd-text-cell text="Werkdocumenten"></nldd-text-cell>
                      <nldd-spacer-cell size="8"></nldd-spacer-cell>
                      <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
                    </nldd-list-item>
                    <TasksSidebarItem :current="isTakenMode" :traject-ref="activeTrajectRef" @click="goToTaken" />
                  </nldd-list>
                  <nldd-spacer size="24"></nldd-spacer>
                </template>
                <template
                  v-for="(section, sectionIndex) in sidebarSections"
                  :key="section.key"
                >
                  <!-- Gap above every section after the first, so the
                       curated groups read as distinct blocks. -->
                  <nldd-spacer v-if="sectionIndex > 0" size="24"></nldd-spacer>
                  <template v-if="section.title">
                    <nldd-title size="display-5">
                      <h4>{{ section.title }}</h4>
                      <!-- In a traject the section has a choice to make, so
                           its one action becomes a menu of two. -->
                      <nldd-icon-button
                        v-if="section.key === 'recent' && activeTrajectRef"
                        slot="end"
                        size="xs"
                        icon="more"
                        text="Opties voor Recent bekeken"
                        data-testid="recent-options"
                      >
                        <nldd-menu slot="popup">
                          <nldd-menu-item
                            type="checkbox"
                            text="Toon ook regelwerken uit dit traject"
                            :selected="recentIncludesTraject || undefined"
                            data-testid="recent-includes-traject"
                            @select="toggleRecentIncludesTraject"
                          ></nldd-menu-item>
                          <nldd-menu-item text="Wis de lijst" data-testid="recent-clear" @select="clearRecent"></nldd-menu-item>
                        </nldd-menu>
                      </nldd-icon-button>
                      <nldd-button
                        v-else-if="section.key === 'recent'"
                        slot="end"
                        size="xs"
                        appearance="accent-transparent"
                        text="Wis"
                        @click="clearRecent"
                      ></nldd-button>
                    </nldd-title>
                    <nldd-spacer size="8"></nldd-spacer>
                  </template>
                  <!-- Favorites without an account: say where they live and
                       how they get lost, and what keeps them. -->
                  <template v-if="section.key === 'favorites' && localFavorites">
                    <nldd-banner
                      data-testid="local-favorites-notice"
                      size="sm"
                      variant="warning"
                      text="Alleen in deze browser"
                      supporting-text="Wis je je browsergegevens of gebruik je een andere browser, dan zijn ze weg. Met een account bewaar je ze blijvend; ze gaan mee zodra je inlogt."
                    >
                      <nldd-button
                        slot="actions"
                        size="sm"
                        appearance="secondary"
                        text="Account aanvragen"
                        :href="accountRequestHref"
                        @click="goToAccountRequest"
                      ></nldd-button>
                    </nldd-banner>
                    <nldd-spacer size="8"></nldd-spacer>
                  </template>
                  <!-- Nog niets aangeraakt: de kop staat er al, hieronder
                       alleen de mededeling. Uitleg over hóe je hem vult lees
                       je één keer en daarna voor altijd, op de plek waar je
                       werk hoort te staan. -->
                  <nldd-rich-text v-if="section.empty" :data-testid="section.key === 'traject' ? 'traject-no-laws' : `${section.key}-empty`">
                    <p>{{ section.emptyText }}</p>
                  </nldd-rich-text>
                  <!-- Snel zoeken in "In dit traject", vanaf het aantal
                       waarbij de lijst inklapt. Het aantal eronder maakt de
                       uitkomst hoorbaar: de lijst zelf meldt een filter niet.
                       Het staat er ook leeg, zolang het veld er staat: een
                       live region die gevuld verschijnt wordt niet
                       voorgelezen. -->
                  <template v-if="section.key === 'traject' && trajectFilterShown">
                    <nldd-search-field
                      data-testid="traject-laws-filter"
                      size="sm"
                      :value="trajectLawFilter"
                      placeholder="Zoek in dit traject"
                      @input="trajectLawFilter = $event.detail?.value ?? ''"
                    ></nldd-search-field>
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-text data-testid="traject-laws-filter-count" size="sm" color="secondary" aria-live="polite"><p>{{ section.filtered ? lawCountText(section.laws.length) : '' }}</p></nldd-text>
                    <nldd-spacer v-if="section.filtered" size="4"></nldd-spacer>
                  </template>
                  <nldd-list v-if="!section.empty" appearance="simple" :accessible-label="section.title">
                    <nldd-inline-dialog
                      v-if="section.filtered"
                      slot="empty"
                      data-testid="traject-laws-filter-empty"
                      icon="search"
                      text="Geen regelwerken gevonden"
                      supporting-text="Pas je zoekopdracht aan."
                    ></nldd-inline-dialog>
                    <nldd-list-item
                      v-for="law in section.laws"
                      :key="`${section.key}-${law.law_id}`"
                      size="md"
                      button
                      :data-law-id="law.law_id"
                      :data-section="section.key"
                      :current="(law.law_id === selectedLawId && section.key === highlightSection) || undefined"
                      :accessible-label="listNotice(law.law_id, section.key) ? `${displayName(law)}, ${listNotice(law.law_id, section.key)?.text}` : undefined"
                      @click="selectLawFromSection(law.law_id, section.key)"
                    >
                      <!-- In the public library the source sets the example
                           rulework apart; in a traject it is nearly always
                           the traject's own repository. -->
                      <nldd-text-cell :text="displayName(law)" :supporting-text="activeTrajectRef ? undefined : law.source_name"></nldd-text-cell>
                      <template v-if="listNotice(law.law_id, section.key)">
                        <nldd-spacer-cell size="8"></nldd-spacer-cell>
                        <nldd-cell>
                          <nldd-tooltip :text="listNotice(law.law_id, section.key)?.text">
                            <nldd-badge
                              size="sm"
                              data-testid="law-validity-badge"
                              text="!"
                              :color="listNotice(law.law_id, section.key)?.ended ? 'warning' : 'neutral'"
                              decorative
                            ></nldd-badge>
                          </nldd-tooltip>
                        </nldd-cell>
                      </template>
                      <nldd-spacer-cell size="8"></nldd-spacer-cell>
                      <nldd-icon-cell size="20">
                        <nldd-icon icon="chevron-right"></nldd-icon>
                      </nldd-icon-cell>
                    </nldd-list-item>
                  </nldd-list>
                  <!-- Uitklapknop onder "In dit traject": die is de enige
                       die lang genoeg wordt om in te vouwen. -->
                  <template v-if="section.key === 'traject' && trajectExpanderText">
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-button
                      data-testid="traject-laws-expander"
                      size="xs"
                      appearance="accent-transparent"
                      :text="trajectExpanderText"
                      @click="trajectLawsExpanded = !trajectLawsExpanded"
                    ></nldd-button>
                  </template>
                </template>
                <!-- "Regelwerk toevoegen" is verhuisd naar de universele "+" in de
                     header (AppShell); die opent de AddLawSheet via
                     useAddActions. De file-picker voor de upload-route blijft
                     hier, want de upload zelf (onLawFileChange) leeft in deze
                     view. -->
                <template v-if="activeTrajectRef">
                  <input ref="lawFileInput" type="file" accept=".pdf,.doc,.docx" hidden @change="onLawFileChange" />
                  <template v-if="lawUploadStarted">
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-banner
                      variant="success"
                      text="Conversie gestart"
                      supporting-text="Je krijgt een taak zodra het regelwerk klaarstaat voor beoordeling."
                      dismissible
                      @dismiss="dismissLawUploadStarted"
                    ></nldd-banner>
                  </template>
                  <template v-if="lateAddError">
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-banner
                      data-testid="late-add-error"
                      variant="critical"
                      text="Toevoegen is niet gelukt"
                      :supporting-text="lateAddError"
                      dismissible
                      @dismiss="lateAddError = null"
                    ></nldd-banner>
                  </template>
                </template>
              </template>
            </nldd-simple-section>
          </nldd-page>

          <!-- Secondary Sidebar (instellingen mode): the settings tabs. -->
          <nldd-page v-if="isInstellingenMode" slot="secondary-sidebar" sticky-header accessible-label="Instellingen">
            <nldd-top-title-bar slot="header" text="Instellingen" heading-level="3" :back-text="LIBRARY_HOME_BACK_TEXT" collapse-anchor="instellingen-titel"></nldd-top-title-bar>
            <nldd-simple-section width="full">
              <nldd-title id="instellingen-titel" size="display-3"><h3>Instellingen</h3></nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-list appearance="simple">
                <!-- Zelfde iconen als in TrajectMenu/MobileTrajectSheet: deze
                     twee openen dezelfde bestemmingen, dus ze horen er niet
                     anders uit te zien afhankelijk van waar je ze aanklikt. -->
                <nldd-list-item size="md" button :current="instellingenTab === 'details' || undefined" @click="goToInstellingen('details')">
                  <nldd-icon-cell size="20"><nldd-icon icon="traject"></nldd-icon></nldd-icon-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-text-cell text="Algemeen"></nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
                </nldd-list-item>
                <nldd-list-item size="md" button :current="instellingenTab === 'leden' || undefined" @click="goToInstellingen('leden')">
                  <nldd-icon-cell size="20"><nldd-icon icon="person-2"></nldd-icon></nldd-icon-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-text-cell text="Leden"></nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
                </nldd-list-item>
              </nldd-list>
            </nldd-simple-section>
          </nldd-page>

          <!-- Secondary Sidebar (taken mode): the categories, mirroring the
               Instellingen panel - the list itself lives in main. -->
          <nldd-page v-else-if="isTakenMode" slot="secondary-sidebar" sticky-header accessible-label="Taken">
            <nldd-top-title-bar slot="header" text="Taken" heading-level="3" :back-text="LIBRARY_HOME_BACK_TEXT" collapse-anchor="taken-titel"></nldd-top-title-bar>
            <nldd-simple-section width="full">
              <nldd-title id="taken-titel" size="display-3"><h3>Taken</h3></nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <TasksCategoriesPane
                :traject-ref="activeTrajectRef"
                :categorie="takenCategorie"
                :law-id="takenLawId"
                @select="goToTakenCategorie"
              ></TasksCategoriesPane>
            </nldd-simple-section>
          </nldd-page>

          <!-- Secondary Sidebar (werkdoc mode): the document list. -->
          <nldd-page v-else-if="isWerkdocMode" slot="secondary-sidebar" sticky-header accessible-label="Werkdocumenten">
            <nldd-top-title-bar slot="header" text="Werkdocumenten" heading-level="3" :back-text="LIBRARY_HOME_BACK_TEXT" collapse-anchor="werkdoc-titel"></nldd-top-title-bar>
            <nldd-simple-section width="full">
              <nldd-title id="werkdoc-titel" size="display-3"><h3>Werkdocumenten</h3></nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <!-- In a row: an icon button directly in the section stretches
                   its host over the full width. -->
              <nldd-container layout="row">
                <nldd-icon-button
                  icon="plus-small"
                  text="Document toevoegen"
                  expandable
                  tooltip-timing="never"
                >
                  <nldd-menu slot="popup">
                    <nldd-menu-item icon="new-text-document" text="Nieuw document" @select="onDocNew"></nldd-menu-item>
                    <nldd-menu-item icon="upload-to-cloud" text="Document uploaden…" @select="onDocUpload"></nldd-menu-item>
                  </nldd-menu>
                </nldd-icon-button>
              </nldd-container>
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-activity-indicator v-if="docsLoading && !docList.length && !conversionJobs.length" text="Documenten laden" show-text></nldd-activity-indicator>
              <nldd-inline-dialog v-else-if="docsError" variant="alert" text="Documenten niet geladen" :supporting-text="(docsError as Error).message"></nldd-inline-dialog>
              <DocumentList v-else-if="docList.length || conversionJobs.length" :documents="docList" :jobs="conversionJobs" :selected-path="docSelectedPath" @select="onDocSelect"></DocumentList>
              <nldd-inline-dialog v-else text="Geen werkdocumenten"></nldd-inline-dialog>
            </nldd-simple-section>
          </nldd-page>

          <!-- Secondary Sidebar: Artikelen Lijst - only when a law is
               selected. When deselected the pane is removed from the DOM
               so the navigation-split-view reflows to spatial mode and
               shows the sidebar (Wetten Browser) alongside main. -->
          <nldd-page v-else-if="selectedLawId && !lawError" slot="secondary-sidebar" ref="lawPage" sticky-header :accessible-label="lawTitle || 'Regelwerk'">
            <nldd-top-title-bar
              slot="header"
              heading-level="3"
              :text="paneChromeVisible(selectedLawLoading) ? lawTitle : undefined"
              :back-text="LIBRARY_HOME_BACK_TEXT"
              collapse-anchor="wet-titel"
            ></nldd-top-title-bar>

            <nldd-simple-section width="full">
              <nldd-title v-if="paneChromeVisible(selectedLawLoading)" id="wet-titel" size="display-3"><h3>{{ lawTitle }}</h3></nldd-title>
              <nldd-spacer v-if="paneChromeVisible(selectedLawLoading)" size="16"></nldd-spacer>
              <!-- Keyed on the chrome flag only, like the title above: the
                   favourite button runs entirely off `selectedLawId` (route)
                   + `favorites`, never the loaded law, so waiting for
                   `selectedLaw` only hid the toolbar during the load. -->
              <nldd-toolbar v-if="paneChromeVisible(selectedLawLoading)" accessible-label="Regelwerkacties">
                <!-- priority: hoger blijft langer staan, lager verdwijnt als
                     eerste in het overflow-menu. -->
                <!-- In een traject: zet het regelwerk onder "In dit traject",
                     of haal het daar weer weg. -->
                <nldd-toolbar-item v-if="canAddOpenLawToTraject" slot="start" :priority="5">
                  <nldd-icon-button
                    data-testid="add-open-law-to-traject"
                    appearance="neutral-base"
                    icon="plus"
                    text="Toevoegen aan traject"
                    loading-text="Aan het toevoegen"
                    :loading="openLawBusyInTraject || undefined"
                    @click="addOpenLawToTraject"
                  ></nldd-icon-button>
                  <nldd-menu-item slot="overflow" icon="plus" text="Toevoegen aan traject" @select="addOpenLawToTraject"></nldd-menu-item>
                </nldd-toolbar-item>
                <nldd-toolbar-item v-else-if="canRemoveOpenLawFromTraject" slot="start" :priority="5">
                  <nldd-icon-button
                    data-testid="remove-open-law-from-traject"
                    appearance="neutral-base"
                    icon="remove"
                    text="Haal uit dit traject"
                    loading-text="Aan het weghalen"
                    :loading="openLawBusyInTraject || undefined"
                    @click="removeOpenLawFromTraject"
                  ></nldd-icon-button>
                  <nldd-menu-item slot="overflow" icon="remove" text="Haal uit dit traject" @select="removeOpenLawFromTraject"></nldd-menu-item>
                </nldd-toolbar-item>
                <!-- Without a click on an article first: a regelwerk that was
                     just fetched has no model anywhere yet. -->
                <nldd-toolbar-item v-if="activeTrajectRef && authenticated" slot="start" :priority="3">
                  <nldd-icon-button
                    data-testid="enrich-open-law"
                    appearance="neutral-base"
                    icon="ai"
                    text="Verrijken"
                    @click="enrichSelectedLaw($event.currentTarget)"
                  ></nldd-icon-button>
                  <nldd-menu-item slot="overflow" icon="ai" text="Verrijken" @select="enrichSelectedLaw(null)"></nldd-menu-item>
                </nldd-toolbar-item>
                <nldd-toolbar-item v-if="authenticated || localFavorites" slot="start" :priority="2">
                  <nldd-icon-button
                    appearance="neutral-base"
                    :icon="favorites?.has(selectedLawId) ? 'star-filled' : 'star'"
                    :text="favorites?.has(selectedLawId)
                      ? 'Verwijder uit favorieten'
                      : localFavorites ? 'Voeg toe aan favorieten in deze browser' : 'Voeg toe aan favorieten'"
                    @click="onFavoriteClick"
                  ></nldd-icon-button>
                  <nldd-menu-item
                    slot="overflow"
                    :icon="favorites?.has(selectedLawId) ? 'star-filled' : 'star'"
                    :text="favorites?.has(selectedLawId)
                      ? 'Verwijder uit favorieten'
                      : localFavorites ? 'Voeg toe aan favorieten in deze browser' : 'Voeg toe aan favorieten'"
                    @select="onFavoriteClick"
                  ></nldd-menu-item>
                </nldd-toolbar-item>
                <nldd-toolbar-item v-if="canShare" slot="start" :priority="1">
                  <nldd-icon-button appearance="neutral-base" icon="share" text="Delen" @click="shareLaw"></nldd-icon-button>
                  <nldd-menu-item slot="overflow" icon="share" text="Delen" @select="shareLaw"></nldd-menu-item>
                </nldd-toolbar-item>
                <nldd-toolbar-item slot="end" :priority="4">
                  <nldd-icon-button
                    appearance="neutral-base"
                    icon="search"
                    text="Artikelen zoeken"
                    :expanded="articleFilterOpen || undefined"
                    @click="toggleArticleFilter"
                  ></nldd-icon-button>
                  <nldd-menu-item
                    slot="overflow"
                    type="checkbox"
                    icon="search"
                    text="Artikelen zoeken"
                    :selected="articleFilterOpen || undefined"
                    @select="toggleArticleFilter"
                  ></nldd-menu-item>
                </nldd-toolbar-item>
                <nldd-toolbar-item slot="end" :priority="3">
                  <nldd-icon-button appearance="neutral-base" icon="filter" text="Artikelen filteren">
                    <nldd-menu slot="popup">
                      <nldd-menu-item
                        v-for="option in ARTICLE_FILTERS"
                        :key="option.key"
                        type="radio"
                        :text="option.label"
                        :selected="articleTypeFilter === option.key || undefined"
                        @select="setArticleTypeFilter(option.key)"
                      ></nldd-menu-item>
                    </nldd-menu>
                  </nldd-icon-button>
                  <nldd-menu-group slot="overflow" text="Artikelen filteren">
                    <nldd-menu-item
                      v-for="option in ARTICLE_FILTERS"
                      :key="option.key"
                      type="radio"
                      :text="option.label"
                      :selected="articleTypeFilter === option.key || undefined"
                      @select="setArticleTypeFilter(option.key)"
                    ></nldd-menu-item>
                  </nldd-menu-group>
                </nldd-toolbar-item>
              </nldd-toolbar>
              <nldd-spacer v-if="paneChromeVisible(selectedLawLoading)" size="16"></nldd-spacer>
              <template v-if="paneChromeVisible(selectedLawLoading) && openLawNotice">
                <!-- A later "add the successor" goes in slot="actions". -->
                <nldd-banner
                  data-testid="law-validity-banner"
                  size="sm"
                  :variant="openLawNotice.ended ? 'warning' : 'neutral'"
                  :text="openLawNotice.bannerText"
                ></nldd-banner>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="paneChromeVisible(selectedLawLoading) && promoteError">
                <nldd-banner data-testid="add-open-law-error" size="sm" variant="critical" :text="promoteError"></nldd-banner>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="paneChromeVisible(selectedLawLoading) && articleFilterOpen">
                <nldd-search-field
                  ref="articleFilterField"
                  :value="articleFilter"
                  placeholder="Artikelen zoeken"
                  accessible-label="Artikelen zoeken"
                  @input="articleFilter = $event.detail?.value ?? ''"
                ></nldd-search-field>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <nldd-activity-indicator v-if="selectedLawLoading" text="Regelwerk laden" show-text></nldd-activity-indicator>
              <nldd-inline-dialog v-else-if="!selectedLaw" text="Selecteer een regelwerk"></nldd-inline-dialog>
              <template v-else>
              <nldd-list appearance="simple">
                <nldd-list-item size="md" button :current="isAlgemeen || undefined" @click="selectAlgemeen()">
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="information"></nldd-icon>
                  </nldd-icon-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-text-cell text="Algemeen"></nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="chevron-right"></nldd-icon>
                  </nldd-icon-cell>
                </nldd-list-item>
                <nldd-list-item data-testid="law-entry-yaml" size="md" button :current="isYaml || undefined" @click="selectYaml()">
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="code-block"></nldd-icon>
                  </nldd-icon-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-text-cell text="YAML"></nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="chevron-right"></nldd-icon>
                  </nldd-icon-cell>
                </nldd-list-item>
                <!-- Runs belong to a traject; the corpus juris has none. -->
                <nldd-list-item
                  v-if="activeTrajectRef"
                  data-testid="law-entry-verwerkingen"
                  size="md"
                  button
                  :current="isVerwerkingen || undefined"
                  @click="selectVerwerkingen()"
                >
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="history"></nldd-icon>
                  </nldd-icon-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-text-cell text="Verwerkingen"></nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="chevron-right"></nldd-icon>
                  </nldd-icon-cell>
                </nldd-list-item>
              </nldd-list>
              <template v-if="scenariosShown && scenarioFiles.length">
                <nldd-spacer size="24"></nldd-spacer>
                <nldd-title size="display-5">
                  <h4>Scenario's</h4>
                </nldd-title>
                <nldd-spacer size="8"></nldd-spacer>
                <nldd-list appearance="simple" accessible-label="Scenario's van dit regelwerk">
                  <nldd-list-item
                    v-for="file in scenarioFiles"
                    :key="file.filename"
                    size="md"
                    button
                    :data-testid="`law-scenario-${file.filename}`"
                    @click="openScenarioFile(file.filename)"
                  >
                    <nldd-icon-cell size="20">
                      <nldd-icon icon="checklist"></nldd-icon>
                    </nldd-icon-cell>
                    <nldd-spacer-cell size="8"></nldd-spacer-cell>
                    <nldd-text-cell :text="file.filename" supporting-text="Openen in de editor"></nldd-text-cell>
                    <nldd-spacer-cell size="8"></nldd-spacer-cell>
                    <nldd-icon-cell size="20">
                      <nldd-icon icon="chevron-right"></nldd-icon>
                    </nldd-icon-cell>
                  </nldd-list-item>
                </nldd-list>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title size="display-5">
                <h4>Artikelen</h4>
              </nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <template v-if="activeTypeFilterLabel">
                <nldd-token
                  control="dismiss"
                  :text="activeTypeFilterLabel"
                  dismiss-text="Filter wissen"
                  @dismiss="setArticleTypeFilter('alles')"
                ></nldd-token>
                <nldd-spacer size="8"></nldd-spacer>
              </template>
              <!-- Geen lijst maar een losse dialog zodra er niets te tonen is:
                   die vult de resterende hoogte en zet de boodschap in het
                   midden, in plaats van als blokje bovenin te blijven hangen. -->
              <nldd-inline-dialog v-if="!filteredArticles.length" :text="articleEmptyText">
                <nldd-button
                  v-if="articleFiltersActive"
                  slot="actions"
                  text="Toon alles"
                  @click="resetArticleFilters"
                ></nldd-button>
              </nldd-inline-dialog>
              <nldd-list v-else ref="articleList" appearance="simple" :style="articleListStyle">
                <nldd-list-item
                  v-for="{ item: article, index } in articleRows"
                  :key="article.number"
                  :data-row-key="article.number"
                  :aria-setsize="articleListWindowed ? filteredArticles.length : undefined"
                  :aria-posinset="articleListWindowed ? index + 1 : undefined"
                  size="md"
                  button
                  :current="String(article.number) === String(selectedArticleNumber) || undefined"
                  @click="selectArticle(article.number)"
                >
                  <nldd-text-cell :supporting-text="articleDescription(article)">
                    <p>
                      {{ articleLabel(article.number) }}
                      <nldd-tag v-if="isMachineReadable(article)" size="sm" color="accent">Machine</nldd-tag>
                    </p>
                  </nldd-text-cell>
                  <nldd-spacer-cell size="8"></nldd-spacer-cell>
                  <nldd-icon-cell size="20">
                    <nldd-icon icon="chevron-right"></nldd-icon>
                  </nldd-icon-cell>
                </nldd-list-item>
              </nldd-list>
              </template>
            </nldd-simple-section>
          </nldd-page>

          <!-- Main (instellingen mode): the selected settings pane. -->
          <nldd-page v-if="isInstellingenMode" slot="main" :empty="instellingenTab ? undefined : true" landmarks="page" sticky-header>
            <nldd-top-title-bar
              slot="header"
              :text="instellingenTab === 'leden' ? 'Leden' : (instellingenTab === 'details' ? 'Algemeen' : undefined)"
              back-text="Instellingen"
              :collapse-anchor="instellingenTab ? 'instellingen-pane-titel' : undefined"
            ></nldd-top-title-bar>
            <TrajectDetailsPane
              v-if="instellingenTab === 'details'"
              :traject-id="activeTraject?.id"
              @deleted="onTrajectGone"
              @left="onTrajectGone"
            ></TrajectDetailsPane>
            <TrajectMembersPane
              v-else-if="instellingenTab === 'leden'"
              :traject-id="activeTraject?.id"
            ></TrajectMembersPane>
            <nldd-simple-section v-else width="full">
              <nldd-inline-dialog text="Kies een instelling"></nldd-inline-dialog>
            </nldd-simple-section>
          </nldd-page>

          <!-- Main (taken-modus): de takenlijst van de gekozen categorie. Een
               taak zelf opent nog steeds niet hier - "Beoordelen" navigeert naar
               de editor of het werkdocument. -->
          <nldd-page v-else-if="isTakenMode" slot="main" :empty="takenCategorie ? undefined : true" landmarks="page" sticky-header>
            <nldd-top-title-bar
              slot="header"
              :text="takenTitle"
              back-text="Taken"
              :collapse-anchor="takenCategorie ? 'taken-pane-titel' : undefined"
            ></nldd-top-title-bar>
            <nldd-simple-section v-if="takenCategorie">
              <nldd-title id="taken-pane-titel" size="display-3"><h3>{{ takenTitle }}</h3></nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <TasksListPane
                :traject-ref="activeTrajectRef"
                :categorie="takenCategorie"
                :law-id="takenLawId"
                @upload="onDocUpload"
                @cancel-job="onCancelTaskJob"
                @view-job="onViewTaskJob"
              ></TasksListPane>
            </nldd-simple-section>
            <nldd-simple-section v-else width="full">
              <nldd-inline-dialog text="Kies een categorie"></nldd-inline-dialog>
            </nldd-simple-section>
          </nldd-page>

          <!-- Main (werkdoc mode): the document editor, or a placeholder. -->
          <!-- One page at a time in `main`; the template only carries the branch. -->
          <template v-else-if="isWerkdocMode">
            <nldd-page v-if="viewingJobPath" slot="main" landmarks="page">
              <!-- Back to the document list, shown only while the sidebar is
                   stacked away - the job view is the whole screen then, with no
                   other way out. Mirrors DocumentEditor's own back item: the
                   split view drives --context-back-button-display ('none'
                   while the sidebar is visible). -->
              <nldd-container slot="header" padding-inline="12" padding-top="12" sm-padding-inline="8" sm-padding-top="8">
                <nldd-toolbar size="md">
                  <nldd-toolbar-item slot="start" class="job-back">
                    <nldd-icon-button icon="chevron-left" text="Terug naar werkdocumenten" tooltip-timing="never" @click="onDocBack"></nldd-icon-button>
                    <nldd-menu-item slot="overflow" icon="chevron-left" text="Terug naar werkdocumenten" @select="onDocBack"></nldd-menu-item>
                  </nldd-toolbar-item>
                  <!-- Names the document here, where a document's name lives, so
                       the dialog below can stay about the conversion itself. The
                       path is known from the start, so no chrome guard: the title
                       is there before the conversion resolves either way. -->
                  <nldd-toolbar-title slot="center" align="center" :text="docsMgr.displayTitle(viewingJobPath)"></nldd-toolbar-title>
                </nldd-toolbar>
              </nldd-container>
              <nldd-simple-section width="full">
                <nldd-inline-dialog v-if="viewedJobFailed" variant="alert" text="Conversie mislukt" supporting-text="Het bestand kon niet worden omgezet naar tekst. Mogelijk is het beschadigd of geen leesbaar documenttype.">
                  <nldd-button slot="actions" appearance="secondary" text="Probeer opnieuw" @click="onRetryViewingJob"></nldd-button>
                </nldd-inline-dialog>
                <nldd-inline-dialog v-else variant="loading" text="Aan het converteren…" supporting-text="Dit gebeurt op de achtergrond. Je kunt gerust wegnavigeren en later terugkomen. Duurt het te lang, dan kun je de conversie annuleren.">
                  <nldd-button slot="actions" appearance="secondary" text="Annuleer conversie" @click="onCancelViewingJob"></nldd-button>
                </nldd-inline-dialog>
              </nldd-simple-section>
            </nldd-page>
            <!-- Werkdoc-404: het geadresseerde document bestaat niet. Staat vóór
                 de hasOpenDoc-tak, want openDoc's 404 zet wél currentPath (dus
                 hasOpenDoc is true) - zonder deze voorrang zou de editor met een
                 lege body renderen. Een echte centrale melding met een uitweg,
                 in de stijl van de artikel-404 verderop. -->
            <nldd-page v-else-if="docNotFoundActive" slot="main" landmarks="page">
              <nldd-simple-section width="full">
                <nldd-inline-dialog
                  variant="alert"
                  :text="`Werkdocument ${docsMgr.displayTitle(openDocPath)} bestaat niet`"
                  supporting-text="Mogelijk is het verwijderd of klopt de link niet. Ga terug naar de lijst om een ander document te openen of een nieuw document te maken."
                >
                  <nldd-button slot="actions" appearance="primary" text="Terug naar werkdocumenten" @click="onDocBack"></nldd-button>
                </nldd-inline-dialog>
              </nldd-simple-section>
            </nldd-page>
            <nldd-page v-else-if="hasOpenDoc" slot="main" landmarks="page" sticky-header sticky-footer>
              <!-- Review-modus (job_review-taak, payload.kind === 'document'):
                   a full-width, low bar above the document editor, same
                   pattern/variants as EditorView's law-review banner (PR
                   #935/#936). A section of its own with the nldd-banner in
                   DocumentEditor's default (body) slot, ahead of its own
                   nldd-simple-section - both land in nldd-page's body area,
                   in source order, so the banner sits above the editor. -->
              <!-- Alleen bij een actief voorstel: een mislukte review-load zet
                   geen banner meer (die viel eerder overal boven - zie de
                   watcher-failure-tak), en `docReviewLoadError` dient nu enkel
                   nog voor een mislukte Verwerpen-actie op een actieve review. -->
              <nldd-simple-section v-if="docReviewActive" width="full" padding-bottom="0">
                <nldd-banner :variant="docReviewBannerVariant" text="Voorstel uit documentconversie" :supporting-text="docReviewBannerSupportingText">
                  <nldd-button
                    v-if="docReviewActive"
                    slot="actions"
                    appearance="secondary"
                    text="Verwerpen"
                    @click="rejectDocReview"
                  ></nldd-button>
                </nldd-banner>
              </nldd-simple-section>
              <DocumentEditor ref="docEditorEl" :manager="docsMgr" @back="onDocBack" @saved="onDocSaved"></DocumentEditor>
            </nldd-page>
            <nldd-page v-else slot="main" empty landmarks="page">
              <nldd-simple-section width="full">
                <nldd-inline-dialog text="Geen document open"></nldd-inline-dialog>
              </nldd-simple-section>
            </nldd-page>
          </template>

          <!-- Main: Artikel Detail -->
          <nldd-page v-else slot="main" :empty="selectedArticle || isLawPage || lawError || articleNotFound ? undefined : true" landmarks="page" sticky-header>
            <nldd-top-title-bar
              slot="header"
              :text="isAlgemeen ? 'Algemeen' : isYaml ? 'YAML' : isVerwerkingen ? 'Verwerkingen' : (selectedArticle ? articleLabel(selectedArticle.number) : undefined)"
              :supporting-text="isLawPage || selectedArticle ? lawName : undefined"
              :back-text="lawError ? LIBRARY_HOME_BACK_TEXT : (lawName || 'Terug')"
              :collapse-anchor="isAlgemeen ? 'algemeen-titel' : isYaml ? 'yaml-titel' : isVerwerkingen ? 'verwerkingen-titel' : (selectedArticle ? 'article-titel' : undefined)"
            ></nldd-top-title-bar>

            <nldd-simple-section width="full" v-if="!selectedLawId">
              <!-- Generic: from Home you can also open a werkdocument, not just a law. -->
              <nldd-inline-dialog text="Geen selectie"></nldd-inline-dialog>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="selectedLawLoading">
              <!-- Loading takes precedence over `lawError` to avoid flashing a stale error during a refetch. -->
              <nldd-inline-dialog
                v-if="corpus.loading"
                variant="loading"
                :text="CORPUS_LOADING_TEXT"
                :supporting-text="CORPUS_LOADING_SUPPORTING_TEXT"
              ></nldd-inline-dialog>
              <nldd-activity-indicator v-else text="Artikel laden" show-text></nldd-activity-indicator>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="lawError">
              <!-- 404 = law not in active traject; give the user an exit instead of a generic error. -->
              <nldd-inline-dialog
                v-if="lawErrorIs404"
                variant="alert"
                :text="`${indexedLawName} is niet beschikbaar in dit traject`"
                supporting-text="Wissel van traject via het menu rechtsboven of ga terug naar het overzicht."
              >
                <nldd-button slot="actions" appearance="primary" text="Naar overzicht" @click="goToLibraryRoot"></nldd-button>
                <nldd-button slot="actions" appearance="secondary" text="Probeer opnieuw" @click="retryLoadLaw"></nldd-button>
              </nldd-inline-dialog>
              <nldd-inline-dialog
                v-else
                variant="alert"
                :text="`${indexedLawName} is niet geladen`"
                :supporting-text="lawErrorSupportingText"
              >
                <nldd-button slot="actions" appearance="primary" text="Probeer opnieuw" @click="retryLoadLaw"></nldd-button>
                <nldd-button slot="actions" appearance="secondary" text="Neem contact op via e-mail" :href="`mailto:${SUPPORT_EMAIL}`"></nldd-button>
              </nldd-inline-dialog>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="articleNotFound">
              <nldd-inline-dialog
                variant="alert"
                :text="`${articleLabel(selectedArticleNumber)} van ${lawName || indexedLawName} bestaat niet`"
                supporting-text="Mogelijk klopt de URL niet. Neem contact op als je verwacht dat dit artikel wel bestaat."
              >
                <nldd-button slot="actions" class="article-not-found__back-button" appearance="primary" text="Bekijk artikelen" @click="goToLawRoot"></nldd-button>
                <nldd-button slot="actions" appearance="secondary" text="Neem contact op via e-mail" :href="`mailto:${SUPPORT_EMAIL}`"></nldd-button>
              </nldd-inline-dialog>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="isAlgemeen">
              <nldd-title id="algemeen-titel" size="display-3">
                <h3>Algemeen</h3>
                <p slot="supporting-text">{{ lawName }}</p>
              </nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <!-- As wide as the article text, which nldd-rich-text centers
                   at 720px (--primitives-area-720). The title stays left,
                   as on an article. -->
              <nldd-container horizontal-alignment="center">
                <nldd-container max-width="720px">
                  <nldd-list appearance="box-tinted" accessible-label="Algemene informatie">
                    <nldd-list-item v-for="row in algemeenRows" :key="row.label">
                      <nldd-text-cell :text="row.label" width="200px"></nldd-text-cell>
                      <nldd-spacer-cell size="16"></nldd-spacer-cell>
                      <nldd-text-cell :text="row.value" horizontal-alignment="right"></nldd-text-cell>
                    </nldd-list-item>
                  </nldd-list>
                  <template v-if="algemeenLinks.length">
                    <nldd-spacer size="24"></nldd-spacer>
                    <nldd-title size="display-4">
                      <h4>Bronnen</h4>
                    </nldd-title>
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-list appearance="simple" accessible-label="Bronnen">
                      <nldd-list-item
                        v-for="link in algemeenLinks"
                        :key="link.key"
                        :data-testid="`algemeen-link-${link.key}`"
                        size="md"
                        :href="link.href"
                        target="_blank"
                      >
                        <nldd-text-cell :text="link.text" :supporting-text="link.supportingText"></nldd-text-cell>
                        <nldd-spacer-cell size="8"></nldd-spacer-cell>
                        <nldd-icon-cell size="20">
                          <nldd-icon icon="external-link"></nldd-icon>
                        </nldd-icon-cell>
                      </nldd-list-item>
                    </nldd-list>
                  </template>
                  <template v-if="algemeenLegalBasis.length">
                    <nldd-spacer size="24"></nldd-spacer>
                    <nldd-title size="display-4">
                      <h4>Grondslag</h4>
                    </nldd-title>
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-list appearance="simple">
                      <nldd-list-item
                        v-for="basis in algemeenLegalBasis"
                        :key="`${basis.law_id}-${basis.article}`"
                        size="md"
                        button
                        @click="selectLawArticle(basis.law_id, basis.article)"
                      >
                        <nldd-text-cell
                          :text="basis.article ? articleLabel(basis.article) : humanizeLawId(basis.law_id)"
                          :supporting-text="basis.description || (basis.article ? humanizeLawId(basis.law_id) : undefined)"
                        ></nldd-text-cell>
                        <nldd-spacer-cell size="8"></nldd-spacer-cell>
                        <nldd-icon-cell size="20">
                          <nldd-icon icon="chevron-right"></nldd-icon>
                        </nldd-icon-cell>
                      </nldd-list-item>
                    </nldd-list>
                  </template>
                </nldd-container>
              </nldd-container>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="isVerwerkingen">
              <nldd-title id="verwerkingen-titel" size="display-3">
                <h3>Verwerkingen</h3>
                <p slot="supporting-text">{{ lawName }}</p>
              </nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <!-- As wide as Algemeen: centered at the 720px of the article
                   text, with the title left. -->
              <nldd-container horizontal-alignment="center">
                <nldd-container max-width="720px">
                  <RunsListPane
                    :traject-ref="activeTrajectRef"
                    :law-id="selectedLawId"
                    :bwb-id="selectedLawBwbId"
                    @select="openRunId = $event"
                  ></RunsListPane>
                </nldd-container>
              </nldd-container>
              <RunDetailSheet
                :job-id="openRunId"
                :law-name="lawName"
                :traject-ref="activeTrajectRef"
                @close="openRunId = null"
                @open-tasks="goToRunTasks"
              ></RunDetailSheet>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="isYaml">
              <nldd-title id="yaml-titel" size="display-3">
                <h3>YAML</h3>
                <p slot="supporting-text">{{ lawName }}</p>
              </nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-code-viewer data-testid="law-yaml" language="yaml">{{ selectedLawText }}</nldd-code-viewer>
            </nldd-simple-section>
            <nldd-simple-section width="full" v-else-if="!selectedArticle">
              <nldd-inline-dialog text="Selecteer een artikel"></nldd-inline-dialog>
            </nldd-simple-section>
            <template v-else>
              <nldd-simple-section width="full">
                <nldd-title id="article-titel" size="display-3">
                  <h3>{{ articleLabel(selectedArticle.number) }}</h3>
                  <p slot="supporting-text">{{ lawName }}</p>
                </nldd-title>
                <nldd-spacer size="16"></nldd-spacer>
                <template v-if="!activeTrajectRef && lawEntry?.enriched">
                  <nldd-banner
                    data-testid="example-banner"
                    variant="accent"
                    size="sm"
                    text="Voorbeeld, niet vastgesteld"
                    :supporting-text="exampleSupportingText"
                  ></nldd-banner>
                  <nldd-spacer size="16"></nldd-spacer>
                </template>
                <template v-else-if="otherEnrichedVersion">
                  <nldd-banner
                    data-testid="other-version-banner"
                    size="sm"
                    text="Een andere versie heeft een machineversie"
                    :supporting-text="`Deze versie heeft alleen de wettekst. De versie van ${otherEnrichedVersion} heeft ook een machineversie.`"
                  ></nldd-banner>
                  <nldd-spacer size="16"></nldd-spacer>
                </template>
                <nldd-toolbar>
                  <nldd-toolbar-item v-if="showMachineViews" slot="start" :priority="1">
                    <nldd-tab-bar size="md" accessible-label="Weergave" @tab-change="onDetailTabChange">
                      <nldd-tab-bar-item
                        v-for="v in DETAIL_VIEWS"
                        :key="v.key"
                        :data-view="v.key"
                        :current="detailView === v.key || undefined"
                        :text="v.label"
                      ></nldd-tab-bar-item>
                    </nldd-tab-bar>
                    <nldd-menu-group slot="overflow" text="Weergave">
                      <nldd-menu-item
                        v-for="v in DETAIL_VIEWS"
                        :key="`overflow-${v.key}`"
                        type="radio"
                        :text="v.label"
                        :selected="detailView === v.key || undefined"
                        @select="detailView = v.key"
                      ></nldd-menu-item>
                    </nldd-menu-group>
                  </nldd-toolbar-item>
                  <nldd-toolbar-item slot="end">
                    <nldd-button ref="editButton" v-if="selectedLawId" appearance="secondary" text="Bewerken" :href="authenticated ? editLawHref : undefined" @click.prevent="onEditClick" @pointerdown.capture="onLoginTriggerPointerdown"></nldd-button>
                    <nldd-menu-item v-if="selectedLawId" slot="overflow" icon="edit" text="Bewerken" @select="onEditOverflow"></nldd-menu-item>
                  </nldd-toolbar-item>
                </nldd-toolbar>
                <nldd-spacer size="24"></nldd-spacer>
                <KeepAlive>
                  <ArticleText v-if="shownDetailView === 'tekst'" :article="selectedArticle" centered />
                  <MachineReadable v-else-if="shownDetailView === 'machine'" :article="selectedArticle" :can-create="!!selectedLawId" :can-enrich="canEnrich" :needs="enrichNeeds" :enriching="isEnriching" :review-ready="reviewReady" :review-article="reviewArticleForPane" :create-href="authenticated ? editLawHref : undefined" @create-mr="openEditor" @enrich="enrichSelectedLaw" @view-tasks="openTasksForLaw" @review="openReviewForLaw" @open-action="activeAction = $event" />
                  <YamlView v-else-if="shownDetailView === 'yaml'" :article="selectedArticle" :can-create="!!selectedLawId" :can-enrich="canEnrich" :needs="enrichNeeds" :enriching="isEnriching" :review-ready="reviewReady" :review-article="reviewArticleForPane" :create-href="authenticated ? editLawHref : undefined" @create-mr="openEditor" @enrich="enrichSelectedLaw" @view-tasks="openTasksForLaw" @review="openReviewForLaw" />
                </KeepAlive>
              </nldd-simple-section>
            </template>
          </nldd-page>

        </nldd-navigation-split-view>
  <!-- Overlays teleported to body: as light-DOM siblings of the split view they
       would be slotted into the main pane and pick up its ::slotted flex-grow,
       stealing height from the pane content (a short page's sticky footer then
       floats mid-screen in document-scroll mode). -->
  <Teleport to="body">
    <!-- LibraryApp is a read-only browser; ActionSheet is mounted without editable
         so the output field is hidden and the footer button just closes the sheet. -->
    <ActionSheet :action="activeAction" :article="selectedArticle" :editable="false" @close="activeAction = null" @save="activeAction = null" @edit="editInEditor" />
    <SearchPopover
      ref="searchPopoverRef"
      @select-law="(lawId) => selectLaw(lawId, true)"
    />
    <AddLawSheet
      ref="addLawSheetRef"
      :traject-law-ids="trajectLawIds"
      @promoted="onLawPromoted"
      @finished-after-close="onAddFinishedAfterClose"
      @upload-requested="onLawUpload"
    />
    <EndedLawDialog ref="endedLawDialog" />
    <InviteMembersSheet ref="inviteMembersSheetRef" :traject-id="activeTraject?.id" />
    <EnrichSheet
      ref="enrichSheetRef"
      :article-number="isLawPage ? null : selectedArticleNumber"
      :request="requestEnrich"
      :article-model="isLawPage ? undefined : selectedArticle?.machine_readable"
      :load-readers="loadReaders"
      :traject-provider="activeTraject?.enrich_provider"
    />
    <TrajectStructureSheet
      :traject-ref="activeTrajectRef"
      :open="isStructureCheck"
      @close="closeStructureCheck"
    />
  </Teleport>
  <!-- Unsaved-changes guard for in-view werkdocument navigation. -->
  <Teleport to="body">
    <nldd-modal-dialog
      ref="docNavGuardEl"
      variant="alert"
      text="Niet-opgeslagen wijzigingen"
      :supporting-text="docNavGuardText"
      @close="cancelDocLeave"
    >
      <nldd-button slot="actions" appearance="primary" text="Blijf document bewerken" @click="cancelDocLeave"></nldd-button>
      <nldd-button slot="actions" appearance="secondary" text="Sla wijzigingen op en sluit" :loading="docSaving || undefined" @click="saveDocAndLeave"></nldd-button>
      <nldd-button slot="actions" appearance="destructive" text="Negeer wijzigingen en sluit" @click="confirmDocLeave"></nldd-button>
    </nldd-modal-dialog>
  </Teleport>

  <!-- Tussen kiezen en versturen: wat er met dit bestand gaat gebeuren, en (waar
       er te kiezen valt) of AI mee mag doen. -->
  <UploadConfirmDialog
    :file="pendingDocUpload"
    @confirm="confirmDocUpload"
    @cancel="cancelDocUpload"
  />

  <Teleport to="body">
    <nldd-modal-dialog
      ref="uploadErrorModalEl"
      variant="alert"
      text="Uploaden mislukt"
      :supporting-text="docUploadError || ''"
      @close="dismissUploadError"
    >
      <nldd-button slot="actions" appearance="primary" text="Sluit" @click="dismissUploadError"></nldd-button>
      <nldd-button v-if="docUploadRetryable" slot="actions" appearance="secondary" text="Probeer opnieuw" @click="retryUpload"></nldd-button>
    </nldd-modal-dialog>
  </Teleport>

  <Teleport to="body">
    <nldd-modal-dialog
      ref="lawUploadErrorModalEl"
      variant="alert"
      text="Uploaden mislukt"
      :supporting-text="lawUploadError || ''"
      @close="dismissLawUploadError"
    >
      <nldd-button slot="actions" appearance="primary" text="Sluit" @click="dismissLawUploadError"></nldd-button>
      <nldd-button v-if="lawUploadRetryable" slot="actions" appearance="secondary" text="Probeer opnieuw" @click="retryLawUpload"></nldd-button>
    </nldd-modal-dialog>
  </Teleport>

  <nldd-notification
    v-if="jobCancelError"
    variant="critical"
    text="Annuleren mislukt"
    :supporting-text="`De conversie loopt door op de achtergrond. ${jobCancelError}`"
    @dismiss="dismissJobCancelError"
  ></nldd-notification>
</template>

<style>
/* Unscoped on purpose: nldd-navigation-split-view is a custom element
   with its own shadow root, but the `.full-stack` class is reflected on
   the host element from light-DOM space, so a scoped selector here
   wouldn't match any longer than the scoping attribute the Vue compiler
   would inject. The class name is namespaced (`article-not-found__…`)
   to make accidental collisions outside this view unlikely.

   "Bekijk artikelen" alleen tonen wanneer de artikelenlijst niet naast
   de main pane zichtbaar is (full-stack mode = single pane op mobile). */
nldd-navigation-split-view:not(.full-stack) .article-not-found__back-button {
  display: none;
}

/* The conversion-job view's back item, shown only once the split-view pane
   drops its hide-back state (the document list is stacked away). Same signal
   nldd-top-title-bar and DocumentEditor's own back item use; the pane sets
   --context-back-button-display: none while the list is visible.
   :not([hidden]) yields to the toolbar's own overflow hiding. */
.job-back:not([hidden]) {
  display: var(--context-back-button-display, inline-flex);
}

</style>

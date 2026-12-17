<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { NLDDTextField } from '@nldd/design-system/text-field';
import type { CreateTrajectRequest } from '../stores/trajects';
import { useGithubAuth } from '../composables/useGithubAuth';
import {
  CENTRAL_CORPUS,
  DEFAULT_REPO_PATH,
  checkAnswers,
  checkBlocker,
  fetchCorpusCheck,
  fetchRepoOptions,
  nameFromBranch,
  parseCorpusChoice,
  readDraft,
  saveDraft,
  sortBranches,
} from '../lib/corpusChoice';
import type { CorpusCheck, CorpusCheckRequest, CreateDraft, RepoOptions } from '../lib/corpusChoice';

// Gedeeld aanmaakformulier voor een traject - gebruikt door de
// TrajectMenu-sheet, de MobileTrajectSheet en de /editor/nieuw-traject-pagina.
// Het formulier bezit de velden, de keuze van het corpus en de controle
// daarvan; de host bezit de submit-afhandeling en luistert op `submit`. De
// host valideert via `buildPayload()` (exposed) en krijgt `{ payload }` of
// `{ error }` terug; `reset()` maakt de velden leeg.
withDefaults(
  defineProps<{
    // Foutmelding van de host (validatie of mislukte create).
    error?: string | null;
    // Create-call onderweg: toont de busy-regel en blokkeert de knop.
    busy?: boolean;
  }>(),
  { error: null, busy: false },
);

const emit = defineEmits<{ submit: [] }>();

/** What buildPayload() hands the host: a request body, or a validation error. */
type BuildPayloadResult =
  | { payload: CreateTrajectRequest; error?: undefined }
  | { payload?: undefined; error: string };

/** Wait after the last keystroke in the branch or path field before checking. */
const CHECK_DEBOUNCE_MS = 800;
/** Refused versions listed by name; the rest are counted. */
const MAX_LISTED_FAILURES = 5;
const CENTRAL_LABEL = `Centraal corpus (${CENTRAL_CORPUS})`;
const EMPTY_IMPORT_TEXT = 'Deze repository is nog leeg. Er is dus geen branch om te importeren.';
const CENTRAL_IMPORT_TEXT = 'Het centrale corpus kun je niet importeren. Kies een eigen repository.';

function emptyForm(): CreateDraft {
  // Nothing is preselected: the corpus is a deliberate choice.
  return {
    mode: 'new',
    name: '',
    description: '',
    corpusText: '',
    advanced: false,
    baseBranch: '',
    branch: '',
    repoPath: DEFAULT_REPO_PATH,
  };
}

const form = ref<CreateDraft>(emptyForm());
const importing = computed(() => form.value.mode === 'import');
const nameFieldEl = ref<NLDDTextField | null>(null);
const { connect } = useGithubAuth();

const choice = computed(() => parseCorpusChoice(form.value.corpusText));

// --- Repository options -----------------------------------------------------

const options = ref<RepoOptions | null>(null);
const optionsLoading = ref(false);
let optionsRequested = false;

/** Load the repositories once, when the form is first shown or used. */
async function loadOptions(): Promise<void> {
  if (optionsRequested) return;
  optionsRequested = true;
  optionsLoading.value = true;
  try {
    options.value = await fetchRepoOptions();
  } catch {
    options.value = {
      link: 'linked',
      repos: [],
      complete: false,
      error: 'De lijst met repositories kon niet worden opgehaald.',
    };
  } finally {
    optionsLoading.value = false;
  }
}

const likelyRepos = computed(() => (options.value?.repos ?? []).filter((r) => r.likely_corpus));
const otherRepos = computed(() => (options.value?.repos ?? []).filter((r) => !r.likely_corpus));

const linkMissing = computed(
  () => options.value?.link === 'missing' || options.value?.link === 'expired',
);

// --- The check --------------------------------------------------------------

/** The check request the current values make, or null for no repository. */
const checkRequest = computed<CorpusCheckRequest | null>(() => {
  const c = choice.value;
  if (c.kind !== 'repo') return null;
  // Importing checks the chosen branch; until there is one, only the
  // repository, for its list of branches.
  const base = (importing.value ? form.value.branch : form.value.baseBranch).trim();
  return {
    repo_owner: c.owner,
    repo_name: c.name,
    ...(base ? { base_branch: base } : {}),
    repo_path: form.value.repoPath.trim().replace(/^\/+|\/+$/g, ''),
  };
});

const latestCheck = ref<CorpusCheck | null>(null);
const checking = ref(false);
let checkSeq = 0;
let checkTimer: ReturnType<typeof setTimeout> | null = null;
let checkAbort: AbortController | null = null;

/** The latest check, only when it answers the values on screen now. */
const currentCheck = computed<CorpusCheck | null>(() => {
  const req = checkRequest.value;
  const check = latestCheck.value;
  return req && check && checkAnswers(check, req) ? check : null;
});

async function runCheck(): Promise<void> {
  const req = checkRequest.value;
  const seq = ++checkSeq;
  if (!req) {
    checking.value = false;
    return;
  }
  checking.value = true;
  checkAbort = new AbortController();
  const result = await fetchCorpusCheck(req, checkAbort.signal);
  // A newer choice was made meanwhile: this answer is not about it.
  if (result === null || seq !== checkSeq) return;
  latestCheck.value = result;
  if (result.status === 'ready' || result.status === 'empty') {
    repoBranches.value = {
      repo: `${result.repo_owner}/${result.repo_name}`,
      names: result.status === 'ready' ? result.branches : [],
      empty: result.status === 'empty',
    };
  }
  checking.value = false;
}

/**
 * The branches the last check of a repository listed. Kept apart from the
 * check itself, so the list stays while one branch is being checked.
 */
const repoBranches = ref<{ repo: string; names: string[]; empty: boolean } | null>(null);

const currentRepoBranches = computed(() => {
  const c = choice.value;
  const known = repoBranches.value;
  return c.kind === 'repo' && known?.repo === `${c.owner}/${c.name}` ? known : null;
});

const branchOptions = computed(() => sortBranches(currentRepoBranches.value?.names ?? []));

/** Stop a pending or running check; its answer would be about older values. */
function cancelCheck(): void {
  if (checkTimer) clearTimeout(checkTimer);
  checkTimer = null;
  checkAbort?.abort();
  checkAbort = null;
}

function scheduleCheck(delay: number): void {
  cancelCheck();
  // Invalidate a check in flight right away, not only when the timer fires.
  checkSeq += 1;
  checking.value = checkRequest.value !== null;
  checkTimer = setTimeout(() => {
    checkTimer = null;
    void runCheck();
  }, delay);
}

watch(
  () => (choice.value.kind === 'repo' ? `${choice.value.owner}/${choice.value.name}` : ''),
  () => scheduleCheck(0),
);
watch(
  () => [form.value.baseBranch.trim(), form.value.repoPath.trim()],
  () => {
    if (choice.value.kind === 'repo') scheduleCheck(CHECK_DEBOUNCE_MS);
  },
);
// The branch and the mode are chosen, not typed letter by letter.
watch(
  () => [form.value.mode, form.value.branch.trim()],
  () => {
    if (choice.value.kind === 'repo') scheduleCheck(0);
  },
);
// Name the traject after the branch, unless the name is the user's own.
watch(
  () => form.value.branch,
  (branch, previous) => {
    const name = form.value.name.trim();
    if (name === '' || name === nameFromBranch(previous)) form.value.name = nameFromBranch(branch);
  },
);

onBeforeUnmount(cancelCheck);

/** Until a branch is chosen, an import's check is about the repository only. */
const importWithoutBranch = computed(() => importing.value && form.value.branch.trim() === '');

const readyCheck = computed(() =>
  currentCheck.value?.status === 'ready' && !importWithoutBranch.value ? currentCheck.value : null,
);
const emptyCheck = computed(() =>
  currentCheck.value?.status === 'empty' && !importing.value ? currentCheck.value : null,
);
const blocker = computed(() => {
  if (importing.value && (currentRepoBranches.value?.empty || currentCheck.value?.status === 'empty')) {
    return EMPTY_IMPORT_TEXT;
  }
  return currentCheck.value ? checkBlocker(currentCheck.value) : null;
});
const unavailableMessage = computed(() =>
  currentCheck.value?.status === 'unavailable' ? currentCheck.value.message : null,
);

/** Whatever this traject does is visible to everyone. */
const isPublic = computed(() => {
  const c = choice.value;
  if (c.kind === 'central') return !importing.value;
  if (c.kind !== 'repo') return false;
  const check = currentCheck.value;
  if (check && (check.status === 'ready' || check.status === 'empty')) return !check.private;
  const option = options.value?.repos.find(
    (r) => r.owner.toLowerCase() === c.owner.toLowerCase() && r.name.toLowerCase() === c.name.toLowerCase(),
  );
  return option ? !option.private : false;
});

/** A typed repository whose visibility the check could not establish. */
const visibilityUnknown = computed(() => {
  const c = choice.value;
  if (c.kind !== 'repo' || currentCheck.value?.status !== 'unavailable') return false;
  return !options.value?.repos.some(
    (r) => r.owner.toLowerCase() === c.owner.toLowerCase() && r.name.toLowerCase() === c.name.toLowerCase(),
  );
});

const repoPath = computed(() => form.value.repoPath.trim().replace(/^\/+|\/+$/g, ''));
const pathLabel = computed(() => repoPath.value || 'de hoofdmap');

function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

const readySummary = computed(() => {
  const r = readyCheck.value;
  if (!r) return '';
  return `${plural(r.regelwerken, 'regelwerk', 'regelwerken')} met ${plural(r.versions, 'versie', 'versies')} gevonden in ${pathLabel.value}, op branch ${r.checked_branch}.`;
});

const readyDetails = computed(() => {
  const r = readyCheck.value;
  if (!r) return '';
  const parts: string[] = [];
  if (r.failures.length > 0) {
    parts.push(
      `${plural(r.failures.length, 'versie kan', 'versies kunnen')} niet worden uitgevoerd. Je kunt het traject toch aanmaken.`,
    );
  }
  if (!r.complete) {
    parts.push(
      `Niet alles is gecontroleerd: ${r.checked} van de ${r.versions} versies. Er kunnen dus meer versies zijn die niet kunnen worden uitgevoerd.`,
    );
  }
  return parts.join(' ');
});

const suggestedPathLabel = computed(() => {
  const p = readyCheck.value?.suggested_path;
  if (p === undefined) return null;
  return p === '' ? 'de hoofdmap' : p;
});
const suggestedPathButton = computed(() => {
  const p = readyCheck.value?.suggested_path;
  if (p === undefined) return null;
  return p === '' ? 'Gebruik de hoofdmap' : `Gebruik map ${p}`;
});

const listedFailures = computed(() => readyCheck.value?.failures.slice(0, MAX_LISTED_FAILURES) ?? []);
const unlistedFailures = computed(
  () => (readyCheck.value?.failures.length ?? 0) - listedFailures.value.length,
);

const emptySetupText = computed(() => {
  const e = emptyCheck.value;
  if (!e) return '';
  const what = repoPath.value ? `een README en de map ${repoPath.value}` : 'een README';
  return `Bij het aanmaken van het traject zet de editor er met jouw GitHub-account ${what} in, op branch ${e.default_branch}.`;
});

function useSuggestedPath(): void {
  const p = readyCheck.value?.suggested_path;
  if (p === undefined) return;
  form.value.repoPath = p;
  form.value.advanced = true;
}

/**
 * The text in the corpus field. The combo box derives it from a menu option
 * only when that option exists at the moment the value is set, so a restored
 * draft would show an empty field.
 */
const corpusLabel = computed(() =>
  form.value.corpusText === CENTRAL_CORPUS ? CENTRAL_LABEL : form.value.corpusText,
);

const corpusHelp = computed(() => {
  if (optionsLoading.value) return 'Je repositories worden opgehaald…';
  if (options.value && !options.value.complete && !options.value.error) {
    return 'Niet al je repositories staan in de lijst. Staat de jouwe er niet bij, typ dan eigenaar/naam.';
  }
  return importing.value
    ? 'Kies een repository waarin je mag schrijven, of typ eigenaar/naam.'
    : 'Kies een repository waarin je mag schrijven, typ eigenaar/naam, of kies onderaan het centrale corpus.';
});

/** The way out of a missing link or list; the central corpus only for a new traject. */
const typeOrCentral = computed(() =>
  importing.value ? 'Je kunt ook eigenaar/naam typen.' : 'Je kunt ook eigenaar/naam typen, of het centrale corpus kiezen.',
);

const branchPlaceholder = computed(() =>
  choice.value.kind === 'repo' ? 'Kies of typ een branch' : 'Kies eerst een repository',
);

// --- Draft across the GitHub connect flow ------------------------------------

function restoreDraft(): void {
  const draft = readDraft();
  if (draft) form.value = draft;
}

function connectGithub(): void {
  saveDraft({ ...form.value });
  connect();
}

// --- Host API ----------------------------------------------------------------

function reset(): void {
  form.value = emptyForm();
  latestCheck.value = null;
  repoBranches.value = null;
  checkSeq += 1;
  checking.value = false;
  restoreDraft();
  void loadOptions();
}

// The host focuses the first field once the sheet/page has opened.
function focus(): void {
  void loadOptions();
  nameFieldEl.value?.focus?.();
}

/**
 * The request body for the host to send. The draft is saved with it: a create
 * that answers 428 sends the browser to GitHub, and the trajects store clears
 * the draft once a create succeeds.
 */
function buildPayload(): BuildPayloadResult {
  const result = payloadFromForm();
  if (result.payload) saveDraft({ ...form.value });
  return result;
}

function payloadFromForm(): BuildPayloadResult {
  const name = form.value.name.trim();
  if (!name) return { error: 'Naam is verplicht' };
  const base = { name, description: form.value.description };
  const c = choice.value;
  switch (c.kind) {
    case 'none':
      return {
        error: importing.value
          ? 'Kies de repository met de branch die je wilt importeren.'
          : 'Kies een corpus: een repository of het centrale corpus.',
      };
    case 'invalid':
      return { error: 'Typ de repository als eigenaar/naam, bijvoorbeeld mijn-organisatie/corpus.' };
    case 'central':
      if (importing.value) return { error: CENTRAL_IMPORT_TEXT };
      return { payload: { ...base, central: true } };
    case 'repo': {
      if (blocker.value) return { error: blocker.value };
      const req = checkRequest.value!; // set whenever the choice is a repo
      if (importing.value) {
        if (!req.base_branch) return { error: 'Kies de branch die je wilt importeren.' };
        return {
          payload: {
            ...base,
            repo_owner: req.repo_owner,
            repo_name: req.repo_name,
            existing_branch: req.base_branch,
            repo_path: req.repo_path,
          },
        };
      }
      return {
        payload: {
          ...base,
          repo_owner: req.repo_owner,
          repo_name: req.repo_name,
          ...(req.base_branch ? { base_branch: req.base_branch } : {}),
          repo_path: req.repo_path,
        },
      };
    }
  }
}

onMounted(restoreDraft);

defineExpose({ reset, buildPayload, focus });

// Input event handlers: NDD fields dispatch on the bare <input>/<textarea>
// element, so target.value is set; custom-element variants dispatch a custom
// event with detail.value. Read both.
type TextKey = 'name' | 'description' | 'baseBranch' | 'branch' | 'repoPath';
function bind(field: TextKey) {
  return (event: Event) =>
    (form.value[field] =
      (event as CustomEvent<{ value?: string } | null>).detail?.value ??
      (event.target as HTMLInputElement | null)?.value ??
      form.value[field]);
}

function onModeChange(event: Event): void {
  const next =
    (event as CustomEvent<{ value?: string } | null>).detail?.value ??
    (event.target as HTMLInputElement | null)?.value;
  if (next !== 'new' && next !== 'import') return;
  form.value.mode = next;
  // A name made from the branch belongs to the import only.
  const derived = nameFromBranch(form.value.branch);
  const name = form.value.name.trim();
  if (next === 'import' && name === '') form.value.name = derived;
  if (next === 'new' && name === derived) form.value.name = '';
}

function onCorpusChange(event: Event): void {
  const next =
    (event as CustomEvent<{ value?: string } | null>).detail?.value ??
    (event.target as HTMLInputElement | null)?.value ??
    '';
  // Another repository has other branches.
  if (next !== form.value.corpusText) form.value.branch = '';
  form.value.corpusText = next;
}
</script>

<template>
  <!-- User-provided form mode: Vue bezit het <form>-element. novalidate:
       validatie loopt via buildPayload, niet via de browser. -->
  <nldd-form novalidate label-alignment="right">
    <form @submit.prevent="emit('submit')">
      <nldd-form-field>
        <nldd-segmented-control
          data-testid="traject-mode"
          size="md"
          width="full"
          accessible-label="Nieuw of bestaand traject"
          :value="form.mode"
          @change="onModeChange"
        >
          <nldd-segmented-control-item value="new" text="Nieuw traject"></nldd-segmented-control-item>
          <nldd-segmented-control-item value="import" text="Bestaand traject importeren"></nldd-segmented-control-item>
        </nldd-segmented-control>
      </nldd-form-field>

      <!-- Een nieuw traject begint bij de naam; een import bij de repository
           en de branch, waar de naam uit volgt. -->
      <template v-if="!importing">
        <nldd-form-field label="Naam">
          <nldd-text-field
            ref="nameFieldEl"
            size="md"
            required
            :value="form.name"
            @input="bind('name')($event)"
          ></nldd-text-field>
          <nldd-form-field-help-text>Korte herkenbare titel, bijv. 'Tariefswijziging 2026'.</nldd-form-field-help-text>
        </nldd-form-field>
        <nldd-form-field label="Beschrijving" optional>
          <nldd-multi-line-text-field
            size="md"
            resize="auto"
            :value="form.description"
            @input="bind('description')($event)"
          ></nldd-multi-line-text-field>
          <nldd-form-field-help-text>Bijvoorbeeld de reden van dit traject of welke wetten of onderwerpen onder dit traject vallen.</nldd-form-field-help-text>
        </nldd-form-field>
      </template>

      <nldd-form-field label="Corpus">
        <nldd-combo-box
          data-testid="corpus-choice"
          allow-custom
          no-spellcheck
          required
          placeholder="Zoek een repository of typ eigenaar/naam"
          :value="form.corpusText"
          :text="corpusLabel"
          @change="onCorpusChange"
          @focusin="loadOptions"
        >
          <nldd-menu>
            <nldd-menu-item
              v-for="r in likelyRepos"
              :key="`l-${r.owner}/${r.name}`"
              :text="`${r.owner}/${r.name}`"
              :value="`${r.owner}/${r.name}`"
              :details="r.private ? 'Besloten' : 'Openbaar'"
            ></nldd-menu-item>
            <nldd-menu-divider v-if="likelyRepos.length && otherRepos.length"></nldd-menu-divider>
            <nldd-menu-item
              v-for="r in otherRepos"
              :key="`o-${r.owner}/${r.name}`"
              :text="`${r.owner}/${r.name}`"
              :value="`${r.owner}/${r.name}`"
              :details="r.private ? 'Besloten' : 'Openbaar'"
            ></nldd-menu-item>
            <nldd-menu-divider v-if="!importing && (likelyRepos.length || otherRepos.length)"></nldd-menu-divider>
            <nldd-menu-item
              v-if="!importing"
              data-testid="corpus-central"
              :text="CENTRAL_LABEL"
              :value="CENTRAL_CORPUS"
              details="Openbaar"
            ></nldd-menu-item>
          </nldd-menu>
        </nldd-combo-box>
        <nldd-form-field-help-text>{{ corpusHelp }}</nldd-form-field-help-text>
      </nldd-form-field>

      <nldd-form-field v-if="choice.kind !== 'central' && (linkMissing || options?.error)">
        <nldd-banner
          v-if="linkMissing"
          data-testid="corpus-link"
          variant="accent"
          size="sm"
          :text="options?.link === 'expired' ? 'Je GitHub-koppeling is verlopen' : 'Je GitHub-account is niet gekoppeld'"
          :supporting-text="`Koppel je account om je eigen repositories te kiezen. ${typeOrCentral}`"
        >
          <nldd-button slot="actions" text="GitHub-account koppelen" @click="connectGithub"></nldd-button>
        </nldd-banner>
        <nldd-banner
          v-else
          data-testid="corpus-list-error"
          size="sm"
          :text="options?.error"
          :supporting-text="importing ? 'Typ eigenaar/naam van de repository.' : 'Typ eigenaar/naam van de repository, of kies het centrale corpus.'"
        ></nldd-banner>
      </nldd-form-field>

      <nldd-form-field v-if="isPublic">
        <nldd-banner
          data-testid="corpus-public"
          variant="warning"
          size="sm"
          text="Dit corpus is openbaar"
          supporting-text="Wat je in dit traject bewerkt, is voor iedereen te zien."
        ></nldd-banner>
      </nldd-form-field>

      <nldd-form-field v-if="importing && choice.kind === 'central'">
        <nldd-banner
          data-testid="import-central"
          variant="critical"
          size="sm"
          :text="CENTRAL_IMPORT_TEXT"
        ></nldd-banner>
      </nldd-form-field>
      <nldd-form-field v-else-if="choice.kind === 'central'">
        <nldd-rich-text>
          <p>
            Bewerkingen in dit traject gaan naar een eigen branch op
            <code>{{ CENTRAL_CORPUS }}</code> (basis: <code>development</code>).
            Commits verschijnen onder je eigen naam.
          </p>
        </nldd-rich-text>
      </nldd-form-field>

      <nldd-form-field v-if="importing" label="Branch">
        <nldd-combo-box
          data-testid="branch-choice"
          allow-custom
          no-spellcheck
          required
          :placeholder="branchPlaceholder"
          :value="form.branch"
          :text="form.branch"
          @change="bind('branch')($event)"
        >
          <nldd-menu>
            <nldd-menu-item
              v-for="b in branchOptions"
              :key="b"
              :text="b"
              :value="b"
            ></nldd-menu-item>
          </nldd-menu>
        </nldd-combo-box>
        <nldd-form-field-help-text data-testid="branch-help">De editor slaat je wijzigingen direct op deze branch op; er komt geen nieuwe branch bij. Werk je ook in een eigen kloon van de repository, haal dan eerst de wijzigingen op (git pull). Bij het opslaan schrijft de editor het bestand opnieuw weg, waardoor commentaar met # verdwijnt.</nldd-form-field-help-text>
      </nldd-form-field>

      <template v-if="choice.kind === 'repo'">
        <nldd-form-field v-if="checking">
          <nldd-activity-indicator
            data-testid="corpus-checking"
            show-text
            text="De repository wordt gecontroleerd…"
          ></nldd-activity-indicator>
        </nldd-form-field>
        <nldd-form-field v-else-if="blocker">
          <nldd-banner data-testid="corpus-blocked" variant="critical" size="sm" :text="blocker">
            <nldd-button
              v-if="currentCheck?.status === 'needs_link' || (emptyCheck && emptyCheck.setup_link !== 'linked')"
              slot="actions"
              text="GitHub-account koppelen"
              @click="connectGithub"
            ></nldd-button>
          </nldd-banner>
        </nldd-form-field>
        <nldd-form-field v-else-if="emptyCheck">
          <nldd-banner
            data-testid="corpus-empty"
            variant="accent"
            size="sm"
            text="Deze repository is nog leeg"
            :supporting-text="emptySetupText"
          ></nldd-banner>
        </nldd-form-field>
        <nldd-form-field v-else-if="unavailableMessage">
          <nldd-banner
            data-testid="corpus-unavailable"
            size="sm"
            text="De repository is niet gecontroleerd"
            :supporting-text="`${unavailableMessage}${visibilityUnknown ? ' Daardoor is ook niet bekend of de repository openbaar is.' : ''} Je kunt het traject toch aanmaken; dan wordt de repository opnieuw gecontroleerd.`"
          >
            <nldd-button slot="actions" text="Opnieuw controleren" @click="scheduleCheck(0)"></nldd-button>
          </nldd-banner>
        </nldd-form-field>
        <nldd-form-field v-else-if="readyCheck">
          <nldd-banner
            v-if="readyCheck.versions === 0"
            data-testid="corpus-nothing-found"
            size="sm"
            :text="`Geen regelwerken gevonden in ${pathLabel}`"
            :supporting-text="suggestedPathLabel !== null ? `Er staan wel regelwerken in ${suggestedPathLabel}.` : 'Je kunt het traject aanmaken en er regelwerken aan toevoegen.'"
          >
            <nldd-button
              v-if="suggestedPathButton !== null"
              slot="actions"
              :text="suggestedPathButton"
              @click="useSuggestedPath"
            ></nldd-button>
          </nldd-banner>
          <nldd-banner
            v-else
            data-testid="corpus-ready"
            :variant="readyCheck.failures.length || !readyCheck.complete ? 'warning' : 'success'"
            size="sm"
            :text="readySummary"
            :supporting-text="readyDetails || undefined"
          >
            <nldd-rich-text v-if="readyCheck.failures.length">
              <ul>
                <li v-for="f in listedFailures" :key="f.path">
                  <code>{{ f.path }}</code>: {{ f.reason }}
                </li>
              </ul>
              <p v-if="unlistedFailures > 0" data-testid="corpus-more-failures">
                en nog {{ unlistedFailures }} andere
              </p>
            </nldd-rich-text>
          </nldd-banner>
        </nldd-form-field>

        <nldd-form-field>
          <nldd-switch-field
            label="Geavanceerd"
            :checked="form.advanced ? true : undefined"
            @change="form.advanced = Boolean($event.detail?.checked)"
          ></nldd-switch-field>
        </nldd-form-field>
        <template v-if="form.advanced">
          <nldd-form-field v-if="!importing" label="Basisbranch" optional>
            <nldd-combo-box
              allow-custom
              no-spellcheck
              :placeholder="readyCheck ? `Standaard: ${readyCheck.default_branch}` : 'Standaardbranch van de repository'"
              :value="form.baseBranch"
              :text="form.baseBranch"
              @change="bind('baseBranch')($event)"
            >
              <nldd-menu>
                <nldd-menu-item
                  v-for="b in readyCheck?.branches ?? []"
                  :key="b"
                  :text="b"
                  :value="b"
                ></nldd-menu-item>
              </nldd-menu>
            </nldd-combo-box>
            <nldd-form-field-help-text>De branch waar de traject-branch van afsplitst. Laat leeg voor de standaardbranch.</nldd-form-field-help-text>
          </nldd-form-field>
          <nldd-form-field label="Map met regelwerken" optional>
            <nldd-text-field
              size="md"
              no-spellcheck
              :value="form.repoPath"
              @input="bind('repoPath')($event)"
            ></nldd-text-field>
            <nldd-form-field-help-text>Standaard {{ DEFAULT_REPO_PATH }}. Laat leeg voor de hoofdmap van de repository.</nldd-form-field-help-text>
          </nldd-form-field>
        </template>
      </template>

      <template v-if="importing">
        <nldd-form-field label="Naam">
          <nldd-text-field
            ref="nameFieldEl"
            size="md"
            required
            :value="form.name"
            @input="bind('name')($event)"
          ></nldd-text-field>
          <nldd-form-field-help-text>Korte herkenbare titel, bijv. 'Tariefswijziging 2026'.</nldd-form-field-help-text>
        </nldd-form-field>
        <nldd-form-field label="Beschrijving" optional>
          <nldd-multi-line-text-field
            size="md"
            resize="auto"
            :value="form.description"
            @input="bind('description')($event)"
          ></nldd-multi-line-text-field>
          <nldd-form-field-help-text>Bijvoorbeeld de reden van dit traject of welke wetten of onderwerpen onder dit traject vallen.</nldd-form-field-help-text>
        </nldd-form-field>
      </template>

      <nldd-inline-dialog
        v-if="error"
        variant="alert"
        :text="error"
      ></nldd-inline-dialog>

      <nldd-activity-indicator
        v-if="busy"
        show-text
        :text="importing ? 'Traject wordt geïmporteerd - dit kan even duren.' : 'Traject wordt aangemaakt en branch wordt op de remote gezet - dit kan even duren.'"
      ></nldd-activity-indicator>

      <nldd-form-actions>
        <nldd-button-group width="full">
          <nldd-button
            appearance="primary"
            size="md"
            width="full"
            :text="busy ? 'Bezig…' : importing ? 'Importeer traject' : 'Maak traject aan'"
            :disabled="busy || undefined"
            @click="emit('submit')"
          ></nldd-button>
        </nldd-button-group>
      </nldd-form-actions>
    </form>
  </nldd-form>
</template>

<script setup lang="ts">
/**
 * RunDetailPane - one run of a law, in the details sheet of its Verwerkingen
 * page: its state, who started it and when, and what came of it. Reads the run
 * from the shared runs store, which RunsListPane keeps current, so a running
 * run updates here without its own poll.
 *
 * Where there is something left to do, the pane points at it: an enrichment
 * with open review tasks links to those tasks. The error of a failed run is
 * shown in full here; the list only says it failed. An enrichment or a
 * conversion that is still going can be stopped from here, after a question
 * (StopRunDialog). An enrichment that waits because its provider is held back
 * says so in its status, and can be moved to a provider that is not.
 *
 * The rows look like the table on the law's Algemeen page: label left, value
 * right, in a tinted box.
 */
import { computed, nextTick, ref, watch } from 'vue';
import { useTrajectRunsStore } from '../stores/trajectRuns';
import { useTaskActions } from '../composables/useTasks';
import StopRunDialog from './StopRunDialog.vue';
import { providerLabel } from '../lib/enrichProviders';
import {
  switchActionText,
  switchChoices,
  SWITCH_FAILED_TEXT,
  SWITCH_TOO_LATE_TEXT,
  articlesText,
  canStop,
  coverageText,
  durationText,
  formatMoment,
  isActive,
  reviewSummary,
  runStatusText,
  timesCurrentAttempt,
} from '../lib/trajectRuns';

const props = withDefaults(
  defineProps<{
    jobId?: string | null;
    /** The traject the run belongs to; without it the run cannot be stopped here. */
    trajectRef?: string | null;
  }>(),
  { jobId: null, trajectRef: null },
);

const emit = defineEmits<{
  'open-tasks': [lawId: string];
}>();

const store = useTrajectRunsStore();
const run = computed(() => store.byId(props.jobId));

interface Row {
  label: string;
  value: string;
}

/** The label of the moment a run ended, by how it ended. */
function endLabel(status: string): string {
  if (status === 'failed') return 'Mislukt';
  if (status === 'cancelled') return 'Gestopt';
  return 'Klaar';
}

const rows = computed<Row[]>(() => {
  const r = run.value;
  if (!r) return [];
  const all: Array<[string, string | null]> = [
    ['Status', runStatusText(r)],
    ['Aangevraagd door', r.requested_by_name],
    ['Aangevraagd', formatMoment(r.created_at)],
    ['Gestart', timesCurrentAttempt(r) ? formatMoment(r.started_at) : null],
    [endLabel(r.status), formatMoment(r.completed_at)],
    [isActive(r) ? 'Loopt al' : 'Duur', durationText(r)],
    ['Pogingen', r.attempts > 1 ? `${r.attempts} van ${r.max_attempts}` : null],
    ['Taalmodel', r.provider ? providerLabel(r.provider) : null],
    ['Uitvoerbare artikelen', articlesText(r)],
    ['Nieuw verrijkt', coverageText(r.coverage_score)],
    ['Conversie', r.converted_with],
    ['Beoordeling', reviewSummary(r)],
  ];
  return all
    .filter((entry): entry is [string, string] => entry[1] !== null)
    .map(([label, value]) => ({ label, value }));
});

// A failure's error is the point of opening it. On a run waiting for its next
// attempt it explains why there is a next attempt.
const showError = computed(
  () => !!run.value?.error && (run.value.status === 'failed' || run.value.status === 'pending'),
);

// Only an enrichment leaves review tasks, and it names its law by `$id`; a
// harvest carries a BWB id.
const lawId = computed(() => (run.value?.job_type === 'enrich' ? run.value.law_id : null));

// Review tasks go to whoever requested the run, and Taken shows a member only
// their own. Someone else's open proposals get a line saying whose they are,
// not a button to a list where they are not.
const othersOpen = computed(() => (run.value ? run.value.tasks_open - run.value.tasks_open_mine : 0));

// Any member may stop any member's run, as every member sees every run; the
// server checks membership and write access.
const showStop = computed(() => !!props.trajectRef && !!run.value && canStop(run.value));
const stopDialog = ref<InstanceType<typeof StopRunDialog> | null>(null);
const stopError = ref<string | null>(null);
function askStop(): void {
  if (!props.trajectRef || !run.value) return;
  stopError.value = null;
  stopDialog.value?.ask(props.trajectRef, run.value);
}
async function onStopped(): Promise<void> {
  await store.refresh();
}

// A run that waits for a held-back provider can move to one that is not. No
// question first: nothing is lost, the run has not started.
const { switchRunProvider } = useTaskActions();
const choices = computed(() => (props.trajectRef && run.value ? switchChoices(run.value) : []));
const switching = ref(false);
const switchNotice = ref<string | null>(null);
async function switchProvider(provider: string): Promise<void> {
  if (!props.trajectRef || !run.value || switching.value) return;
  switching.value = true;
  stopError.value = null;
  switchNotice.value = null;
  let refused: string | null = null;
  try {
    const outcome = await switchRunProvider(props.trajectRef, run.value.job_id, provider);
    if (!outcome.switched) refused = outcome.refusal || SWITCH_TOO_LATE_TEXT;
  } catch {
    stopError.value = SWITCH_FAILED_TEXT;
  }
  // Also when it was refused: the status then shows what the run does now.
  // Still in flight until this is back, or the button would take a second
  // click on a run that has already moved.
  try {
    await store.refresh();
  } finally {
    switching.value = false;
  }
  if (refused) {
    // After the watcher below has seen that refresh, so it does not clear the
    // notice it was the reason for.
    await nextTick();
    switchNotice.value = refused;
  }
}
// A refusal is about one run as it was: another run, or the next refresh of
// this one, takes it away.
watch(
  () => [props.jobId, store.runs] as const,
  () => {
    switchNotice.value = null;
  },
);
</script>

<template>
  <nldd-inline-dialog
    v-if="!run && store.loaded"
    text="Deze verwerking staat niet (meer) in de lijst"
    supporting-text="De lijst toont de laatste 200 verwerkingen van dit regelwerk."
  ></nldd-inline-dialog>
  <nldd-activity-indicator v-else-if="!run" text="Verwerking laden" show-text></nldd-activity-indicator>
  <template v-else>
    <nldd-list appearance="box-tinted" accessible-label="Gegevens van de verwerking">
      <nldd-list-item v-for="row in rows" :key="row.label">
        <nldd-text-cell :text="row.label" width="200px"></nldd-text-cell>
        <nldd-spacer-cell size="16"></nldd-spacer-cell>
        <nldd-text-cell :text="row.value" horizontal-alignment="right"></nldd-text-cell>
      </nldd-list-item>
    </nldd-list>

    <template v-if="showError">
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-rich-text>
        <h4>Foutmelding</h4>
        <!-- A pre keeps the line breaks of a CLI or model error. -->
        <pre>{{ run.error }}</pre>
      </nldd-rich-text>
    </template>

    <template v-if="othersOpen > 0">
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-rich-text>
        <p>
          {{ othersOpen === 1 ? '1 voorstel wacht' : `${othersOpen} voorstellen wachten` }}
          op beoordeling door {{ run.requested_by_name || 'de aanvrager' }}.
        </p>
      </nldd-rich-text>
    </template>

    <template v-if="showStop || stopError || switchNotice || choices.length > 0">
      <nldd-spacer size="24"></nldd-spacer>
      <template v-if="stopError">
        <nldd-inline-dialog variant="alert" :text="stopError"></nldd-inline-dialog>
        <nldd-spacer size="16"></nldd-spacer>
      </template>
      <template v-if="switchNotice">
        <nldd-inline-dialog data-testid="switch-notice" :text="switchNotice"></nldd-inline-dialog>
        <nldd-spacer size="16"></nldd-spacer>
      </template>
      <template v-for="option in choices" :key="option.id">
        <nldd-button
          appearance="primary"
          data-testid="switch-provider-btn"
          :text="switchActionText(option)"
          :disabled="switching || undefined"
          @click="switchProvider(option.id)"
        ></nldd-button>
        <nldd-spacer size="8"></nldd-spacer>
      </template>
      <nldd-button
        v-if="showStop"
        appearance="secondary"
        data-testid="stop-run-btn"
        :text="run.job_type === 'document_convert' ? 'Stop conversie' : 'Stop verrijking'"
        @click="askStop"
      ></nldd-button>
    </template>

    <template v-if="lawId && run.tasks_open_mine > 0">
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-button
        appearance="primary"
        :text="run.tasks_open_mine === 1 ? 'Beoordeel het open voorstel' : `Beoordeel ${run.tasks_open_mine} open voorstellen`"
        @click="emit('open-tasks', lawId)"
      ></nldd-button>
    </template>
  </template>
  <StopRunDialog v-if="showStop" ref="stopDialog" @stopped="onStopped" @failed="stopError = $event"></StopRunDialog>
</template>

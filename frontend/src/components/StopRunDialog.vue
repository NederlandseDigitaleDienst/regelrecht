<script setup lang="ts">
/**
 * StopRunDialog - asks before a run is stopped, and stops it. One dialog for
 * every place that offers to stop a run (a running job in the task list, a run
 * in its details sheet), so the question reads the same everywhere.
 *
 * The same pattern as Verwerpen in the task list: an alert modal with the safe
 * choice as primary button and the destructive one beside it. The parent opens
 * it with `ask(trajectRef, run)` and hears back through `stopped` or `failed`;
 * where a failure is shown is the parent's layout, not this dialog's.
 *
 * A queued run is cancelled at once; a running one is ended by its worker
 * within one heartbeat (30 seconds), and shows "Wordt gestopt" until then.
 */
import { computed, ref } from 'vue';
import type { NLDDModalDialog } from '@nldd/design-system/modal-dialog';
import { useTaskActions } from '../composables/useTasks';
import type { StopState } from '../composables/useTasks';

/** The fields of a run (or a running task job) this dialog reads. */
export interface StoppableRun {
  job_id: string;
  job_type: string;
}

const emit = defineEmits<{
  stopped: [state: StopState];
  failed: [message: string];
}>();

const { stopRun } = useTaskActions();
const dialog = ref<NLDDModalDialog | null>(null);
const target = ref<{ trajectRef: string; run: StoppableRun } | null>(null);

const isConversion = computed(() => target.value?.run.job_type === 'document_convert');
const question = computed(() => (isConversion.value ? 'Conversie stoppen?' : 'Verrijking stoppen?'));
const consequence = computed(() =>
  isConversion.value
    ? 'Er komt geen werkdocument, en het geüploade bestand wordt verwijderd.'
    : 'Wat de verrijking tot nu toe deed gaat verloren. Er komt geen voorstel.',
);
const stopText = computed(() => (isConversion.value ? 'Stop conversie' : 'Stop verrijking'));

function ask(trajectRef: string, run: StoppableRun): void {
  target.value = { trajectRef, run };
  dialog.value?.show();
}

function keep(): void {
  dialog.value?.hide();
  target.value = null;
}

async function confirmStop(): Promise<void> {
  dialog.value?.hide();
  const chosen = target.value;
  target.value = null;
  if (!chosen) return;
  try {
    emit('stopped', await stopRun(chosen.trajectRef, chosen.run.job_id));
  } catch {
    emit('failed', 'Stoppen is mislukt. Probeer het opnieuw.');
  }
}

defineExpose({ ask });
</script>

<template>
  <nldd-modal-dialog
    ref="dialog"
    variant="alert"
    icon="exclamation-triangle"
    :text="question"
    :supporting-text="consequence"
  >
    <nldd-button slot="actions" appearance="primary" text="Laat doorlopen" @click="keep"></nldd-button>
    <nldd-button
      slot="actions"
      appearance="destructive"
      data-testid="confirm-stop-run"
      :text="stopText"
      @click="confirmStop"
    ></nldd-button>
  </nldd-modal-dialog>
</template>

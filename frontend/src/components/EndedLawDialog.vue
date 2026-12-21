<script setup lang="ts">
/**
 * EndedLawDialog - asks whether to add a regelwerk that no longer applies, or
 * of which that could not be established. It warns and never blocks: an ended
 * regelwerk is still needed to work on an earlier period.
 */
import { computed, nextTick, onBeforeUnmount, ref } from 'vue';
import type { NLDDModalDialog } from '@nldd/design-system/modal-dialog';
import type { LawValidity } from '../composables/lawValidity';
import { formatLawDate } from '../lib/lawDate';

const dialogRef = ref<NLDDModalDialog | null>(null);
const subject = ref<{ name: string; validity: LawValidity } | null>(null);
let answer: ((add: boolean) => void) | null = null;
// Two regelwerken can be on their way in at once; each gets its own question.
let lastQuestion: Promise<unknown> = Promise.resolve();

const texts = computed(() => {
  if (!subject.value) return { title: '', body: '' };
  const { name, validity } = subject.value;
  if (validity.status !== 'ended') {
    return {
      title: 'Geldt dit regelwerk nog?',
      body: `Het is niet gelukt om na te gaan of ${name} nog geldt. Je kunt het regelwerk wel toevoegen.`,
    };
  }
  const lastDay = formatLawDate(validity.last_day);
  return {
    title: 'Dit regelwerk geldt niet meer',
    body: lastDay
      ? `${name} gold tot en met ${lastDay}. Je kunt het regelwerk nog wel toevoegen, bijvoorbeeld voor een eerdere periode.`
      : `${name} is ingetrokken.`,
  };
});

/** Resolves to whether to add the regelwerk; only asks when there is a reason to. */
async function confirm(name: string, validity: LawValidity): Promise<boolean> {
  if (validity.status !== 'ended' && validity.status !== 'unknown') return true;
  const question = lastQuestion.then(() => ask(name, validity));
  lastQuestion = question;
  return question;
}

async function ask(name: string, validity: LawValidity): Promise<boolean> {
  if (unmounted) return false;
  subject.value = { name, validity };
  const answered = new Promise<boolean>((resolve) => { answer = resolve; });
  await nextTick();
  dialogRef.value?.show?.();
  return answered;
}

function settle(add: boolean) {
  const resolve = answer;
  answer = null;
  resolve?.(add);
}

function choose(add: boolean) {
  settle(add);
  dialogRef.value?.hide?.();
}

// Nobody can answer any more, which is no yes.
let unmounted = false;
onBeforeUnmount(() => {
  unmounted = true;
  settle(false);
});

defineExpose({ confirm });
</script>

<template>
  <!-- `close` also fires on Escape, which means no. -->
  <nldd-modal-dialog
    ref="dialogRef"
    data-testid="ended-law-dialog"
    variant="alert"
    :text="texts.title"
    :supporting-text="texts.body"
    @close="settle(false)"
  >
    <nldd-button slot="actions" appearance="primary" text="Annuleer" @click="choose(false)"></nldd-button>
    <nldd-button slot="actions" appearance="secondary" text="Toch toevoegen" @click="choose(true)"></nldd-button>
  </nldd-modal-dialog>
</template>

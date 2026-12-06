<script setup lang="ts">
// The notes beside one submission, where the UI spec keeps them (`notes`):
// what employees wrote about it, oldest first, each with who wrote it and
// when, and a field to add one. A note is no part of the submission and no
// record of the chronicle: no decision rests on it, and the citizen does not
// see it. A note is never changed or removed; a later one corrects it.
import { computed, onMounted, ref } from 'vue';
import { longDate } from '../gedeeld/datum';
import { foutTekst } from '../gedeeld/http';
import type { Notitie } from '../gedeeld/types';
import { backofficeApi } from './api';

const props = defineProps<{ over: string }>();

const alle = ref<Notitie[]>([]);
const laadFout = ref('');
const tekst = ref('');
const bezig = ref(false);
const schrijfFout = ref('');

/** The plain notes about this submission, in the order they were written. */
const hier = computed(() => alle.value.filter((n) => n.over === props.over && n.soort === 'notitie'));

onMounted(async () => {
  try {
    alle.value = await backofficeApi.notities();
  } catch (e) {
    laadFout.value = foutTekst(e);
  }
});

/** Who wrote a note and when: the day of the case, and the time by the wall clock. */
function wieWanneer(n: Notitie): string {
  const tijd = new Date(n.geschreven);
  const uur = Number.isNaN(tijd.getTime()) ? '' : `, ${tijd.toLocaleTimeString('nl-NL', { hour: '2-digit', minute: '2-digit' })}`;
  return `${n.eigen ? 'U' : (n.auteur ?? 'Een medewerker')} · ${longDate(n.dag)}${uur}`;
}

/** The value a field of the design system reports, from its `input` event. */
function waarde(e: Event): string {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLTextAreaElement | null)?.value ?? '';
}

async function bewaar() {
  if (!tekst.value.trim() || bezig.value) return;
  bezig.value = true;
  schrijfFout.value = '';
  try {
    alle.value = [...alle.value, await backofficeApi.notitieSchrijven(props.over, tekst.value)];
    tekst.value = '';
  } catch (e) {
    schrijfFout.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <nldd-container>
    <nldd-title
      heading-level="4"
      size="display-5"
      text="Notities"
      supporting-text="Alleen voor medewerkers. Een notitie hoort niet bij de aanvraag en het besluit rust er niet op."
    ></nldd-title>
    <nldd-spacer size="8"></nldd-spacer>
    <nldd-inline-dialog v-if="laadFout" icon="warning" icon-color="critical" text="De notities laden niet" :supporting-text="laadFout"></nldd-inline-dialog>
    <nldd-list v-else-if="hier.length" appearance="box-base" accessible-label="Notities">
      <nldd-list-item v-for="n in hier" :key="n.nummer" size="md">
        <nldd-text-cell :text="n.tekst" :supporting-text="wieWanneer(n)"></nldd-text-cell>
      </nldd-list-item>
    </nldd-list>
    <nldd-text v-else color="secondary"><p>Nog geen notities bij deze aanvraag.</p></nldd-text>
    <nldd-spacer size="16"></nldd-spacer>
    <nldd-form-field label="Nieuwe notitie">
      <nldd-multi-line-text-field :value="tekst" rows="3" resize="auto" @input="tekst = waarde($event)"></nldd-multi-line-text-field>
    </nldd-form-field>
    <nldd-spacer size="8"></nldd-spacer>
    <nldd-inline-dialog v-if="schrijfFout" icon="warning" icon-color="critical" text="De notitie is niet bewaard" :supporting-text="schrijfFout"></nldd-inline-dialog>
    <nldd-button-group>
      <nldd-button appearance="secondary" text="Notitie bewaren" :loading="bezig || undefined" :disabled="!tekst.trim() || undefined" @click="bewaar"></nldd-button>
    </nldd-button-group>
  </nldd-container>
</template>

<script setup lang="ts">
// Where a submission stands with the decider, under its title in the work
// queue, where the UI spec has a list Te beslissen (`decide_list`,
// beslislijst.ts). Not yet before the decider, or sent back: any employee
// puts it before the decider, with advice if there is any. Before the
// decider: a decider sends it back with a reason, or decides with the button
// Besluiten above, as always. Nothing here records a decision or a record of
// the chronicle; the notes stand beside it.
import { computed, onMounted, ref } from 'vue';
import { longDate } from '../gedeeld/datum';
import { foutTekst } from '../gedeeld/http';
import type { Notitie } from '../gedeeld/types';
import { backofficeApi } from './api';
import { doorWie, inSteekproef, stapVan, TERUGGESTUURD, VOORGELEGD } from './beslislijst';

const props = defineProps<{
  over: string;
  /** Whether the account may decide: only a decider sends back. */
  beslist: boolean;
  /** The share in percent the list marks as in the sample, shown to a decider. */
  steekproef?: number;
}>();
const emit = defineEmits<{ gewijzigd: [] }>();

const notities = ref<Notitie[]>([]);
const laadFout = ref('');
const stap = computed(() => stapVan(notities.value, props.over));
const voor = computed(() => stap.value?.soort === VOORGELEGD);
const inDeSteekproef = computed(() => props.beslist && voor.value && inSteekproef(props.over, props.steekproef));

const tekst = ref('');
const terugsturen = ref(false);
const bezig = ref(false);
const schrijfFout = ref('');

onMounted(async () => {
  try {
    notities.value = await backofficeApi.notities();
  } catch (e) {
    laadFout.value = foutTekst(e);
  }
});

/** The value a field of the design system reports, from its `input` event. */
function waarde(e: Event): string {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLTextAreaElement | null)?.value ?? '';
}

/** Keep the note of `soort` with what was typed; the work queue then loads again. */
async function schrijf(soort: string) {
  if (bezig.value) return;
  bezig.value = true;
  schrijfFout.value = '';
  try {
    notities.value = [...notities.value, await backofficeApi.notitieSchrijven(props.over, tekst.value, soort)];
    tekst.value = '';
    terugsturen.value = false;
    emit('gewijzigd');
  } catch (e) {
    schrijfFout.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <nldd-container>
    <nldd-inline-dialog v-if="laadFout" icon="warning" icon-color="critical" text="Niet bekend of deze aanvraag aan de beslisser is voorgelegd" :supporting-text="laadFout"></nldd-inline-dialog>
    <template v-else-if="voor && stap">
      <nldd-banner
        variant="neutral"
        text="Voorgelegd aan de beslisser"
        :supporting-text="`Door ${doorWie(stap, longDate)}.${stap.tekst ? ` Advies: ${stap.tekst}` : ''}`"
      ></nldd-banner>
      <template v-if="beslist">
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-text v-if="inDeSteekproef"><p>Deze aanvraag valt in de steekproef.</p></nldd-text>
        <nldd-text v-if="stap.eigen" color="secondary"><p>U legde deze aanvraag zelf voor.</p></nldd-text>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-button-group v-if="!terugsturen">
          <nldd-button appearance="secondary" text="Terug naar behandelaar" @click="terugsturen = true"></nldd-button>
        </nldd-button-group>
        <template v-else>
          <nldd-form-field label="Reden van terugsturen">
            <nldd-multi-line-text-field :value="tekst" rows="3" resize="auto" @input="tekst = waarde($event)"></nldd-multi-line-text-field>
          </nldd-form-field>
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-button-group>
            <nldd-button appearance="primary" text="Terugsturen" :loading="bezig || undefined" :disabled="!tekst.trim() || undefined" @click="schrijf(TERUGGESTUURD)"></nldd-button>
            <nldd-button appearance="neutral-transparent" text="Annuleren" @click="terugsturen = false"></nldd-button>
          </nldd-button-group>
        </template>
      </template>
    </template>
    <template v-else>
      <template v-if="stap?.soort === TERUGGESTUURD">
        <nldd-banner variant="warning" text="Teruggestuurd door de beslisser" :supporting-text="`Door ${doorWie(stap, longDate)}: ${stap.tekst}`"></nldd-banner>
        <nldd-spacer size="8"></nldd-spacer>
      </template>
      <nldd-form-field label="Advies aan de beslisser (niet verplicht)">
        <nldd-multi-line-text-field :value="tekst" rows="3" resize="auto" @input="tekst = waarde($event)"></nldd-multi-line-text-field>
      </nldd-form-field>
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-button-group>
        <nldd-button appearance="secondary" text="Voorleggen aan beslisser" :loading="bezig || undefined" @click="schrijf(VOORGELEGD)"></nldd-button>
      </nldd-button-group>
    </template>
    <template v-if="schrijfFout">
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-inline-dialog icon="warning" icon-color="critical" text="Niet vastgelegd" :supporting-text="schrijfFout"></nldd-inline-dialog>
    </template>
  </nldd-container>
</template>

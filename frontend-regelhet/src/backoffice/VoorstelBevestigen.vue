<script setup lang="ts">
// The one panel in which the panel Gegevens confirms a proposal
// (`confirm_from` of the UI spec, GegevensView.vue): what confirming records,
// field by field as the server takes it from the proposal, the document the
// proposal rests on as a link that opens beside the screen, and one button.
// The request names the proposal and gives no values: the server reads them
// from the proposal, fills what the UI spec derives, and records the fact
// about the proposal. No dialog follows the button; a refusal shows above it.
import { computed, ref, useId, watch } from 'vue';
import Gegevens from '../gedeeld/Gegevens.vue';
import { foutTekst, nieuweSleutel } from '../gedeeld/http';
import { tabelTitel, watTekst } from '../gedeeld/tabel';
import type { Gram, Vormen } from '../gedeeld/types';
import type { Vastlegging } from './api';
import { rijNaam } from './gegevensbeheer';
import type { Gegevenskeuze } from './gegevensbeheer';

const props = defineProps<{
  /** The table and the proposal to confirm; none closes the panel. */
  keuze: Gegevenskeuze | null;
  /** The cell that records it: the executor. */
  cel: string;
  teksten?: Vormen['teksten'];
  volgorde?: string[];
  vastleggen: (v: Vastlegging, sleutel: string) => Promise<Gram>;
}>();
const emit = defineEmits<{ sluit: []; vastgelegd: [tekst: string] }>();

const melding = ref('');
const bezig = ref(false);
let sleutel = nieuweSleutel();
watch(
  () => props.keuze,
  () => {
    melding.value = '';
    sleutel = nieuweSleutel();
  },
);

const voorstel = computed(() => props.keuze?.rij?.te_bevestigen ?? null);
const naam = computed(() => (props.keuze ? tabelTitel(props.keuze.tabel.tabel) : ''));
const knop = computed(() => props.keuze?.tabel.beheer.bevestigen?.knop ?? 'Bevestigen');
const titel = computed(() => (props.keuze ? `${knop.value}: ${props.keuze.rij ? rijNaam(props.keuze.tabel, props.keuze.rij) : ''}` : ''));
const titelId = `${useId()}-titel`;
/** The fact confirming records, in words. */
const feit = computed(() => (props.keuze ? watTekst(props.keuze.tabel.beheer.feit).toLowerCase() : ''));
/** The document: a link only for a web address, as the server says. */
const document = computed(() => {
  const d = voorstel.value?.document;
  if (!d) return null;
  const url = d.url && /^https?:\/\//i.test(d.url) ? d.url : null;
  return { url, tekst: d.label ?? d.url ?? '' };
});

async function bevestig() {
  const { keuze } = props;
  if (!keuze?.rij || bezig.value) return;
  bezig.value = true;
  melding.value = '';
  try {
    await props.vastleggen({ cel: props.cel, feit: keuze.tabel.beheer.feit, bevestigt: keuze.rij.stuk }, sleutel);
    emit('vastgelegd', `${rijNaam(keuze.tabel, keuze.rij)} is bevestigd in ${naam.value}`);
  } catch (e) {
    melding.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <nldd-sheet width="720px" :open="keuze ? true : undefined" :accessible-label="titel" @close="emit('sluit')">
      <nldd-page :key="titel" sticky-header>
        <nldd-top-title-bar slot="header" heading-level="2" :text="titel" dismiss-text="Annuleer" :collapse-anchor="keuze ? titelId : undefined"></nldd-top-title-bar>
        <nldd-simple-section v-if="keuze && voorstel">
          <nldd-container data-bevestigen>
            <nldd-title :id="titelId" size="display-2" heading-level="2" :text="titel" :supporting-text="naam"></nldd-title>
            <nldd-spacer size="16"></nldd-spacer>
            <nldd-text>
              <p>Dit wordt vastgelegd als {{ feit }}, met de gegevens van het voorstel. Het voorstel blijft in de kroniek; de vastlegging verwijst ernaar.</p>
            </nldd-text>
            <nldd-spacer size="16"></nldd-spacer>
            <Gegevens :waarden="voorstel.velden" :teksten="teksten" :volgorde="volgorde" label="Wat wordt vastgelegd" />
            <template v-if="document">
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-text data-document>
                <p>
                  Het document waarop dit rust:
                  <nldd-link v-if="document.url"><a :href="document.url" target="_blank" rel="noopener noreferrer">{{ document.tekst }}</a></nldd-link>
                  <template v-else>{{ document.tekst }}</template>
                </p>
              </nldd-text>
            </template>
            <template v-if="melding">
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-inline-dialog icon="warning" icon-color="critical" text="Niet vastgelegd" :supporting-text="melding"></nldd-inline-dialog>
            </template>
            <nldd-spacer size="24"></nldd-spacer>
            <nldd-button-group orientation="vertical">
              <nldd-button appearance="primary" text="Bevestigen" :loading="bezig || undefined" @click="bevestig"></nldd-button>
            </nldd-button-group>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>

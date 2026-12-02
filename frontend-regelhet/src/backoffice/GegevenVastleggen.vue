<script setup lang="ts">
// The sheet in which the panel Gegevens changes a row of the executor's data
// or adds one (GegevensView.vue): the form of the fact, as the law asks it
// and the UI spec names its fields. A change starts from what the row holds,
// with its keys and its `readonly` fields read-only; a new row starts empty.
// A field the UI spec derives (`derived`) is never typed: the sheet asks the
// server what it looks up for the fields the form holds (`opzoeken`), again
// whenever one of those changes, and shows the value with the record it comes
// from. Saving records the fact
// anew, with a key of its own against a second record when the answer gets
// lost, through the same route and checks as any fact (`vastleggen`). The
// record before stays in the chronicle (gegevensbeheer.ts).
import { computed, ref, useId, watch } from 'vue';
import { foutTekst, nieuweSleutel } from '../gedeeld/http';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import { tabelTitel } from '../gedeeld/tabel';
import type { Afgeleid, Gram, Handeling, Vormen } from '../gedeeld/types';
import type { Vastlegging } from './api';
import { bezwaar, gegevensBegin, gegevensvelden, teVersturen, zoekvelden } from './gegevensbeheer';
import type { Gegevenskeuze, Opzoekstand } from './gegevensbeheer';

const props = defineProps<{
  /** The table and the row to change, or no row to add one; none closes the sheet. */
  keuze: Gegevenskeuze | null;
  /** The fact as the executor records it (`eigen.handelingen` of the forms). */
  handeling: Handeling | null;
  /** The cell that records it: the executor. */
  cel: string;
  teksten?: Vormen['teksten'];
  volgorde?: string[];
  vastleggen: (v: Vastlegging, sleutel: string) => Promise<Gram>;
  /** What the server looks up for the derived fields of a row of the table that holds these fields (`POST /api/backoffice/gegevens/afgeleid`). */
  opzoeken?: (tabel: string, velden: Record<string, unknown>) => Promise<Afgeleid>;
}>();
const emit = defineEmits<{ sluit: []; vastgelegd: [tekst: string] }>();

const waarden = ref<Record<string, unknown>>({});
const melding = ref('');
const bezig = ref(false);
let sleutel = nieuweSleutel();

/** What the server looked up for the derived fields, for the fields the form holds now. */
const stand = ref<Opzoekstand>(null);
const velden = computed(() => (props.keuze && props.handeling ? gegevensvelden(props.handeling, props.keuze, props.teksten, stand.value) : []));
const naam = computed(() => (props.keuze ? tabelTitel(props.keuze.tabel.tabel) : ''));
const titel = computed(() => (props.keuze ? `${naam.value}: ${props.keuze.rij ? 'rij wijzigen' : 'rij toevoegen'}` : ''));
const titelId = `${useId()}-titel`;

// Each row the sheet opens on starts from what it holds, with a new key.
watch(
  () => [props.keuze, props.handeling] as const,
  () => {
    stand.value = null;
    waarden.value = props.keuze ? gegevensBegin(velden.value, props.keuze) : {};
    melding.value = '';
    sleutel = nieuweSleutel();
  },
  { immediate: true },
);

/** The fields the derived fields are looked up on, as the form would send them. */
const gezocht = computed(() => {
  const { keuze, handeling } = props;
  if (!keuze || !handeling) return null;
  const namen = zoekvelden(keuze.tabel);
  if (!namen.length) return null;
  const alle = teVersturen(waarden.value, keuze, handeling);
  return Object.fromEntries(namen.filter((n) => alle[n] != null).map((n) => [n, alle[n]]));
});
// Look the derived fields up again whenever a field they hang on changes;
// an answer to an earlier question is dropped.
let vraag = 0;
watch(
  () => [props.keuze, JSON.stringify(gezocht.value)] as const,
  async () => {
    const { keuze, opzoeken } = props;
    const op = gezocht.value;
    const nummer = ++vraag;
    if (!keuze || !opzoeken || !op) return;
    try {
      const antwoord = await opzoeken(keuze.tabel.beheer.tabel, op);
      if (nummer === vraag) stand.value = antwoord;
    } catch {
      // Without an answer the form shows no value; the server looks it up when it records.
      if (nummer === vraag) stand.value = null;
    }
  },
  { immediate: true },
);

async function opslaan() {
  const { keuze, handeling } = props;
  if (!keuze || !handeling) return;
  const velden = teVersturen(waarden.value, keuze, handeling);
  melding.value = bezwaar(velden, keuze, handeling, stand.value);
  if (melding.value) return;
  bezig.value = true;
  try {
    await props.vastleggen({ cel: props.cel, feit: keuze.tabel.beheer.feit, velden }, sleutel);
    emit('vastgelegd', keuze.rij ? `De rij in ${naam.value} is gewijzigd` : `De rij is toegevoegd aan ${naam.value}`);
  } catch (e) {
    melding.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <nldd-sheet width="720px" :open="keuze ? true : undefined" @close="emit('sluit')">
      <nldd-page :key="titel" sticky-header>
        <nldd-top-title-bar slot="header" heading-level="2" :text="titel" dismiss-text="Annuleer" :collapse-anchor="keuze ? titelId : undefined"></nldd-top-title-bar>
        <nldd-simple-section v-if="keuze">
          <nldd-container>
            <nldd-title :id="titelId" size="display-2" heading-level="2" :text="titel"></nldd-title>
            <nldd-spacer size="16"></nldd-spacer>
            <nldd-text>
              <p v-if="keuze.rij">Opslaan legt de rij opnieuw vast. Wat er stond, blijft in de kroniek.</p>
              <p v-else>Opslaan legt een nieuwe rij vast.</p>
            </nldd-text>
            <nldd-spacer size="16"></nldd-spacer>
            <nldd-inline-dialog
              v-if="!handeling"
              icon="warning"
              icon-color="critical"
              text="Dit gegeven kan hier niet worden vastgelegd"
              supporting-text="De uitvoerder legt dit feit volgens de wet niet vast."
            ></nldd-inline-dialog>
            <template v-else>
              <SpecFormulier :velden="velden" :waarden="waarden" :volgorde="volgorde" :artikelen="false" @zet="(n, v) => (waarden[n] = v)" />
              <template v-if="melding">
                <nldd-spacer size="16"></nldd-spacer>
                <nldd-inline-dialog icon="warning" icon-color="critical" text="Niet vastgelegd" :supporting-text="melding"></nldd-inline-dialog>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-button-group orientation="vertical">
                <nldd-button appearance="primary" text="Opslaan" :loading="bezig || undefined" @click="opslaan"></nldd-button>
              </nldd-button-group>
            </template>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>

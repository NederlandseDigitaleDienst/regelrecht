<script setup>
// De formulieren waarmee een cel van de casus een feit vastlegt (een
// executogram, RFC-051): een andere cel, zoals de GGD een advies, of de cel
// van de casus zelf terwijl zij de zaak behandelt, zoals een betaling op haar
// besluit. Welke feiten een cel vastlegt en welke velden ze hebben, zegt het
// artikel dat het feit vereist. Volg je een scenario, dan staat het formulier
// van de stap ingevuld en klappen de andere formulieren in
// (scenarioInvoer.js); die kun je zelf weer openen, tot de volgende stap.
//
// A form with `record` is work the law left open for one record (RFC-060,
// RFC-061): a fact the cell records for a record of its own, such as one a
// hook on its decision requires with `when`, or one another cell (`from`) asks
// of it, such as the advice on an application. What the fact takes from
// that record (`given`), the form does not ask. An act of a kind, such as
// the issue of a card, also asks what the hooks on it leave to the cell's
// own authority (`bevindingen`), beside the fields of the fact.
import { computed, reactive, watch } from 'vue';
import { api } from '../api.js';
import { factTitle, hoofdletter, leesbaar, state, stap } from '../state.js';
import { toonWaarde } from '../stand.js';
import { formulier, huidigeStap, ingeklapt, scenarioVerwijzing, scenarioWaarden } from '../scenarioInvoer.js';
import { celNaam } from '../logboek.js';
import { doel } from '../verwijzingen.js';
import { handelingVelden, handelingWaarden } from '../oordelen.js';
import ArtikelLink from './ArtikelLink.vue';
import GramLink from './GramLink.vue';
import VeldInvoer from '@regelrecht/frontend-shared/components/chronolex/VeldInvoer.vue';
import FormShell from '@regelrecht/frontend-shared/components/FormShell.vue';

const props = defineProps({
  // De cel die vastlegt, en de feiten die zij vastlegt (`vormen`).
  cel: { type: String, required: true },
  handelingen: { type: Array, required: true },
});

// The values filled in per form; open work has a form per record.
const formKey = (h) => (h.record ? `${h.feit}|${h.record}` : h.feit);
const factOfKey = (key) => key.split('|')[0];
const vorm = formulier((key) => scenarioWaarden('vastleggen', { cel: props.cel, feit: factOfKey(key) }));
const velden = (h) => vorm.waarden(formKey(h));

// The folded forms the visitor opened, until the next step.
const geopend = reactive({});
watch(
  () => huidigeStap()?.index,
  () => Object.keys(geopend).forEach((k) => delete geopend[k]),
);
// Every record form of the page: a step on any of them folds the others.
const alle = computed(() => [...(state.vormen.andere_cellen ?? []), state.vormen.eigen].filter(Boolean));
const inklapbaar = (h) => ingeklapt(alle.value, props.cel, h.feit);
const zichtbaar = (h) => !inklapbaar(h) || !!geopend[formKey(h)];

// The article that requires the fact (`beleid_x#5`) is a link below its title.
const artikelVan = (feit) => feit.split('#').slice(0, 2).join('#');

// Een schakelaar die uit staat, zegt nee: een feit met ja/nee-velden (zoals
// het advies van de GGD per criterium) is anders nooit heel. Verwijst de stap
// van het scenario naar een eerder record, zoals een correctie naar de
// inschrijving die ze verbetert of een betaling naar het besluit, dan gaat
// dat record mee.
async function vastleggen(handeling) {
  const feit = handeling.feit;
  const ingevuld = velden(handeling);
  const gegeven = handelingWaarden(handeling, ingevuld);
  // What open work takes from its record, the form does not ask. When the
  // step of the scenario gives such a value, it goes along, so the cell
  // refuses an advice about another applicant than the one of this record.
  for (const field of Object.keys(handeling.given ?? {})) {
    if (ingevuld[field] !== undefined) gegeven[field] = ingevuld[field];
  }
  const verwijstNaar = handeling.record ?? scenarioVerwijzing(props.cel, feit);
  const ok = await stap(() => api.record(feit, gegeven, state.datum, { cell: props.cel, refersTo: verwijstNaar }));
  if (ok) vorm.wis(formKey(handeling));
}
</script>

<template>
  <nldd-card v-for="h in handelingen" :key="formKey(h)">
    <nldd-container padding="16" gap="12">
      <nldd-title heading-level="3" size="display-5" :text="`Vastleggen: ${factTitle(h.feit)}`">
        <p slot="supporting-text">
          <ArtikelLink :basis="artikelVan(h.feit)" />
        </p>
        <p v-if="h.record" slot="supporting-text">
          Voor <GramLink :doel="doel(h.record, cel)" /><template v-if="h.from">, gevraagd door {{ celNaam(h.from) }}</template>.
        </p>
        <nldd-button
          v-if="inklapbaar(h)"
          slot="end"
          appearance="neutral-tinted"
          size="sm"
          :text="zichtbaar(h) ? 'Inklappen' : 'Openen'"
          :accessible-label="`${zichtbaar(h) ? 'Inklappen' : 'Openen'} ${factTitle(h.feit)}`"
          expandable
          :expanded="zichtbaar(h)"
          @click="geopend[formKey(h)] = !geopend[formKey(h)]"
        ></nldd-button>
      </nldd-title>
      <template v-if="zichtbaar(h)">
        <nldd-text v-if="h.given && Object.keys(h.given).length" size="sm" color="secondary">
          <p v-for="(value, field) in h.given" :key="field">{{ hoofdletter(leesbaar(field)) }}: {{ toonWaarde(value) }}</p>
        </nldd-text>
        <FormShell submit-text="Vastleggen" @submit="vastleggen(h)">
          <VeldInvoer
            :heading-level="4"
            v-for="veld in handelingVelden(h)"
            :key="veld.naam"
            :model-value="velden(h)[veld.naam]"
            :veld="veld"
            @update:model-value="vorm.zet(formKey(h), veld.naam, $event)"
          />
        </FormShell>
      </template>
    </nldd-container>
  </nldd-card>
</template>

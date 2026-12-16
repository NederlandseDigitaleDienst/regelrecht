<script setup lang="ts">
// A field that holds a table (schema v0.8.20): the rows in an nldd-table, a
// column per column the law declares. A row is edited in a sheet, as the NLDD
// pattern "bewerken in een sheet" does it: the table stays in view, the way out
// sits in the title bar, and "Bewaar" under the last field. Every column may
// stay empty; an empty cell is null. A yes-or-no column therefore asks ja, nee
// or leeg with three toggle buttons, not with a checkbox, which knows only on
// and off. A row added or removed, or a row saved, gives the form the whole
// table anew; removing the last row empties the field, and saving a new row
// with nothing filled in adds nothing. A table the system fills (`alleenLezen`)
// shows its rows without the buttons. Shared by the chronolexografie poc and
// RegelHet.
import { computed, ref } from 'vue';
import { leesbaar } from '../../chronolex/waarden';
import { bronRij, celTekst, kolomVeld, sleutelKolommen } from '../../chronolex/tabel';
import type { Kolom, Rij } from '../../chronolex/tabel';
import FormShell from '../FormShell.vue';
import VeldInvoer from './VeldInvoer.vue';

const props = withDefaults(
  defineProps<{
    veld: { naam: string; basis?: string; kolommen: Kolom[] };
    modelValue?: Rij[];
    herkomst?: string;
    alleenLezen?: boolean;
    label?: string;
    /** The level of the table's heading, one below the heading the field stands under. */
    headingLevel?: number;
  }>(),
  { modelValue: undefined, herkomst: '', alleenLezen: false, label: '', headingLevel: 3 },
);
const emit = defineEmits<{ 'update:modelValue': [rijen: Rij[] | undefined] }>();

const naam = computed(() => props.label || leesbaar(props.veld.naam));
// Only an array holds rows: an unknown value (RFC-036) is an object, and its keys are no rows.
const rijen = computed<Rij[]>(() => (Array.isArray(props.modelValue) ? props.modelValue : []));
const kolommen = computed(() => props.veld.kolommen);
// Every column takes an equal share, the buttons what they need.
const sporen = computed(() => [...kolommen.value.map(() => 'minmax(120px, 1fr)'), 'auto'].join(' '));

// The row in the sheet: `index` is its place in the table, null for a new
// row; `rij` the values the sheet holds until "Bewaar". It stays after the
// sheet closes, so the sheet keeps its content while it slides away.
const concept = ref<{ index: number | null; rij: Rij } | null>(null);
const open = ref(false);
const titelId = computed(() => `tabel-${props.veld.naam}-rij`);

const sleutels = computed(() => kolommen.value.filter((k) => sleutelKolommen(kolommen.value).includes(k.naam)));
/** What names row `i`: its key columns, else every filled column, else its number. */
const rijNaam = (rij: Rij | undefined, i: number) =>
  bronRij(rij, sleutels.value) || bronRij(rij, kolommen.value) || `Rij ${i + 1}`;

const kop = computed(() => {
  const c = concept.value;
  if (!c) return '';
  return c.index === null ? `Rij toevoegen aan ${naam.value}` : `${rijNaam(rijen.value[c.index], c.index)} bewerken`;
});

function bewerk(index: number) {
  concept.value = { index, rij: { ...rijen.value[index] } };
  open.value = true;
}
function nieuw() {
  concept.value = { index: null, rij: {} };
  open.value = true;
}
function bewaar() {
  if (!concept.value) return;
  const { index, rij } = concept.value;
  const volledig = Object.fromEntries(kolommen.value.map((k) => [k.naam, rij[k.naam] ?? null]));
  open.value = false;
  if (index === null && Object.values(volledig).every((v) => v === null)) return;
  const uit = [...rijen.value];
  if (index === null) uit.push(volledig);
  else uit[index] = volledig;
  emit('update:modelValue', uit);
}

/** A yes-or-no cell as the toggle buttons hold it, and back. */
const jaNeeKeuze = (v: unknown) => (v === true ? 'ja' : v === false ? 'nee' : 'leeg');
const jaNeeOpties = [
  { value: 'leeg', text: 'Leeg' },
  { value: 'ja', text: 'Ja' },
  { value: 'nee', text: 'Nee' },
];
const jaNeeWaarde = (k: string) => (k === 'ja' ? true : k === 'nee' ? false : null);
const zetJaNee = (naam: string, e: Event) => {
  const detail = (e as CustomEvent<{ selected: boolean; value: string } | null>).detail;
  if (concept.value && detail?.selected) concept.value.rij[naam] = jaNeeWaarde(detail.value);
};
const zetCel = (naam: string, waarde: unknown) => {
  if (concept.value) concept.value.rij[naam] = waarde;
};
function verwijder(index: number) {
  const uit = rijen.value.filter((_, i) => i !== index);
  emit('update:modelValue', uit.length ? uit : undefined);
}
</script>
<template>
  <nldd-form-section>
    <nldd-title slot="header" :heading-level="headingLevel" :text="naam" :supporting-text="veld.basis"></nldd-title>
    <nldd-container gap="12">
      <nldd-table :accessible-label="naam" :columns="sporen">
        <nldd-table-row slot="header">
          <nldd-text-cell v-for="k in kolommen" :key="k.naam" :text="leesbaar(k.naam)"></nldd-text-cell>
          <nldd-cell width="fit-content"><nldd-visually-hidden>Acties</nldd-visually-hidden></nldd-cell>
        </nldd-table-row>
        <nldd-table-row v-for="(rij, i) in rijen" :key="i">
          <nldd-text-cell
            v-for="(k, j) in kolommen"
            :key="k.naam"
            :row-header="j === 0 ? true : undefined"
            :text="celTekst(rij[k.naam])"
          ></nldd-text-cell>
          <nldd-cell width="fit-content">
            <nldd-icon-button
              v-if="!alleenLezen"
              appearance="neutral-transparent"
              size="sm"
              icon="edit"
              text="Bewerk"
              :accessible-label="`${rijNaam(rij, i)} bewerken`"
              @click="bewerk(i)"
            ></nldd-icon-button>
            <nldd-icon-button
              v-if="!alleenLezen"
              appearance="neutral-transparent"
              size="sm"
              icon="delete"
              text="Verwijder"
              :accessible-label="`${rijNaam(rij, i)} verwijderen`"
              @click="verwijder(i)"
            ></nldd-icon-button>
          </nldd-cell>
        </nldd-table-row>
        <nldd-inline-dialog slot="empty" icon="info" text="Nog geen rijen"></nldd-inline-dialog>
      </nldd-table>
      <nldd-button-group v-if="!alleenLezen">
        <nldd-button appearance="secondary" start-icon="add" text="Rij toevoegen" @click="nieuw"></nldd-button>
      </nldd-button-group>
      <nldd-text v-if="herkomst" size="sm" color="secondary"><p>{{ herkomst }}</p></nldd-text>
    </nldd-container>
  </nldd-form-section>

  <Teleport to="body">
    <nldd-sheet placement="right" width="480px" :open="open ? true : undefined" @close="open = false">
      <nldd-page>
        <nldd-top-title-bar
          slot="header"
          heading-level="2"
          :text="kop"
          dismiss-text="Annuleer"
          :collapse-anchor="titelId"
        ></nldd-top-title-bar>
        <nldd-simple-section v-if="concept">
          <nldd-title :id="titelId" slot="header" size="display-3" heading-level="2" :text="kop"></nldd-title>
          <FormShell submit-text="Bewaar" @submit="bewaar">
            <template v-for="k in kolommen" :key="k.naam">
              <nldd-form-field v-if="k.type === 'boolean'" :label="leesbaar(k.naam)" optional>
                <nldd-toggle-button-group type="radio" @change="zetJaNee(k.naam, $event)">
                  <nldd-toggle-button
                    v-for="o in jaNeeOpties"
                    :key="o.value"
                    :value="o.value"
                    :text="o.text"
                    :selected="jaNeeKeuze(concept.rij[k.naam]) === o.value || undefined"
                  ></nldd-toggle-button>
                </nldd-toggle-button-group>
              </nldd-form-field>
              <VeldInvoer
                v-else
                :veld="kolomVeld(k)"
                :model-value="concept.rij[k.naam] ?? undefined"
                @update:model-value="zetCel(k.naam, $event)"
              />
            </template>
          </FormShell>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>

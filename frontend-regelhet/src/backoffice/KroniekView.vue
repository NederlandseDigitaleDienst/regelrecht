<script setup lang="ts">
// The chronicle of a cell the employee may read: every record, in the order
// it was recorded. Nothing in it changes or goes away. Laid out as the
// editor's library: the cells in the sidebar, the chronicle of the chosen one
// in the main pane beside it. Every record opens in a sheet with what it
// holds (StukSheet.vue). A record named in the address (`?stuk=<id>`) opens
// in that sheet.
//
// Where the UI spec turns it on (`chronicle_filter`), the chronicle has a
// search field and a filter on the kind of a record and on the article it
// rests on, kept in the address (zoeken.ts). Each record then names its
// article as a button that filters on it, and opens with a button of its own.
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { hoofdletter } from '@regelrecht/frontend-shared/chronolex/waarden';
import { longDate } from '../gedeeld/datum';
import { artikelNaam } from '../gedeeld/keten';
import type { Gram } from '../gedeeld/types';
import { doorHetSysteem } from '../gedeeld/vervolg';
import { noemStuk, omschrijfStuk } from './kroniekStuk';
import StukSheet from './StukSheet.vue';
import { useBackoffice } from './useBackoffice';
import { filterQuery, filtert, gefilterdeStukken, GEEN_KRONIEKFILTER, kroniekFilterVan, stukKeuzes } from './zoeken';
import type { KroniekFilter } from './zoeken';

const props = defineProps<{ cel?: string }>();
const router = useRouter();
const route = useRoute();
const { casus, vormen, kronieken, fout, laden, laad } = useBackoffice();
onMounted(laad);

const gekozen = computed(() => kronieken.value.find((k) => k.cel === props.cel));
const kies = (cel: string) => router.push({ name: 'kroniek', params: { cel } });
const noem = (id: string) => noemStuk(id, casus.value, gekozen.value);
const omschrijf = (g: Gram) => omschrijfStuk(g, casus.value, gekozen.value);
// Newest first; each keeps its number in the chronicle, which a later record
// names when it refers back ("verwijst naar nr. 1").
const nieuwsteEerst = computed(() =>
  (gekozen.value?.grammen ?? [])
    .map((g, i) => ({
      g,
      nummer: i + 1,
      soort: omschrijf(g),
      artikel: g.basis,
      teksten: [artikelNaam(g.basis), longDate(g.recorded_on), ...Object.values({ ...g.fields, ...g.outputs }).filter((v): v is string => typeof v === 'string')],
    }))
    .reverse(),
);

/** Whether the chronicle has the search and the filters (`chronicle_filter` in the UI spec). */
const filterbaar = computed(() => !!vormen.value?.kroniek_filter);
/** The search and the filters as the address holds them; none without the key. */
const filter = computed((): KroniekFilter => (filterbaar.value ? kroniekFilterVan(route.query) : GEEN_KRONIEKFILTER));
/** The records the filter lets through, newest first. */
const zichtbaar = computed(() => gefilterdeStukken(nieuwsteEerst.value, filter.value));
/** The kinds and the articles the filters offer: those of this chronicle. */
const keuzes = computed(() => stukKeuzes(nieuwsteEerst.value, artikelNaam));
/** Change the filter in the address, in place; an open record stays open. */
function zetFilter(deel: Partial<KroniekFilter>) {
  const { zoek: _z, soort: _s, artikel: _a, ...rest } = route.query;
  void router.replace({ query: { ...rest, ...filterQuery({ ...filter.value, ...deel }) } });
}
/** The value a field of the design system reports, from its `input` or `change` event. */
function waarde(e: Event): string {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLInputElement | HTMLSelectElement | null)?.value ?? '';
}
/** What a row says under its title; with the filter, the article stands on a button of its own. */
const regel = (g: Gram): string =>
  [
    longDate(g.recorded_on),
    filterbaar.value ? '' : artikelNaam(g.basis),
    g.refers_to ? `verwijst naar ${noem(g.refers_to)}` : '',
    doorHetSysteem(g.id, gekozen.value?.door_het_systeem),
  ]
    .filter(Boolean)
    .join(' · ');

/** The record open in the sheet. */
const open = ref<Gram | null>(null);
// The record the address names, once the chronicle it is in has loaded.
watch(
  () => [route.query.stuk, gekozen.value] as const,
  ([stuk, k]) => {
    const g = typeof stuk === 'string' ? k?.grammen.find((x) => x.id === stuk) : undefined;
    if (g) open.value = g;
  },
  { immediate: true },
);
/** Close the sheet, and drop the record from the address so it does not open again; the filter stays. */
function sluit() {
  open.value = null;
  if (route.query.stuk) {
    const { stuk: _stuk, ...rest } = route.query;
    void router.replace({ query: rest });
  }
}
</script>

<template>
  <nldd-navigation-split-view @back="router.push('/backoffice/kroniek')">
    <nldd-page slot="primary-sidebar" sticky-header accessible-label="Kroniek">
        <nldd-top-title-bar slot="header" text="Kroniek" heading-level="3" collapse-anchor="kroniek-titel"></nldd-top-title-bar>
        <nldd-simple-section width="full">
          <nldd-title id="kroniek-titel" size="display-3">
            <h3>Kroniek</h3>
            <nldd-icon-button slot="end" appearance="neutral-base" size="sm" icon="info" tooltip-timing="never" text="Over Kroniek">
              <nldd-popover slot="popup" role="region" accessible-label="Over Kroniek">
                <nldd-container padding="16">
                  <nldd-text><p>Alles wat een cel vastlegde, in de volgorde waarin het gebeurde.</p></nldd-text>
                </nldd-container>
              </nldd-popover>
            </nldd-icon-button>
          </nldd-title>
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-activity-indicator v-if="laden" text="De kronieken laden" show-text></nldd-activity-indicator>
          <nldd-inline-dialog v-else-if="fout" icon="warning" icon-color="critical" text="De kroniek laadt niet" :supporting-text="fout"></nldd-inline-dialog>
          <nldd-inline-dialog v-else-if="kronieken.length === 0" text="U mag geen kroniek lezen"></nldd-inline-dialog>
          <nldd-list v-else appearance="simple" accessible-label="Cellen">
            <nldd-list-item
              v-for="k in kronieken"
              :key="k.cel"
              size="md"
              button
              :current="k.cel === gekozen?.cel || undefined"
              @click="kies(k.cel)"
            >
              <nldd-text-cell :text="hoofdletter(k.cel_naam)"></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-text-cell :text="String(k.grammen.length)" color="secondary" width="fit-content" horizontal-alignment="right"></nldd-text-cell>
              <nldd-spacer-cell size="2"></nldd-spacer-cell>
              <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
            </nldd-list-item>
          </nldd-list>
        </nldd-simple-section>
      </nldd-page>

    <div slot="main" :empty="gekozen ? undefined : true">
      <nldd-page v-if="gekozen && casus" landmarks="page" sticky-header :accessible-label="`Kroniek van ${gekozen.cel_naam}`">
        <nldd-top-title-bar
          slot="header"
          :text="hoofdletter(gekozen.cel_naam)"
          back-text="Kroniek"
          collapse-anchor="cel-kroniek-titel"
        ></nldd-top-title-bar>
        <nldd-simple-section>
          <nldd-title id="cel-kroniek-titel" size="display-3"><h3>{{ hoofdletter(gekozen.cel_naam) }}</h3></nldd-title>
          <nldd-spacer size="16"></nldd-spacer>
          <template v-if="filterbaar && gekozen.grammen.length">
            <nldd-search-field
              size="md"
              placeholder="Zoek in de kroniek"
              accessible-label="Zoek in de kroniek"
              :value="filter.zoek"
              @input="zetFilter({ zoek: waarde($event) })"
            ></nldd-search-field>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-form-field label="Soort">
              <nldd-dropdown accessible-label="Soort">
                <select :value="filter.soort" @change="zetFilter({ soort: waarde($event) })">
                  <option value="">Elke soort</option>
                  <option v-for="s in keuzes.soorten" :key="s" :value="s">{{ s }}</option>
                </select>
              </nldd-dropdown>
            </nldd-form-field>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-form-field label="Op grond van">
              <nldd-dropdown accessible-label="Op grond van">
                <select :value="filter.artikel" @change="zetFilter({ artikel: waarde($event) })">
                  <option value="">Elk artikel</option>
                  <option v-for="a in keuzes.artikelen" :key="a.waarde" :value="a.waarde">{{ a.tekst }}</option>
                </select>
              </nldd-dropdown>
            </nldd-form-field>
            <nldd-spacer size="16"></nldd-spacer>
            <template v-if="filtert(filter)">
              <nldd-text size="sm" color="secondary"><p>{{ zichtbaar.length }} van {{ nieuwsteEerst.length }}</p></nldd-text>
              <nldd-spacer size="8"></nldd-spacer>
            </template>
            <template v-if="!zichtbaar.length">
              <nldd-inline-dialog text="Geen vastlegging gevonden" supporting-text="Niets in deze kroniek past bij de zoekopdracht of het filter."></nldd-inline-dialog>
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-button-group>
                <nldd-button appearance="secondary" text="Filter wissen" @click="zetFilter(GEEN_KRONIEKFILTER)"></nldd-button>
              </nldd-button-group>
            </template>
          </template>
          <nldd-list v-if="filterbaar && zichtbaar.length" appearance="simple" :accessible-label="`Kroniek van ${gekozen.cel_naam}`">
            <!-- With the filter a row holds two buttons, its article and its details, so the row itself is none. -->
            <nldd-list-item v-for="{ g, nummer } in zichtbaar" :key="g.id" size="md">
              <nldd-text-cell :text="`${nummer}: ${omschrijf(g)}`" :supporting-text="regel(g)"></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-cell>
                <nldd-button
                  size="sm"
                  appearance="neutral-tinted"
                  :text="artikelNaam(g.basis)"
                  :accessible-label="`Alleen vastleggingen op grond van ${artikelNaam(g.basis)}`"
                  @click="zetFilter({ artikel: g.basis })"
                ></nldd-button>
              </nldd-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-cell>
                <nldd-icon-button
                  size="sm"
                  appearance="neutral-base"
                  icon="info"
                  text="Details"
                  :accessible-label="`Details van nr. ${nummer}`"
                  @click="open = g"
                ></nldd-icon-button>
              </nldd-cell>
            </nldd-list-item>
          </nldd-list>
          <nldd-list v-else-if="!filterbaar && gekozen.grammen.length" appearance="simple" :accessible-label="`Kroniek van ${gekozen.cel_naam}`">
            <nldd-list-item v-for="{ g, nummer } in nieuwsteEerst" :key="g.id" button @click="open = g">
              <nldd-text-cell :text="`${nummer}: ${omschrijf(g)}`" :supporting-text="regel(g)"></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
            </nldd-list-item>
          </nldd-list>
          <nldd-inline-dialog v-else-if="!gekozen.grammen.length" text="De kroniek is leeg"></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
      <nldd-page v-else landmarks="page">
        <nldd-simple-section>
          <nldd-inline-dialog text="Kies een cel" supporting-text="De kroniek van een cel opent hier."></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
    </div>
  </nldd-navigation-split-view>

  <StukSheet :stuk="open" :kroniek="gekozen" :casus="casus" :vormen="vormen" @sluit="sluit" />
</template>

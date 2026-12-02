<script setup lang="ts">
// The panel Gegevens: the executor's own data that the UI spec gives the
// role `gegevensbeheerder` to keep (`edit`), such as a register or a figure
// its policy works with. Laid out as the chronicle: the tables in the
// sidebar, the chosen one in the main pane. A table shows what holds now, the
// last record per key (`GET /api/backoffice/gegevens`), what the element
// rests on ("Op grond van", linked where the UI spec says so), and per row a
// button to change it; with `add`, a button to add a row. Both open the form
// of the fact (GegevenVastleggen.vue), and saving records the fact anew:
// the chronicle keeps what was there before.
import { computed, onMounted, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import { longDate } from '../gedeeld/datum';
import { foutTekst } from '../gedeeld/http';
import { artikelLink, artikelNaam, heeftVerwijzing } from '../gedeeld/keten';
import { cel, kolommen, kop, tabelTitel } from '../gedeeld/tabel';
import type { Gegevensrij, Gegevenstabel } from '../gedeeld/types';
import Verwezen from '../gedeeld/Verwezen.vue';
import { backofficeApi } from './api';
import type { Gegevenskeuze } from './gegevensbeheer';
import GegevenVastleggen from './GegevenVastleggen.vue';
import { useBackoffice } from './useBackoffice';

const props = defineProps<{ tabel?: string }>();
const router = useRouter();
const { vormen, wie, fout: laadFout, laden, laad } = useBackoffice();

const tabellen = ref<Gegevenstabel[]>([]);
const fout = ref('');
async function laadGegevens() {
  try {
    tabellen.value = await backofficeApi.gegevens();
    fout.value = '';
  } catch (e) {
    fout.value = foutTekst(e);
  }
}
onMounted(() => Promise.all([laad(), laadGegevens()]));

/** The table in the main pane: the one the address names, or the only one. */
const gekozen = computed(() =>
  tabellen.value.find((t) => t.tabel.naam === props.tabel) ?? (tabellen.value.length === 1 ? tabellen.value[0] : undefined),
);
const titel = (t: Gegevenstabel) => tabelTitel(t.tabel);
const kols = computed(() =>
  gekozen.value ? kolommen(gekozen.value.tabel, gekozen.value.rijen.map((r) => ({ waarden: r.waarden, herkomst: [] }))) : [],
);
/** The executor, which records the data. */
const uitvoerder = computed(() => wie.value?.cellen.find((c) => c.gegevens_beheren)?.cel ?? vormen.value?.eigen.cel ?? '');
/** The fact of the chosen table as the executor records it: its fields, from the law. */
const handeling = computed(() => vormen.value?.eigen.handelingen.find((h) => h.feit === gekozen.value?.beheer.feit) ?? null);
/** A row in words, for the button that changes it. */
const rijNaam = (t: Gegevenstabel, r: Gegevensrij) => t.beheer.sleutels.map((k) => cel(r.velden[k])).join(', ');
const regelOnder = (r: Gegevensrij) => `${longDate(r.op)}${r.eerder ? ` · ${r.eerder}× eerder gewijzigd` : ''}`;

const keuze = ref<Gegevenskeuze | null>(null);
const gedaan = ref('');
watch(
  () => props.tabel,
  () => {
    gedaan.value = '';
  },
);
async function klaar(tekst: string) {
  keuze.value = null;
  gedaan.value = tekst;
  await laadGegevens();
}
</script>

<template>
  <nldd-navigation-split-view @back="router.push('/backoffice/gegevens')">
    <nldd-page slot="primary-sidebar" sticky-header accessible-label="Gegevens">
      <nldd-top-title-bar slot="header" text="Gegevens" heading-level="3" collapse-anchor="gegevens-titel"></nldd-top-title-bar>
      <nldd-simple-section width="full">
        <nldd-title id="gegevens-titel" size="display-3">
          <h3>Gegevens</h3>
          <nldd-icon-button slot="end" appearance="neutral-base" size="sm" icon="info" tooltip-timing="never" text="Over Gegevens">
            <nldd-popover slot="popup" role="region" accessible-label="Over Gegevens">
              <nldd-container padding="16">
                <nldd-text>
                  <p>De vaste gegevens van de uitvoerder. Elke wijziging is een nieuwe vastlegging; wat er stond, blijft in de kroniek.</p>
                </nldd-text>
              </nldd-container>
            </nldd-popover>
          </nldd-icon-button>
        </nldd-title>
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-activity-indicator v-if="laden" text="De gegevens laden" show-text></nldd-activity-indicator>
        <nldd-inline-dialog v-else-if="fout || laadFout" icon="warning" icon-color="critical" text="De gegevens laden niet" :supporting-text="fout || laadFout"></nldd-inline-dialog>
        <nldd-inline-dialog v-else-if="!tabellen.length" text="Geen gegevens om te beheren"></nldd-inline-dialog>
        <nldd-list v-else appearance="simple" accessible-label="Tabellen">
          <nldd-list-item
            v-for="t in tabellen"
            :key="t.tabel.naam"
            size="md"
            button
            :current="t.tabel.naam === gekozen?.tabel.naam || undefined"
            @click="router.push({ name: 'gegevens', params: { tabel: t.tabel.naam } })"
          >
            <nldd-text-cell :text="titel(t)"></nldd-text-cell>
            <nldd-spacer-cell size="8"></nldd-spacer-cell>
            <nldd-text-cell :text="String(t.rijen.length)" color="secondary" width="fit-content" horizontal-alignment="right"></nldd-text-cell>
            <nldd-spacer-cell size="2"></nldd-spacer-cell>
            <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
          </nldd-list-item>
        </nldd-list>
      </nldd-simple-section>
    </nldd-page>

    <div slot="main" :empty="gekozen ? undefined : true">
      <nldd-page v-if="gekozen" landmarks="page" sticky-header :accessible-label="titel(gekozen)">
        <nldd-top-title-bar slot="header" :text="titel(gekozen)" back-text="Gegevens" collapse-anchor="gegevenstabel-titel"></nldd-top-title-bar>
        <nldd-simple-section>
          <nldd-title id="gegevenstabel-titel" size="display-3" :supporting-text="(!heeftVerwijzing(gekozen.tabel.help, true) && gekozen.tabel.help) || undefined">
            <h3>{{ titel(gekozen) }}</h3>
          </nldd-title>
          <nldd-text v-if="heeftVerwijzing(gekozen.tabel.help, true)" size="sm" color="secondary"><p><Verwezen :tekst="gekozen.tabel.help ?? ''" webadressen /></p></nldd-text>
          <template v-if="gekozen.beheer.grondslag.length">
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text size="sm" color="secondary">
              <p>
                Op grond van
                <template v-for="(g, i) in gekozen.beheer.grondslag" :key="g">
                  <template v-if="i">{{ i === gekozen.beheer.grondslag.length - 1 ? ' en ' : ', ' }}</template>
                  <nldd-link v-if="artikelLink(g)"><a :href="artikelLink(g)" target="_blank" rel="noopener">{{ artikelNaam(g) }}</a></nldd-link>
                  <template v-else>{{ artikelNaam(g) }}</template>
                </template>
              </p>
            </nldd-text>
          </template>
          <nldd-spacer size="16"></nldd-spacer>
          <template v-if="gedaan">
            <nldd-banner variant="success" :text="gedaan"></nldd-banner>
            <nldd-spacer size="16"></nldd-spacer>
          </template>
          <nldd-text v-if="!gekozen.rijen.length" color="secondary"><p>Nog niets vastgelegd.</p></nldd-text>
          <nldd-table v-else :columns="`${kols.map(() => 'max-content').join(' ')} 1fr max-content`" :accessible-label="titel(gekozen)">
            <nldd-table-row slot="header">
              <nldd-text-cell v-for="k in kols" :key="k.name" size="sm" :text="kop(k)"></nldd-text-cell>
              <nldd-text-cell size="sm" text="Vastgelegd op"></nldd-text-cell>
              <nldd-text-cell size="sm" text=""></nldd-text-cell>
            </nldd-table-row>
            <nldd-table-row v-for="r in gekozen.rijen" :key="r.stuk">
              <nldd-text-cell v-for="k in kols" :key="k.name" size="sm" :text="cel(r.waarden[k.name])"></nldd-text-cell>
              <nldd-text-cell size="sm" :text="regelOnder(r)"></nldd-text-cell>
              <nldd-cell>
                <nldd-button
                  size="sm"
                  appearance="secondary"
                  text="Wijzigen"
                  :accessible-label="`Wijzig ${rijNaam(gekozen, r)}`"
                  @click="keuze = { tabel: gekozen, rij: r }"
                ></nldd-button>
              </nldd-cell>
            </nldd-table-row>
          </nldd-table>
          <template v-if="gekozen.beheer.toevoegen">
            <nldd-spacer size="16"></nldd-spacer>
            <nldd-button-group>
              <nldd-button appearance="secondary" start-icon="add" text="Toevoegen" @click="keuze = { tabel: gekozen }"></nldd-button>
            </nldd-button-group>
          </template>
        </nldd-simple-section>
      </nldd-page>
      <nldd-page v-else landmarks="page">
        <nldd-simple-section>
          <nldd-inline-dialog text="Kies een tabel" supporting-text="De gegevens van een tabel openen hier."></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
    </div>
  </nldd-navigation-split-view>

  <GegevenVastleggen
    :keuze="keuze"
    :handeling="handeling"
    :cel="uitvoerder"
    :teksten="vormen?.teksten"
    :volgorde="vormen?.volgorde"
    :vastleggen="backofficeApi.vastleggen"
    @sluit="keuze = null"
    @vastgelegd="klaar"
  />
</template>

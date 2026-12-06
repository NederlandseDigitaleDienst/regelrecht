<script setup lang="ts">
// The panel Gegevens: the executor's own data that the UI spec gives the
// role `gegevensbeheerder` to keep (`edit`), such as a register or a figure
// its policy works with. Laid out as the chronicle: the tables in the
// sidebar, the chosen one in the main pane. A table shows what holds now, the
// last record per key (`GET /api/backoffice/gegevens`), what the element
// rests on ("Op grond van", linked where the UI spec says so), and per row a
// button to change it; with `add`, a button to add a row. Both open the form
// of the fact (GegevenVastleggen.vue), and saving records the fact anew:
// the chronicle keeps what was there before. Where the rows start as
// proposals (`confirm_from`), a proposal has one button, in the words of the
// UI spec, that opens the panel that confirms it (VoorstelBevestigen.vue);
// after it the row says it is confirmed, on which day and by whom, with a
// link to that record in the chronicle. A row is changed there only where the
// UI spec says so (`change`). A column the server looks up in
// another record (`lookup`) is read-only and names under each value the
// record it comes from, with a link to it in the chronicle where the account
// reads that chronicle (OpgezochtCel.vue). The table scrolls within itself
// and no column breaks a word letter by letter (tabel.ts `kolomspoor`); from
// `ZOEKEN_VANAF` rows a search field above it keeps to the rows that hold
// every word typed. With `group` on the table the rows stand per group in one
// plain table, the columns of the group once on the left (Groepstabel.vue),
// with "Toon meer" above a number of groups.
import { computed, onMounted, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import { foutTekst } from '../gedeeld/http';
import { artikelLink, artikelNaam, heeftVerwijzing } from '../gedeeld/keten';
import OpgezochtCel from '../gedeeld/OpgezochtCel.vue';
import { celRegels, gezochteRijen, kolomLink, kolommen, metWebadressen, kolomspoor, kolomTeksten, kop, tabelTitel, ZOEKEN_VANAF } from '../gedeeld/tabel';
import TekstCel from '../gedeeld/TekstCel.vue';
import type { Gegevensrij, Gegevenstabel } from '../gedeeld/types';
import Verwezen from '../gedeeld/Verwezen.vue';
import { backofficeApi } from './api';
import { rijRegel } from './gegevensbeheer';
import type { Gegevenskeuze } from './gegevensbeheer';
import GegevenVastleggen from './GegevenVastleggen.vue';
import Groepstabel from './Groepstabel.vue';
import RijActies from './RijActies.vue';
import RijStatus from './RijStatus.vue';
import VoorstelBevestigen from './VoorstelBevestigen.vue';
import { stukLinkIn } from './kroniekStuk';
import { useBackoffice } from './useBackoffice';

const props = defineProps<{ tabel?: string }>();
const router = useRouter();
const { vormen, wie, kronieken, fout: laadFout, laden, laad } = useBackoffice();

const tabellen = ref<Gegevenstabel[]>([]);
/** The names of the cells a looked-up value comes from. */
const celNamen = ref<Record<string, string>>({});
const fout = ref('');
async function laadGegevens() {
  try {
    const g = await backofficeApi.gegevens();
    tabellen.value = g.gegevens;
    celNamen.value = g.cel_namen ?? {};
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
/** What a row says of its record, for the search: its day, and for a confirmed proposal who confirmed it. */
const regelOnder = (r: Gegevensrij) => [rijRegel(r), r.bevestigd ? `bevestigd ${r.bevestigd.door ?? ''}` : ''].join(' ');
/** Whether the rows of the chosen table start as proposals (`confirm_from`). */
const voorstellen = computed(() => !!gekozen.value?.beheer.bevestigen);
/** Where a record of the executor opens in the chronicle, if the account reads it. */
const eigenLink = (stuk: string) => stukLink.value({ cel: uitvoerder.value, wat: '', stuk, op: '' });
const celNaam = (c: string) => celNamen.value[c] ?? c;
/** Where a record a value was looked up in opens in the chronicle, if the account reads that chronicle. */
const stukLink = computed(() => stukLinkIn(kronieken.value));
/** The tracks of the table: a column per key, the day of the record, and the button. */
const breedtes = computed(() => [...kolomTeksten(kols.value, gekozen.value?.rijen ?? []).map(kolomspoor), 'minmax(max-content, 1fr)', 'max-content'].join(' '));

/** What the search field holds; it stays with its table. */
const zoek = ref('');
/** Whether the table has so many rows that a search helps. */
const zoekbaar = computed(() => (gekozen.value?.rijen.length ?? 0) >= ZOEKEN_VANAF);
/** The rows the search lets through: on what their cells say, where a looked-up value comes from, and the day. */
const zichtbaar = computed(() =>
  gekozen.value && zoekbaar.value
    ? gezochteRijen(gekozen.value.rijen, kols.value, zoek.value, (r) => [regelOnder(r), ...Object.values(r.opgezocht ?? {}).map((b) => celNaam(b.cel))])
    : (gekozen.value?.rijen ?? []),
);
/** The value a field of the design system reports, from its `input` event. */
function waarde(e: Event): string {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLInputElement | null)?.value ?? '';
}

const keuze = ref<Gegevenskeuze | null>(null);
/** The proposal the panel that confirms is open on. */
const teBevestigen = ref<Gegevenskeuze | null>(null);
const gedaan = ref('');
watch(
  () => props.tabel,
  () => {
    gedaan.value = '';
    zoek.value = '';
  },
);
async function klaar(tekst: string) {
  keuze.value = null;
  teBevestigen.value = null;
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
          <template v-else-if="zoekbaar">
            <nldd-search-field
              size="md"
              placeholder="Zoek in de tabel"
              accessible-label="Zoek in de tabel"
              :value="zoek"
              @input="zoek = waarde($event)"
            ></nldd-search-field>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text v-if="zoek.trim()" size="sm" color="secondary" role="status">
              <p>{{ zichtbaar.length ? `${zichtbaar.length} van ${gekozen.rijen.length} rijen` : 'Geen rij met deze tekst.' }}</p>
            </nldd-text>
            <nldd-spacer size="8"></nldd-spacer>
          </template>
          <!-- Per group of rows where the UI spec says so (`group`): one plain table. -->
          <Groepstabel
            v-if="zichtbaar.length && gekozen.tabel.groep"
            :tabel="gekozen"
            :groep="gekozen.tabel.groep"
            :kolommen="kols"
            :rijen="zichtbaar"
            :titel="titel(gekozen)"
            :cel-naam="celNaam"
            :stuk-link="stukLink"
            :eigen-link="eigenLink"
            @wijzig="(r) => (keuze = { tabel: gekozen!, rij: r })"
            @bevestig="(r) => (teBevestigen = { tabel: gekozen!, rij: r })"
          />
          <nldd-table v-else-if="zichtbaar.length" :columns="breedtes" :accessible-label="titel(gekozen)" style="max-width: 100%; min-width: 0">
            <nldd-table-row slot="header">
              <nldd-text-cell v-for="k in kols" :key="k.name" size="sm" :text="kop(k)"></nldd-text-cell>
              <nldd-text-cell size="sm" :text="voorstellen ? 'Stand' : 'Vastgelegd op'"></nldd-text-cell>
              <nldd-text-cell size="sm" text=""></nldd-text-cell>
            </nldd-table-row>
            <nldd-table-row v-for="r in zichtbaar" :key="r.stuk">
              <template v-for="k in kols" :key="k.name">
                <!-- A value looked up in another record: read-only, with the record it comes from. -->
                <nldd-cell v-if="k.lookup">
                  <OpgezochtCel
                    compact
                    :tekst="celRegels(r.waarden[k.name], k).join(' · ')"
                    :bron="r.opgezocht?.[k.name]"
                    :cel-naam="celNaam"
                    :link="r.opgezocht?.[k.name] && stukLink(r.opgezocht[k.name]!)"
                    :naar="kolomLink(r, k)"
                  />
                </nldd-cell>
                <!-- A web address is a link only in a column the UI spec marks `link: true`. -->
                <TekstCel v-else size="sm" :text="celRegels(r.waarden[k.name], k).join(' · ')" :webadressen="metWebadressen(k)" :naar="kolomLink(r, k)" />
              </template>
              <RijStatus v-if="voorstellen" :rij="r" :link="eigenLink" />
              <nldd-text-cell v-else size="sm" :text="rijRegel(r)"></nldd-text-cell>
              <RijActies :tabel="gekozen" :rij="r" @wijzig="keuze = { tabel: gekozen, rij: r }" @bevestig="teBevestigen = { tabel: gekozen, rij: r }" />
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
    :opzoeken="backofficeApi.afgeleid"
    @sluit="keuze = null"
    @vastgelegd="klaar"
  />
  <VoorstelBevestigen
    :keuze="teBevestigen"
    :cel="uitvoerder"
    :teksten="vormen?.teksten"
    :volgorde="vormen?.volgorde"
    :vastleggen="backofficeApi.vastleggen"
    @sluit="teBevestigen = null"
    @vastgelegd="klaar"
  />
</template>

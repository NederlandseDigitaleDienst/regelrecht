<script setup lang="ts">
// A table from the chronicle: the rows of a table element of the UI spec
// (`table`), a column per key it names, and per row where it comes from.
// The back office shows it beside a submission (BehandelenPaneel.vue, `GET
// /api/backoffice/tabellen/{id}`): each row with a tag per record it comes
// from, the cell that recorded it, what it records and on which day, so an
// employee sees beside a number the record of another cell it was taken
// from. What a record records links to the article of that fact, where the UI
// spec says so (`law_links`). A row no record of a named fact matched says so. The application form
// shows a known value that is a list of rows with the same component,
// read-only and without sources (SpecFormulier.vue): what the system filled.
// A list of records in a cell stands as one line per item, with the labels
// the column gives its keys (`columns`), never their names in the law. With
// `each` the server makes a row per item, and a further item of a record
// leaves the record's own cells empty (`vervolg`). The table is never wider
// than its place: it scrolls within itself, and no column gets narrower than
// its longest word, in neither of its modes, so no word breaks letter by
// letter (tabel.ts `kolombreedtes`). A column the server looks up in another
// record (`lookup`) shows per cell the record its value comes from, on one
// line that is cut off where the cell ends and reads in full on hover
// (OpgezochtCel.vue, `compact`), with a link to it in the chronicle where the
// screen gives one (`stukLink`). A column may link its value to the address
// another field of the row holds (`link: {url}`): the value is then the text
// of a link that opens beside the screen, where the row holds a web address.
import { computed } from 'vue';
import { artikelLink, artikelNaam, heeftVerwijzing } from './keten';
import OpgezochtCel from './OpgezochtCel.vue';
import TekstCel from './TekstCel.vue';
import Verwezen from './Verwezen.vue';
import { bronTekst, celRegels, kolombreedtes, kolomLink, kolommen, kolomTeksten, kop, metWebadressen, tabelTitel, watTekst } from './tabel';
import type { Tabel, Tabelbron, Tabelrij, Veldtekst } from './types';

const props = withDefaults(
  defineProps<{
    tabel: Tabel;
    rijen: Tabelrij[];
    /** Why the table has no rows, as the server says: for a test or a log; the screen says only that nothing was recorded. */
    leeg?: string;
    /** The name of a cell, for the sources. */
    celNaam?: (cel: string) => string;
    teksten?: Record<string, Veldtekst>;
    /** Spread the columns over the full width, where no column of sources takes the rest. */
    vullend?: boolean;
    /** Where a record a value was looked up in opens in the chronicle, for a record the reader may open. */
    stukLink?: (bron: Tabelbron) => string | undefined;
  }>(),
  { leeg: undefined, celNaam: (c: string) => c, teksten: () => ({}), vullend: false, stukLink: () => undefined },
);

const kols = computed(() => kolommen(props.tabel, props.rijen));
/** Whether a row names where it comes from: only on the back office, from the server. */
const metHerkomst = computed(() => props.rijen.some((r) => r.herkomst.length || r.zonder_herkomst?.length));
const titel = computed(() => tabelTitel(props.tabel, props.teksten[props.tabel.veld ?? '']?.label));
const breedtes = computed(() => kolombreedtes(kolomTeksten(kols.value, props.rijen), metHerkomst.value, props.vullend));
</script>

<template>
  <nldd-container gap="8">
    <!-- A help that names an article or a web address, such as where to check the rows, stands under the title as text with links. -->
    <nldd-title heading-level="4" size="display-5" :text="titel" :supporting-text="(!heeftVerwijzing(tabel.help, true) && tabel.help) || undefined"></nldd-title>
    <nldd-text v-if="heeftVerwijzing(tabel.help, true)" size="sm" color="secondary"><p><Verwezen :tekst="tabel.help ?? ''" webadressen /></p></nldd-text>
    <!-- An empty table is a line of text, not a warning: often nothing was recorded yet. -->
    <nldd-text v-if="!rijen.length" color="secondary"><p>Nog niets vastgelegd.</p></nldd-text>
    <nldd-table v-else :columns="breedtes" :accessible-label="titel" style="max-width: 100%; min-width: 0">
      <nldd-table-row slot="header">
        <nldd-text-cell v-for="k in kols" :key="k.name" size="sm" :text="kop(k)"></nldd-text-cell>
        <nldd-text-cell v-if="metHerkomst" size="sm" text="Herkomst"></nldd-text-cell>
      </nldd-table-row>
      <nldd-table-row v-for="(r, i) in rijen" :key="i" :data-vervolg="r.vervolg || undefined">
        <template v-for="k in kols" :key="k.name">
          <!-- A cell that names an article shows it as a link; a web address (such as the source of a record) only in a column the UI spec marks `link: true`. -->
          <!-- A value looked up in another record, with the record it comes from. -->
          <nldd-cell v-if="k.lookup">
            <!-- `!` in :link: after the `&&` that checks it. -->
            <OpgezochtCel
              compact
              :tekst="celRegels(r.waarden[k.name], k).join(' · ')"
              :bron="r.opgezocht?.[k.name]"
              :cel-naam="celNaam"
              :link="r.opgezocht?.[k.name] && stukLink(r.opgezocht[k.name]!)"
              :naar="kolomLink(r, k)"
            />
          </nldd-cell>
          <TekstCel
            v-else-if="celRegels(r.waarden[k.name], k).length < 2"
            size="sm"
            :text="celRegels(r.waarden[k.name], k)[0]"
            :webadressen="metWebadressen(k)"
            :naar="kolomLink(r, k)"
          />
          <!-- A list of records in a cell, a line per record. -->
          <nldd-cell v-else>
            <nldd-container gap="4">
              <nldd-text v-for="(regel, j) in celRegels(r.waarden[k.name], k)" :key="j" size="sm"><p><Verwezen :tekst="regel" :webadressen="metWebadressen(k)" /></p></nldd-text>
            </nldd-container>
          </nldd-cell>
        </template>
        <nldd-cell v-if="metHerkomst">
          <nldd-container gap="4">
            <nldd-container v-for="b in r.herkomst" :key="b.stuk" layout="row" gap="8">
              <nldd-tag size="sm" color="neutral" :text="celNaam(b.cel)" :accessible-label="bronTekst(b, celNaam)"></nldd-tag>
              <nldd-text size="sm" color="secondary">
                <p>
                  <nldd-link v-if="artikelLink(b.wat)"><a :href="artikelLink(b.wat)" target="_blank" rel="noopener" :title="artikelNaam(b.wat)">{{ watTekst(b.wat) }}</a></nldd-link>
                  <template v-else>{{ watTekst(b.wat) }}</template>, <span style="white-space: nowrap">{{ bronTekst(b, celNaam).split(' · ').at(-1) }}</span>
                </p>
              </nldd-text>
            </nldd-container>
            <nldd-tag v-for="f in r.zonder_herkomst ?? []" :key="f" size="sm" color="warning" :text="`Geen ${watTekst(f).toLowerCase()}`"></nldd-tag>
          </nldd-container>
        </nldd-cell>
      </nldd-table-row>
    </nldd-table>
  </nldd-container>
</template>

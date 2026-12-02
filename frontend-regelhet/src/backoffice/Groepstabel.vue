<script setup lang="ts">
// A table of the executor's data shown per group of rows (`group` under
// `table` of the UI spec; GegevensView.vue): on the left the columns of the
// group, such as a number and the name that goes with it, once per group; on
// the right the rows of that group, one line each, and in the last column
// what the role does with the row or how it stands (RijActies.vue,
// RijStatus.vue).
//
// It is one `<table>`: one heading row and, per group, a `<tbody>` of rows
// that all have the same cells in the same order. The columns of the group
// are cells of every row; only the first row of a group fills them (a row
// heading for the whole group), the rows under it leave them empty, so a
// group reads as one block that lines up with its first row. Nothing spans
// rows or columns, so every column is one column of the table and its cells
// line up by construction, whatever they hold.
//
// What a cell may hold is bounded per cell, not per row: a value wraps
// between words within a readable measure (`max-width`), and a single word
// longer than that breaks inside its cell (`overflow-wrap: break-word`, which
// does not let a column shrink below its longest word, so no word breaks
// letter by letter). Where a looked-up value comes from is one line that takes
// its width from the cell (OpgezochtCel.vue, `compact`). A table wider than
// its place scrolls sideways within itself, and its last column, with how the
// row stands and its button, stays at the right edge meanwhile
// (`position: sticky`), so the button is in view without scrolling.
//
// The groups stand in a fixed order (groepen.ts). Above `perPagina` groups
// the table shows that many, with a button that shows as many more.
import { computed, ref, watch } from 'vue';
import OpgezochtCel from '../gedeeld/OpgezochtCel.vue';
import { celRegels, kolomLink, kop, metWebadressen } from '../gedeeld/tabel';
import type { Gegevensrij, Gegevenstabel, Tabelbron, Tabelgroep, Tabelkolom } from '../gedeeld/types';
import Verwezen from '../gedeeld/Verwezen.vue';
import { magWijzigen } from './gegevensbeheer';
import { GROEPEN_PER_PAGINA, groepeer, groepKolommen } from './groepen';
import RijActies from './RijActies.vue';
import RijStatus from './RijStatus.vue';

const props = defineProps<{
  tabel: Gegevenstabel;
  /** How the rows are grouped (`groep` of the table element). */
  groep: Tabelgroep;
  /** The columns of the table, as the panel shows them. */
  kolommen: Tabelkolom[];
  /** The rows to show: all of them, or those a search lets through. */
  rijen: Gegevensrij[];
  titel: string;
  celNaam: (cel: string) => string;
  /** Where the record a value was looked up in opens in the chronicle, if the account reads it. */
  stukLink: (b: Tabelbron) => string | undefined;
  /** Where a record of the executor opens in the chronicle, if the account reads it. */
  eigenLink: (stuk: string) => string | undefined;
}>();
const emit = defineEmits<{ wijzig: [rij: Gegevensrij]; bevestig: [rij: Gegevensrij] }>();

const kols = computed(() => groepKolommen(props.kolommen, props.groep));
/** Every column of the table in the order it stands: the group's, then a row's. */
const alle = computed(() => [...kols.value.groep.map((k) => ({ k, vanGroep: true })), ...kols.value.regel.map((k) => ({ k, vanGroep: false }))]);
const groepen = computed(() => groepeer(props.rijen, props.groep));
const perPagina = computed(() => props.groep.page ?? GROEPEN_PER_PAGINA);
const getoond = ref(0);
// Another table or another search starts at the first page again.
watch(
  () => [props.tabel.tabel.naam, groepen.value.map((g) => g.sleutel).join('|'), perPagina.value],
  () => (getoond.value = perPagina.value),
  { immediate: true },
);
const zichtbaar = computed(() => groepen.value.slice(0, getoond.value));
const rest = computed(() => groepen.value.length - zichtbaar.value.length);
const voorstellen = computed(() => !!props.tabel.beheer.bevestigen);
const kanWijzigen = computed(() => magWijzigen(props.tabel));
const tekst = (r: Gegevensrij, k: Tabelkolom) => celRegels(r.waarden[k.name], k).join(' · ');
</script>

<template>
  <div class="groepstabel" role="region" tabindex="0" :aria-label="titel" data-groepstabel>
    <table>
      <thead>
        <tr>
          <th v-for="{ k, vanGroep } in alle" :key="k.name" scope="col" :class="{ groep: vanGroep }">
            <nldd-text size="sm"><p>{{ kop(k) }}</p></nldd-text>
          </th>
          <th scope="col" class="vast">
            <nldd-text size="sm"><p>{{ voorstellen ? 'Stand' : 'Vastgelegd op' }}</p></nldd-text>
          </th>
        </tr>
      </thead>
      <tbody v-for="g in zichtbaar" :key="g.sleutel" data-groep>
        <tr v-for="(r, i) in g.rijen" :key="r.stuk" :class="{ eerste: i === 0 }">
          <template v-for="{ k, vanGroep } in alle" :key="k.name">
            <!-- The columns of the group: filled on the first row of the group, empty under it. -->
            <td v-if="vanGroep && i > 0" class="groep vervolg" data-groepcel></td>
            <component :is="vanGroep ? 'th' : 'td'" v-else :scope="vanGroep ? 'rowgroup' : undefined" :class="{ groep: vanGroep }" :data-groepcel="vanGroep ? '' : undefined">
              <div class="cel">
                <!-- A value looked up in another record: read-only, with the record it comes from on one line. -->
                <OpgezochtCel
                  v-if="k.lookup"
                  compact
                  :tekst="tekst(r, k)"
                  :bron="r.opgezocht?.[k.name]"
                  :cel-naam="celNaam"
                  :link="r.opgezocht?.[k.name] && stukLink(r.opgezocht[k.name]!)"
                  :naar="kolomLink(r, k)"
                />
                <!-- A web address is a link only in a column the UI spec marks `link: true`. -->
                <nldd-text v-else size="sm">
                  <p>
                    <!-- The value as a link to the address another field of the row holds (`link: {url}`), such as a name that leads to its document. -->
                    <nldd-link v-if="kolomLink(r, k) && tekst(r, k)">
                      <a :href="kolomLink(r, k)!.url" target="_blank" rel="noopener noreferrer" :title="kolomLink(r, k)!.title" data-kolomlink>{{ tekst(r, k) }}</a>
                    </nldd-link>
                    <Verwezen v-else-if="metWebadressen(k)" :tekst="tekst(r, k)" webadressen />
                    <template v-else>{{ tekst(r, k) }}</template>
                  </p>
                </nldd-text>
              </div>
            </component>
          </template>
          <!-- How the row stands and what the role does with it: one column that stays in view while the rest scrolls under it. -->
          <td class="vast" data-vast>
            <div class="stand">
              <RijActies v-if="r.te_bevestigen || kanWijzigen" kaal :tabel="tabel" :rij="r" @wijzig="emit('wijzig', r)" @bevestig="emit('bevestig', r)" />
              <RijStatus v-if="!r.te_bevestigen" kaal :rij="r" :link="eigenLink" />
            </div>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <template v-if="rest > 0">
    <nldd-spacer size="16"></nldd-spacer>
    <nldd-text size="sm" color="secondary" role="status" data-groepen-getoond>
      <p>{{ zichtbaar.length }} van {{ groepen.length }} groepen</p>
    </nldd-text>
    <nldd-spacer size="8"></nldd-spacer>
    <nldd-button-group>
      <nldd-button appearance="secondary" :text="`Toon ${Math.min(rest, perPagina)} meer`" @click="getoond += perPagina"></nldd-button>
    </nldd-button-group>
  </template>
</template>

<style scoped>
/* The table scrolls sideways within itself; the page never does. */
.groepstabel {
  max-width: 100%;
  overflow-x: auto;
}
table {
  width: 100%;
  /* Separate borders: with collapsed ones the line of a sticky cell scrolls away from it. */
  border-collapse: separate;
  border-spacing: 0;
  table-layout: auto;
}
th,
td {
  padding: 8px 12px;
  text-align: start;
  vertical-align: top;
  font-weight: inherit;
  border-top: 1px solid var(--primitives-color-neutral-200, currentColor);
}
thead th {
  border-top: 0;
  font-weight: 600;
  white-space: nowrap;
}
/* A group reads as one block: no line above the empty cells under its first row. */
td.vervolg {
  border-top: 0;
}
/* A value wraps between words within a readable measure; a word longer than that breaks inside its cell. */
.cel {
  max-width: 20rem;
  overflow-wrap: break-word;
  word-break: normal;
  hyphens: none;
}
.cel :deep(p),
.stand :deep(p) {
  margin: 0;
}
/*
 * The last column, with how the row stands and its button, stays at the right
 * edge of the table while the other columns scroll under it: the button is in
 * view without scrolling. It has the background of the page, so what scrolls
 * under it does not show through, and a line on its left that sets it apart.
 */
.vast {
  position: sticky;
  right: 0;
  z-index: 1;
  background: var(--semantics-surfaces-base-background-color, Canvas);
  border-inline-start: 1px solid var(--primitives-color-neutral-200, currentColor);
}
/*
 * A fixed width, not one taken from what the cell holds: the words of the
 * design system that stand in it have no width of their own to give, and a
 * column sized on them shrank to one letter. Wide enough for "Bevestigd op 31
 * december 2028" on one line; under it the account, cut off where the column
 * ends (RijStatus.vue).
 */
.stand {
  width: 14rem;
  min-width: 14rem;
}
</style>

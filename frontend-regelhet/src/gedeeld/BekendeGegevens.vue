<script setup lang="ts">
// What a form already knows (SpecFormulier.vue): the fields the system fills
// and the prefills the applicant may change, read-only with their value and
// where it comes from. One list per `group` of the UI spec, under its heading
// and in the order of the fields; the fields without a group in one list
// without a heading (formulier.ts `bekendeLijsten`). A prefill has a button
// "Aanpassen" that opens it as an input; a set the UI spec has changed
// together (`edit_with`) stands together with one button for all of it. A
// known value that is a list of rows shows as a table under its list. The
// message of a check (`check`) on a known field stands under its list. In a
// row the value and the button are cells of their own with a fixed room
// between them; a long value breaks within its own cell and the button keeps
// its width. A yes or a no reads in the words of the UI spec for the field
// (`when_true`, `when_false`), or else as "Ja" or "Nee".
import { computed } from 'vue';
import { bekendeLijsten, meldingVariant } from './formulier';
import type { Controlemelding, Formulierveld } from './formulier';
import { waardeTekst } from './keten';
import { inWoorden } from './vorm';
import TabelUitKroniek from './TabelUitKroniek.vue';
import { alsRijen } from './tabel';
import TekstCel from './TekstCel.vue';
import type { Tabel, Vormen } from './types';

const props = withDefaults(
  defineProps<{
    /** The known fields, in order, each with `systeem`. */
    velden: Formulierveld[];
    artikelen?: boolean;
    /** A caption under the heading, in the words of whoever the form speaks to. */
    kop?: string;
    tabellen?: Tabel[];
    meldingen?: Record<string, Controlemelding>;
    /** Per prefilled field the others changed together with it (`edit_with`). */
    samen?: Vormen['samen_aanpassen'];
  }>(),
  { artikelen: true, kop: '', tabellen: () => [], meldingen: () => ({}), samen: () => ({}) },
);
const emit = defineEmits<{ bewerk: [naam: string] }>();

const lijsten = computed(() => bekendeLijsten(props.velden, props.samen));
/** A known value that is a list of rows: it shows as a table under the list, read-only, not as one line. */
const alsTabel = (v: Formulierveld) => alsRijen(v.systeem?.waarde);
const tabelVan = (v: Formulierveld): Tabel =>
  props.tabellen.find((t) => t.veld === v.veld.naam) ?? { naam: v.veld.naam, kolommen: [] };
/** What a filled field holds, in words. */
const bekend = (v: Formulierveld) => {
  const w = v.systeem?.waarde;
  if (w == null) return '';
  // A yes or a no in the words of the UI spec for this field, or else with a capital, as a recorded submission shows it.
  if (typeof w === 'boolean') return (w ? v.ja : v.nee) ?? (w ? 'Ja' : 'Nee');
  // An amount the UI spec gives in euros (`format: euro`), in euros.
  return inWoorden(v.vorm, w) ?? waardeTekst(w);
};
/** The line under a field: what the UI spec says, the article it rests on, and who filled it. */
const onder = (v: Formulierveld) =>
  [v.help, props.artikelen && v.veld.basis ? `Volgens ${v.veld.basis}.` : '', v.systeem?.herkomst]
    .filter(Boolean)
    .join(' ');
/** The fields a button opens, named for a screen reader. */
const welke = (namen: string[]) =>
  namen
    .map((n) => props.velden.find((v) => v.veld.naam === n)?.label ?? n)
    .join(', ');
/** Whether the field `naam` is one of a set that one button of `velden` changes together (`edit_with`). */
const inSet = (velden: { aanpassen?: string[] }[], naam: string) => velden.some((x) => x.aanpassen && x.aanpassen.length > 1 && x.aanpassen.includes(naam));
/** The room between a value and the button beside it, a spacing step of the design system (`nldd-spacer-cell`). */
const TUSSEN = '12';
/** The value: it may shrink under its longest word, so a long address breaks in its own room and does not push the button out. */
const WAARDE = { minWidth: '8ch', flex: '0 1 auto' };
/** The button: never narrower than itself. */
const KNOP = { flex: 'none' };
function aanpassen(namen: string[]) {
  for (const n of namen) emit('bewerk', n);
}
</script>

<template>
  <nldd-title heading-level="4" size="display-6" text="Wat al bekend is"></nldd-title>
  <nldd-spacer size="8"></nldd-spacer>
  <template v-if="kop">
    <nldd-text><p>{{ kop }}</p></nldd-text>
    <nldd-spacer size="8"></nldd-spacer>
  </template>
  <template v-for="(l, i) in lijsten" :key="l.titel || '-'">
    <nldd-spacer v-if="i > 0" size="16"></nldd-spacer>
    <template v-if="l.titel">
      <nldd-title heading-level="5" size="display-6" :text="l.titel"></nldd-title>
      <nldd-spacer size="8"></nldd-spacer>
    </template>
    <nldd-list v-if="l.velden.some((r) => !alsTabel(r.veld))" appearance="box-base" :accessible-label="l.titel || 'Wat al bekend is'">
      <nldd-list-item v-for="r in l.velden.filter((x) => !alsTabel(x.veld))" :key="r.veld.veld.naam" :data-veld="r.veld.veld.naam">
        <!-- The label and help come from the UI spec, so a web address in them is a link; the value beside them is text. -->
        <TekstCel :text="r.veld.label" :supporting-text="onder(r.veld)" webadressen />
        <nldd-spacer-cell size="16"></nldd-spacer-cell>
        <!-- The value may give way and break within its own room; the button beside it keeps its width. -->
        <TekstCel :text="bekend(r.veld)" width="fit-content" horizontal-alignment="right" data-waarde :style="WAARDE" />
        <nldd-spacer-cell v-if="r.aanpassen || inSet(l.velden, r.veld.veld.naam)" :size="TUSSEN" data-tussen></nldd-spacer-cell>
        <nldd-cell v-if="r.aanpassen" width="fit-content" data-knop :style="KNOP">
          <nldd-button size="sm" appearance="secondary" text="Aanpassen" :accessible-label="`${welke(r.aanpassen)} aanpassen`" @click="aanpassen(r.aanpassen)"></nldd-button>
        </nldd-cell>
        <!-- A row of a set changed together keeps the button's room, so the values stay in line. -->
        <nldd-cell v-else-if="inSet(l.velden, r.veld.veld.naam)" width="fit-content" data-knop :style="KNOP"></nldd-cell>
      </nldd-list-item>
    </nldd-list>
    <template v-for="r in l.velden.filter((x) => alsTabel(x.veld))" :key="r.veld.veld.naam">
      <nldd-spacer size="16"></nldd-spacer>
      <TabelUitKroniek :tabel="{ ...tabelVan(r.veld), label: r.veld.label, help: onder(r.veld) }" :rijen="alsTabel(r.veld) ?? []" />
    </template>
    <!-- `!` below: the loop keeps only fields with a message. -->
    <template v-for="r in l.velden.filter((x) => meldingen[x.veld.veld.naam])" :key="`melding-${r.veld.veld.naam}`">
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-banner size="sm" :variant="meldingVariant(meldingen[r.veld.veld.naam]!.toon)" :text="meldingen[r.veld.veld.naam]!.tekst" :data-veld="r.veld.veld.naam"></nldd-banner>
    </template>
  </template>
</template>

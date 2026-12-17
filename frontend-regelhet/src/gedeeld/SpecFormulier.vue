<script setup lang="ts">
// The fields of a form, in the order of the UI spec (`volgorde`) and in its
// groups, each an nldd-form-section under its heading; a field the UI spec does not name follows, in
// the order of the law (formulier.ts `geordend`). A field with `systeem` is
// already filled, by the system or by a request: it is no question, so it
// stands apart, under the questions, in what is already known, one list per
// group, with its value and where that comes from, as a recorded submission
// shows it (BekendeGegevens.vue). Whoever fills in the form starts with what
// is asked, unless the UI spec puts what is known first (`known_first`). The
// name of an article under a field links to where an editor shows it, where
// the UI spec says so for this side (`law_links`, Verwezen.vue). Under a
// field a rule checks (`check`) stands the message the form gives it now
// (`meldingen`, formulier.ts `controlemeldingen`): under the last input that
// stands for it, such as the last part of an address, or under the list of
// what is known. It only says something; it never stops the form.
import { computed } from 'vue';
import BekendeGegevens from './BekendeGegevens.vue';
import { geordend, meldingVariant as variant } from './formulier';
import type { Controlemelding, Formulierveld, Veldgroep } from './formulier';
import SpecVeld from './SpecVeld.vue';
import Verwezen from './Verwezen.vue';
import type { Tabel, Vormen } from './types';

const props = withDefaults(
  defineProps<{
    velden: Formulierveld[];
    waarden: Record<string, unknown>;
    oordeel?: boolean;
    volgorde?: string[];
    /** Name the article each field rests on under it. Off where a screen of its own holds them. */
    artikelen?: boolean;
    /** A caption over each list of what is already known, in the words of whoever the form speaks to. */
    bekendKop?: string;
    /** The tables of the UI spec: a known value that is a list of rows takes the columns of the one on its field. */
    tabellen?: Tabel[];
    /** Per field, what its answer still lacks, or what is wrong with its shape (`format`, vorm.ts). */
    fouten?: Record<string, string>;
    /** Per field of the law a rule checks, the message under it now. */
    meldingen?: Record<string, Controlemelding>;
    /** Show what is already known above the questions (`known_first`). */
    bekendEerst?: boolean;
    /** Per prefilled field the others changed together with it (`edit_with`). */
    samen?: Vormen['samen_aanpassen'];
    /** The level of a group's heading, one below the heading the form stands under. */
    headingLevel?: 2 | 3 | 4 | 5 | 6;
  }>(),
  {
    oordeel: false,
    headingLevel: 3,
    volgorde: () => [],
    artikelen: true,
    bekendKop: '',
    tabellen: () => [],
    fouten: () => ({}),
    meldingen: () => ({}),
    bekendEerst: false,
    samen: () => ({}),
  },
);
const emit = defineEmits<{ zet: [naam: string, waarde: unknown]; bewerk: [naam: string] }>();
/** The questions, in their groups. */
const groepen = computed(() =>
  geordend(
    props.velden.filter((v) => !v.systeem),
    props.volgorde,
  ),
);
/** What is already known, in the order of the UI spec, under the questions. */
const bekendeVelden = computed(() => geordend(props.velden.filter((v) => v.systeem), props.volgorde).flatMap((g) => g.velden));
/** What the block of what is known takes. */
const bekendBlok = computed(() => ({
  velden: bekendeVelden.value,
  artikelen: props.artikelen,
  kop: props.bekendKop,
  tabellen: props.tabellen,
  meldingen: props.meldingen,
  samen: props.samen,
}));

/** The field of the law an input stands for: itself, the field it is a part of, or the field whose prefill it confirms. */
const staatVoor = (v: Formulierveld) => v.deel?.veld ?? v.bevestigt ?? v.veld.naam;
/** Per field of the law, the last of the questions that stands for it: its message stands under that one. */
const laatste = computed(() => new Map(groepen.value.flatMap((g) => g.velden).map((v) => [staatVoor(v), v.veld.naam])));
/** The message under the question `v`, if it is the last that stands for a field a rule checks. */
const melding = (v: Formulierveld): Controlemelding | undefined =>
  laatste.value.get(staatVoor(v)) === v.veld.naam ? props.meldingen[staatVoor(v)] : undefined;

/** Whether this field draws a bare checkbox: a plain yes or no (or one the UI spec asks as a checkbox), with no help under it and not required. */
const isVinkje = (v: Formulierveld) =>
  !v.systeem && v.veld.type === 'boolean' && !props.oordeel && !v.keuze && (!v.veld.mag_leeg || !!v.vinkje) && !v.help && !v.verplicht;
// A heading whose every field is a bare checkbox is one question with several
// answers, so it becomes a checkbox group inside an nldd-form-field: the field
// carries the heading as the caption over the group, which is what a caption
// over several controls is for, and the group makes a screen reader announce
// them as one. A field with something under it draws its own form field, so a
// group with one of those stays a list of fields.
const vinkjesGroep = (g: Veldgroep) => !!g.titel && g.velden.length > 1 && g.velden.every(isVinkje);
/** The article a whole group rests on, where every field of it names the same one. */
const groepsArtikel = (g: Veldgroep) => {
  const eerste = g.velden[0]?.veld.basis ?? '';
  return eerste && g.velden.every((v) => v.veld.basis === eerste) ? eerste : '';
};
</script>

<template>
  <nldd-container>
    <template v-if="bekendeVelden.length && bekendEerst">
      <BekendeGegevens v-bind="bekendBlok" @bewerk="(n) => emit('bewerk', n)" />
      <nldd-spacer v-if="groepen.length" size="24"></nldd-spacer>
    </template>
    <template v-for="(g, i) in groepen" :key="i">
      <nldd-spacer v-if="i > 0" size="24"></nldd-spacer>
      <template v-if="vinkjesGroep(g)">
        <nldd-form-field :label="g.titel">
          <nldd-checkbox-group>
            <SpecVeld
              v-for="v in g.velden"
              :key="v.veld.naam"
              :veld="v"
              kaal
              :artikel="artikelen"
              :model-value="waarden[v.veld.naam]"
              @update:model-value="emit('zet', v.veld.naam, $event)"
            />
          </nldd-checkbox-group>
          <nldd-text slot="help-text" v-if="artikelen && groepsArtikel(g)"><p>Volgens <Verwezen :tekst="groepsArtikel(g)" />.</p></nldd-text>
        </nldd-form-field>
        <!-- `!` below: the loop keeps only fields with a message. -->
        <template v-for="v in g.velden.filter((x) => melding(x))" :key="`melding-${v.veld.naam}`">
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-banner size="sm" :variant="variant(melding(v)!.toon)" :text="melding(v)!.tekst" :data-veld="staatVoor(v)"></nldd-banner>
        </template>
      </template>
      <!-- A group is a form section with its heading in the header slot. A
           group without a heading shows none. -->
      <nldd-form-section v-else>
        <nldd-title v-if="g.titel" slot="header" :heading-level="headingLevel" size="display-6" :text="g.titel"></nldd-title>
        <nldd-container>
          <template v-for="(v, j) in g.velden" :key="v.veld.naam">
            <nldd-spacer v-if="j > 0" size="16"></nldd-spacer>
            <SpecVeld
              :veld="v"
              :oordeel="oordeel"
              :artikel="artikelen"
              :fout="fouten[v.veld.naam]"
              :heading-level="g.titel ? Math.min(headingLevel + 1, 6) : headingLevel"
              :model-value="waarden[v.veld.naam]"
              @update:model-value="emit('zet', v.veld.naam, $event)"
            />
            <!-- `!` below: inside `v-if="melding(v)"`. -->
            <template v-if="melding(v)">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-banner size="sm" :variant="variant(melding(v)!.toon)" :text="melding(v)!.tekst" :data-veld="staatVoor(v)"></nldd-banner>
            </template>
          </template>
        </nldd-container>
      </nldd-form-section>
    </template>
    <template v-if="bekendeVelden.length && !bekendEerst">
      <nldd-spacer v-if="groepen.length" size="24"></nldd-spacer>
      <BekendeGegevens v-bind="bekendBlok" @bewerk="(n) => emit('bewerk', n)" />
    </template>
  </nldd-container>
</template>

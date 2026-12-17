<script setup lang="ts">
// One field as the law asks it: its type picks the input, and the article it
// rests on stands in the line under it ("Volgens Awb artikel 4:2."), where a
// reader meets it as a sentence rather than as a second label. An amount
// (`amount`) is entered like a number: the field passes on the number as
// typed and converts nothing, so the applicant types it in the unit the field
// declares (eurocents, or whole euros where an older schema writes
// `unit: euro`). This component does not read the unit.
// An empty text or date field is `undefined`: the submission then leaves it
// out, and the cell names it in `missing` (Awb 4:5).
// `herkomst` is the line under a prefilled field: which cell it comes from, or
// that the applicant changed it (voorinvulling.ts). A checkbox (yes or no)
// carries its own label; with a line under it, it stands in an
// nldd-form-field without a label of its own, which holds that line. A table
// (an array with `kolommen`, schema v0.8.20) is a TabelInvoer. A field the
// system fills (`alleenLezen`) shows its value, read-only.
// `label` names the field on the screen, as a UI spec may say it; without it
// the field goes by its name in the regelwerk. `help` is a line under it.
// A field the screen requires (`verplicht`) loses its "Optioneel" badge where
// the law lets it be empty, and the form refuses to submit it empty; the
// validation list under it then says so, as the browser judges it. A
// checkbox it requires has to be checked.
// `regels` makes a text field a multi-line one with that many lines, for an
// answer of a few sentences (`lines` in the UI spec).
// `fout` is what is wrong with what a field holds, once the form judged it,
// such as an IBAN whose check digits do not fit: the field names it in
// `unmet`, and the form around it (FormShell.vue) turns it invalid and moves
// focus to it on submit; the validation list under it says what is wrong, as
// it does for a required field left empty. That holds for every kind of field:
// text, date, number and checkbox.
// A number is read the Dutch way ("30.000" is thirty thousand; waarden.ts).
// A number keeps what was typed while it is no number, and the validation
// list under it holds that against it: the form then does not submit, and the
// field says what it wants, rather than losing the input without a word.
// Shared by the chronolexografie poc and RegelHet.
import { computed, inject, ref, useId, watch } from 'vue';
import { BASIS_NAAM, GETAL, basisNaam, leesbaar, leesGetal } from '../../chronolex/waarden';
import type { Kolom } from '../../chronolex/tabel';
import TabelInvoer from './TabelInvoer.vue';

/** A field of a form, as the kern derives it from the law. */
export interface InvoerVeld {
  naam: string;
  type: string | null;
  mag_leeg?: boolean;
  basis?: string;
  kolommen?: Kolom[];
}

const props = withDefaults(
  defineProps<{
    veld: InvoerVeld;
    modelValue?: unknown;
    herkomst?: string;
    alleenLezen?: boolean;
    label?: string;
    help?: string;
    /** Leave out the line under the field: a group around it carries that line. */
    kaal?: boolean;
    /** The browser's autofill hint, for an input that answers part of a field. */
    autocomplete?: string;
    /** The on-screen keyboard a phone raises for it. */
    keyboard?: string;
    /** How wide the input is, as a CSS length; without it, as wide as the form. */
    width?: string;
    /** Name the article the field rests on under it. Off where a screen of its own holds them. */
    artikel?: boolean;
    /** The form does not submit it empty, whatever the law lets be empty. */
    verplicht?: boolean;
    /** The lines a text field shows; from two up it takes more than one line. */
    regels?: number;
    /** What is wrong with the value of the field, once the form judged it. */
    fout?: string;
    /** The level of a table field's heading, one below the heading the field stands under. */
    headingLevel?: number;
  }>(),
  {
    modelValue: undefined,
    herkomst: '',
    alleenLezen: false,
    label: '',
    help: '',
    kaal: false,
    autocomplete: '',
    keyboard: '',
    width: '',
    artikel: true,
    verplicht: false,
    regels: 0,
    fout: '',
    headingLevel: 3,
  },
);
const naamVanBasis = inject(BASIS_NAAM, (basis: string) => basisNaam(basis));
const emit = defineEmits<{ 'update:modelValue': [waarde: unknown] }>();

const naam = computed(() => props.label || leesbaar(props.veld.naam));
const id = useId();
/** The id of the line that says what is wrong, which the field names as unmet. */
const foutId = `${id}-vorm`;
/** The id of the requirement on a number, unique in the document as nldd-validation-item asks. */
const getalId = `${id}-getal`;
/** The article the field rests on, as a sentence. */
const volgens = computed(() => (props.artikel && props.veld.basis ? `Volgens ${naamVanBasis(props.veld.basis)}.` : ''));
const onder = computed(() => (props.kaal ? '' : [props.help, volgens.value, props.herkomst].filter(Boolean).join(' ')));
const tekst = computed(() => (props.modelValue === undefined || props.modelValue === null ? '' : String(props.modelValue)));

const zet = (waarde: unknown) => emit('update:modelValue', waarde === '' ? undefined : waarde);
const getal = (invoer: string): number | undefined => leesGetal(String(invoer));
const isGetal = computed(() => props.veld.type === 'number' || props.veld.type === 'amount');
/**
 * A value from outside as the number field shows it: a fraction behind a
 * comma, so that reading it back gives the same number ("2,375", where
 * "2.375" would read as thousands).
 */
const alsGetalTekst = (w: unknown): string => (w === undefined || w === null ? '' : typeof w === 'number' ? String(w).replace('.', ',') : String(w));
/** What the number field shows: what was typed, also while it is no number; the value from outside once it differs. */
const getalTekst = ref(alsGetalTekst(props.modelValue));
watch(
  () => props.modelValue,
  (w) => {
    if (getal(getalTekst.value) !== w) getalTekst.value = alsGetalTekst(w);
  },
);
function zetGetal(invoer: string) {
  getalTekst.value = invoer;
  zet(getal(invoer));
}
/** The value an nldd input event carries: on `detail`, else on the native target. */
const uit = (e: Event): string => {
  const detail = (e as CustomEvent<{ value?: unknown; checked?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLInputElement | null)?.value ?? '';
};
const aan = (e: Event): boolean => Boolean((e as CustomEvent<{ checked?: unknown }>).detail?.checked);
</script>

<template>
  <TabelInvoer
    v-if="veld.type === 'array' && veld.kolommen"
    :veld="{ ...veld, kolommen: veld.kolommen }"
    :model-value="Array.isArray(modelValue) ? modelValue : undefined"
    :herkomst="herkomst"
    :alleen-lezen="alleenLezen"
    :label="label"
    :heading-level="headingLevel"
    @update:model-value="emit('update:modelValue', $event)"
  />
  <nldd-form-field v-else-if="veld.type === 'boolean' && (onder || verplicht || fout)">
    <nldd-checkbox-field
      :label="naam"
      :checked="modelValue === true"
      :required="verplicht || undefined"
      :disabled="alleenLezen || undefined"
      :invalid="!!fout || undefined"
      :unmet="fout ? foutId : undefined"
      @change="zet(aan($event))"
    ></nldd-checkbox-field>
    <nldd-validation-list v-if="verplicht || fout">
      <nldd-validation-item v-if="fout" :id="foutId">{{ fout }}</nldd-validation-item>
    </nldd-validation-list>
    <nldd-text slot="help-text" v-if="onder"><p>{{ onder }}</p></nldd-text>
  </nldd-form-field>
  <nldd-checkbox-field
    v-else-if="veld.type === 'boolean'"
    :label="naam"
    :checked="modelValue === true"
    :disabled="alleenLezen || undefined"
    @change="zet(aan($event))"
  ></nldd-checkbox-field>
  <nldd-form-field v-else :label="naam" :optional="(veld.mag_leeg && !verplicht) || undefined">
    <nldd-date-field
      v-if="veld.type === 'date'"
      :value="tekst"
      :required="verplicht || undefined"
      :readonly="alleenLezen || undefined"
      :invalid="!!fout || undefined"
      :unmet="fout ? foutId : undefined"
      @change="zet(uit($event))"
    ></nldd-date-field>
    <nldd-text-field
      v-else-if="isGetal"
      keyboard="decimal"
      :value="getalTekst"
      :required="verplicht || undefined"
      :readonly="alleenLezen || undefined"
      :invalid="!!fout || undefined"
      :unmet="fout ? foutId : undefined"
      @input="zetGetal(uit($event))"
    ></nldd-text-field>
    <nldd-multi-line-text-field
      v-else-if="regels > 1"
      :rows="regels"
      :value="tekst"
      :width="width || undefined"
      :required="verplicht || undefined"
      :readonly="alleenLezen || undefined"
      :invalid="!!fout || undefined"
      :unmet="fout ? foutId : undefined"
      @input="zet(uit($event))"
    ></nldd-multi-line-text-field>
    <nldd-text-field
      v-else
      :value="tekst"
      :autocomplete="autocomplete || undefined"
      :keyboard="keyboard || undefined"
      :width="width || undefined"
      :required="verplicht || undefined"
      :readonly="alleenLezen || undefined"
      :invalid="!!fout || undefined"
      :unmet="fout ? foutId : undefined"
      @input="zet(uit($event))"
    ></nldd-text-field>
    <nldd-validation-list v-if="verplicht || fout || (isGetal && !alleenLezen)">
      <nldd-validation-item v-if="isGetal && !alleenLezen" :id="getalId" :match="GETAL">Een getal, zoals 12 of 3,5</nldd-validation-item>
      <nldd-validation-item v-if="fout" :id="foutId">{{ fout }}</nldd-validation-item>
    </nldd-validation-list>
    <nldd-text slot="help-text" v-if="onder"><p>{{ onder }}</p></nldd-text>
  </nldd-form-field>
</template>

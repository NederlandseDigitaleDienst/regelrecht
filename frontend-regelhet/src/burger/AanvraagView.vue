<script setup lang="ts">
// A new application under the case's own article, or, with `artikel` and
// `op` in the address, one the case offers about a grant
// (`na_toekenning.aanvragen`), such as a duplicate of a card that is lost;
// that one refers to the record that granted. The fields come from the
// law (`GET /api/formulier`); the UI spec says in what order and under which
// headings they stand, how they are named, and where each value comes from.
// What the system fills (the login, the clock, a fixed value, a rule) shows
// read-only, with the value the server will record and its origin; the
// server fills it itself, so the form does not send it. A prefill the UI spec
// has the applicant confirm (`confirm_prefill`) is a checkbox with the value in
// its text, unchecked unless the UI spec says `checked`: checked, the form
// sends the prefill; unchecked, the applicant gives the field anew, in inputs
// that start empty, or with the prefill where the checkbox started checked.
// Under a field a rule checks (`check`), the form shows what that rule says of
// what it holds now, asked with what the system fills; such a message warns,
// but never stops the submission. What is already known stands in a list per
// group, above the questions where the UI spec says `known_first`; a set the
// UI spec has changed together (`edit_with`) opens with one button. What the
// UI spec hides stays off the form. A field the UI spec gives a shape
// (`format`, gedeeld/vorm.ts), such as an IBAN, is judged on submit: while its
// value has another shape the form says so under it and does not submit.
// Where the UI spec holds an applicant to one application at a time
// (`single_open`, gedeeld/eenLopend.ts) and one in the dossier stands in the
// way, the sheet shows no form but a message with the way to that
// application; where the applicant chooses the period on the form, the
// message stands above the form once the period is one applied for, and the
// form has no button to submit.
// Once submitted, the sheet says so and offers to
// open the application in the dossier or to start another. Where the
// transport offers a prediction (`VOORSPELLING`), its panel stands above the
// button and works on what the form holds, on this device.
import { hoofdletter, kleineLetter, leesbaar } from '@regelrecht/frontend-shared/chronolex/waarden';
import { computed, inject, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { longDate } from '../gedeeld/datum';
import { aanvraagformulier, aanvraagVelden, beginwaarden, controlemeldingen, herkomsten, ingevuld, schermveld, voorgevuldeWaarden, zichtbaar } from '../gedeeld/formulier';
import type { Gecontroleerd } from '../gedeeld/formulier';
import { inDeWeg, lopendMelding, wachtOpBesluit } from '../gedeeld/eenLopend';
import { useActie } from '../gedeeld/useActie';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Gram } from '../gedeeld/types';
import { inVorm, vormfouten } from '../gedeeld/vorm';
import { burgerApi } from './api';
import { AANVRAAG, AANVRAAG_WETTEN } from './routes';
import { useBurger } from './useBurger';
import { VOORSPELLING } from './voorspelling';

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ sluit: []; ingediend: [] }>();

const router = useRouter();
const route = useRoute();
/** The application about a grant the address asks for, if the case offers it. */
const overToekenning = computed(() => {
  const artikel = route.query.artikel;
  return typeof artikel === 'string' ? casus.value?.na_toekenning?.aanvragen?.find((a) => a.artikel === artikel) : undefined;
});
const op = computed(() => (typeof route.query.op === 'string' ? route.query.op : undefined));
const artikel = computed(() => overToekenning.value?.artikel ?? casus.value?.artikel);
const { casus, vormen, dossier, stand, wie, fout, laden, laad } = useBurger();
const voorspelling = inject(VOORSPELLING, null);
const waarden = ref<Record<string, unknown>>({});
/** The prefilled fields the applicant chose to change: those are inputs, holding the prefill to start with. */
const bewerkt = ref<Set<string>>(new Set());
// The sheet has two pages: the form, and behind it where each value comes
// from. The article a question rests on is not what you need while answering
// it, and it is worth little under three inputs of one address; it stands on
// a page of its own, which the introduction links to. Which page shows follows
// from the address, so that link is a link and the browser's back button
// returns from it.
// After submitting, the sheet shows what was submitted until it closes or
// another application begins.
const ingediend = ref<Gram | null>(null);
const pagina = computed(() => (ingediend.value ? 'ingediend' : route.hash === AANVRAAG_WETTEN ? 'herkomst' : 'formulier'));
/** What was submitted, in words: `Aanvraag`. */
const soortIngediend = computed(() => hoofdletter(leesbaar((vorm.value?.soort ?? 'aanvraag').toLowerCase())));
// One key per filled-in form: a click sent twice records one application.
const { bezig, fout: melding, voer, nieuweActie } = useActie();

// What this application is about, in a sentence: the thing the case is named
// after, and the cell it is asked from. The title names a thing you apply for
// ("Gehandicaptenparkeerkaart"), so it takes an article here; a case whose
// title does not take "een" needs its own words. An application about a grant
// says it in the case's own words (`overToekenning.uitleg`), so it gets none.
/** Every value the law asks for this application, per article that asks for
 *  it, in the order of the first value of each: what it is called and who
 *  fills it. The ones the system fills are in it too: those are the ones a
 *  reader wonders about most. */
const herkomstPerArtikel = computed(() => {
  const v = vorm.value;
  if (!v) return [];
  const uitSysteem = herkomsten(v);
  const per = new Map<string, { naam: string; tekst: string }[]>();
  for (const veld of v.velden) {
    const scherm = schermveld(veld, vormen.value?.teksten, true);
    const basis = scherm.veld.basis;
    const artikel = basis || 'Zonder artikel';
    const bij = per.get(artikel) ?? [];
    per.set(artikel, bij);
    const wie = uitSysteem[veld.naam];
    bij.push({ naam: veld.naam, tekst: `${scherm.label}: ${wie ? kleineLetter(wie) : 'u vult dit zelf in.'}` });
  }
  return [...per].map(([artikel, gegevens]) => ({ artikel, gegevens }));
});

// The rest of the introduction names the values the law asks, and links them
// to the page that says where each comes from.
// The UI spec may give the sentence itself (`intro`), with the values of the
// form in it, such as the year applied for; without one, or while a value it
// names is still unknown, the sentence below.
const aanhef = computed(() => {
  const c = casus.value;
  if (!c?.titel || overToekenning.value) return '';
  const bekend = {
    ...Object.fromEntries(Object.entries(vorm.value?.systeem ?? {}).flatMap(([naam, hoe]) => ('waarde' in hoe ? [[naam, hoe.waarde]] : []))),
    ...waarden.value,
  };
  const eigen = ingevuld(vormen.value?.aanhef, bekend);
  // With the space before the next sentence: a template trims its own.
  return `${eigen ?? `U vraagt een ${c.titel.toLowerCase()} aan bij ${c.cel_naam}.`} `;
});
/** What the system fills, asked again on what the form holds now (`POST /api/formulier/systeem`), per field. */
const systeemNu = ref<Record<string, unknown>>({});
const vorm = computed(() => {
  const v = artikel.value && vormen.value ? vormen.value.indieningen[artikel.value] : undefined;
  if (!v || !Object.keys(systeemNu.value).length) return v;
  const systeem = Object.fromEntries(
    Object.entries(v.systeem ?? {}).map(([naam, hoe]) => [naam, naam in systeemNu.value ? { ...hoe, waarde: systeemNu.value[naam] } : hoe]),
  );
  return { ...v, systeem };
});
/** What the rules of the checks gave (`check`), and on which fields, from the last answer of the server. */
const gecontroleerd = ref<Gecontroleerd | undefined>();
// A source of what the system fills may read what the applicant fills in, such
// as the year an amount depends on, and so may the rule of a check: ask again
// once the form settles. Only the answer to the last question counts.
let systeemVraag: ReturnType<typeof setTimeout> | undefined;
// Only the answer to the latest question counts: an earlier one that arrives
// late would show what the system fills for a form the applicant has left.
let systeemVolg = 0;
watch(
  () => JSON.stringify(waarden.value),
  () => {
    clearTimeout(systeemVraag);
    // Whatever was asked before is stale now, also when nothing is asked anew.
    systeemVolg++;
    const a = artikel.value;
    const v = artikel.value && vormen.value ? vormen.value.indieningen[artikel.value] : undefined;
    const rekent = Object.values(v?.systeem ?? {}).some((h) => h.bron);
    const controleert = Object.keys(vormen.value?.controles ?? {}).some((naam) => v?.velden.some((f) => f.naam === naam));
    if (!a || !v || !(rekent || controleert)) return;
    systeemVraag = setTimeout(async () => {
      const velden = aanvraagVelden(v, waarden.value, vormen.value?.delen, vormen.value?.voorwaarden, vormen.value?.bevestig_voorinvulling);
      const volg = ++systeemVolg;
      try {
        const antwoord = await burgerApi.systeemwaarden(a, velden);
        if (volg !== systeemVolg) return;
        // Where the system cannot say what it fills, the form keeps what it showed.
        if (!antwoord.systeem_fout) systeemNu.value = antwoord.systeem ?? {};
        gecontroleerd.value = { velden, uitkomsten: antwoord.controles ?? {} };
      } catch {
        // The form keeps what the server gave when it opened; the submission fills anew.
      }
    }, 300);
  },
);
/**
 * Per field a rule checks, the message under it now ([`controlemeldingen`]):
 * on the fields as the form would send them, with what the system fills for
 * the values a text names.
 */
const meldingen = computed(() => {
  const v = vorm.value;
  if (!v || !vormen.value?.controles) return {};
  const nu = aanvraagVelden(v, waarden.value, vormen.value.delen, vormen.value.voorwaarden, vormen.value.bevestig_voorinvulling);
  const systeem = Object.fromEntries(Object.entries(v.systeem ?? {}).flatMap(([naam, hoe]) => ('waarde' in hoe ? [[naam, hoe.waarde]] : [])));
  return controlemeldingen(vormen.value.controles, nu, gecontroleerd.value, { ...systeem, ...nu });
});
const formulier = computed(() =>
  vorm.value
    ? aanvraagformulier(
        vorm.value,
        vormen.value?.teksten,
        wie.value?.identiteit ?? null,
        vormen.value?.volgorde,
        vormen.value?.delen,
        vormen.value?.verplicht,
        bewerkt.value,
        // A prefill the applicant confirms: the checkbox, and the inputs while it is unchecked.
        { spec: vormen.value?.bevestig_voorinvulling, waarden: waarden.value },
      )
    : null,
);

/**
 * The fields of the form in their groups. What the system fills shows as a
 * list, which asks nothing. A field the UI spec shows on a condition
 * (`visible_when`) stands only while it holds: off the form it is required
 * of nobody, and it is not sent.
 */
const velden = computed(() =>
  (formulier.value?.groepen ?? [])
    .flatMap((g) => g.velden)
    .filter((v) => zichtbaar(v.deel?.veld ?? v.veld.naam, vormen.value?.voorwaarden, waarden.value)),
);

/** The fields of the application as the form would send them now. */
const teVersturen = () =>
  vorm.value ? aanvraagVelden(vorm.value, waarden.value, vormen.value?.delen, vormen.value?.voorwaarden, vormen.value?.bevestig_voorinvulling) : {};

/** Whether the applicant tried to submit; from then on a field says what is wrong with its shape. */
const beoordeeld = ref(false);
/** Per field with a shape (`format`), what is wrong with what it holds, once the form was judged. */
const vormFouten = computed(() => (beoordeeld.value ? vormfouten(vormen.value?.veldvorm, teVersturen()) : {}));

/** How the UI spec holds an applicant to one application at a time (`single_open`); only for the case's own application. */
const eenLopend = computed(() => (overToekenning.value ? null : vormen.value?.een_lopend));
/**
 * The application in the dossier that stands in the way of a new one
 * (`single_open`), on what the form holds now and what the system fills: with
 * `per`, only one for the same period.
 */
const lopend = computed(() => {
  const c = casus.value;
  const v = vorm.value;
  if (!c || !v || !eenLopend.value || ingediend.value) return undefined;
  const systeem = Object.fromEntries(Object.entries(v.systeem ?? {}).flatMap(([naam, hoe]) => ('waarde' in hoe ? [[naam, hoe.waarde]] : [])));
  return inDeWeg(eenLopend.value, c, dossier.value, stand.value, { ...systeem, ...teVersturen() });
});
/**
 * Whether the applicant chooses the period on the form: a field of `per` the
 * system does not fill. The form then stays, so another period can be chosen.
 */
const kiestPeriode = computed(() => (eenLopend.value?.per ?? []).some((p) => !(p in (vorm.value?.systeem ?? {})) && vorm.value?.velden.some((f) => f.naam === p)));
/** What the sheet says of the application that stands in the way. */
const lopendTekst = computed(() => (lopend.value ? lopendMelding(eenLopend.value, lopend.value, stand.value) : ''));
const lopendKop = computed(() => (lopend.value && wachtOpBesluit(lopend.value, stand.value) ? 'U hebt al een lopende aanvraag' : 'U hebt deze aanvraag al gedaan'));
/** Whether another application can follow the one just submitted: not where every application of the applicant counts. */
const nogEenMag = computed(() => !eenLopend.value || !!eenLopend.value.per?.length);

/** An empty form, with a key of its own. */
async function begin() {
  ingediend.value = null;
  melding.value = '';
  nieuweActie();
  beoordeeld.value = false;
  gecontroleerd.value = undefined;
  await laad();
  bewerkt.value = new Set();
  waarden.value = formulier.value ? { ...beginwaarden(formulier.value.invullen), ...voorgevuldeWaarden(vorm.value, vormen.value?.teksten, vormen.value?.bevestig_voorinvulling) } : {};
}

// The sheet stays in the DOM so it animates; it loads the form when it opens,
// and an application left half-filled does not come back on the next open.
watch(
  () => props.open,
  (open) => open && begin(),
  { immediate: true },
);

// The day of submission is the server's when it records the application, so
// it is named once it is known, not on the form.
const bevestiging = (g: Gram) =>
  `Ingediend${casus.value ? ` bij ${casus.value.cel_naam}` : ''} op ${longDate(g.recorded_on)}. ` +
  `Dat is de dagtekening van uw ${soortIngediend.value.toLowerCase()}. ` +
  'Het besluit verschijnt in uw dossier zodra een medewerker klaar is.';

/** Open what was just submitted in the dossier, which closes the sheet. */
const bekijk = (g: Gram) => router.push({ name: 'stuk', params: { id: g.id } });
/** Another application under the case's own article, on an empty form. */
async function nogEen() {
  if (route.query.artikel || route.query.op) await router.replace({ path: route.path, hash: AANVRAAG });
  await begin();
}

async function indienen() {
  if (!vorm.value || !casus.value) return;
  if (overToekenning.value && !op.value) {
    melding.value = 'Begin bij het besluit in uw dossier: deze aanvraag gaat over een besluit.';
    return;
  }
  if (lopend.value) return;
  melding.value = '';
  // A value of another shape than the UI spec asks stops the form; its field
  // says what is wrong, and a field without an input of its own, such as a
  // prefill, says so above the button.
  beoordeeld.value = true;
  const fouten = vormfouten(vormen.value?.veldvorm, teVersturen());
  if (Object.keys(fouten).length) {
    const invoer = new Set(velden.value.filter((v) => !v.systeem).map((v) => v.veld.naam));
    const label = (naam: string) => (formulier.value?.groepen ?? []).flatMap((g) => g.velden).find((v) => v.veld.naam === naam)?.label ?? naam;
    melding.value = Object.entries(fouten)
      .filter(([naam]) => !invoer.has(naam))
      .map(([naam, wat]) => `${label(naam)}: ${wat}.`)
      .join(' ');
    return;
  }
  await voer(
    (sleutel) =>
      burgerApi.indienen(
        { artikel: artikel.value, ...(overToekenning.value && op.value ? { op: op.value } : {}), velden: inVorm(vormen.value?.veldvorm, teVersturen()) },
        sleutel,
      ),
    (g) => {
      ingediend.value = g;
      // The dossier beside the sheet shows the new record.
      emit('ingediend');
    },
  );
}
</script>

<template>
  <Teleport to="body">
    <nldd-sheet width="720px" :open="open || undefined" @close="emit('sluit')">
      <nldd-page sticky-header>
        <nldd-top-title-bar
          slot="header"
          heading-level="2"
          :text="pagina === 'herkomst' ? 'Waar deze gegevens vandaan komen' : 'Nieuwe aanvraag'"
          :back-text="pagina === 'herkomst' ? 'Nieuwe aanvraag' : ''"
          :back-href="pagina === 'herkomst' ? AANVRAAG : ''"
          :collapse-anchor="pagina === 'herkomst' ? 'aanvraag-wetten-titel' : pagina === 'formulier' ? 'aanvraag-titel' : undefined"
          :dismiss-text="pagina === 'ingediend' ? 'Sluit' : 'Annuleer'"
        ></nldd-top-title-bar>
        <nldd-simple-section v-if="ingediend">
          <nldd-inline-dialog
            variant="success"
            heading-level="3"
            :text="`${soortIngediend} ingediend`"
            :supporting-text="bevestiging(ingediend)"
          >
            <nldd-button slot="actions" appearance="primary" :text="`Bekijk ${soortIngediend.toLowerCase()}`" @click="bekijk(ingediend)"></nldd-button>
            <nldd-button v-if="nogEenMag" slot="actions" appearance="secondary" :text="`Doe nog een ${soortIngediend.toLowerCase()}`" @click="nogEen"></nldd-button>
          </nldd-inline-dialog>
        </nldd-simple-section>
        <nldd-simple-section v-else-if="pagina === 'herkomst'">
          <nldd-container>
            <nldd-title id="aanvraag-wetten-titel" size="display-2" heading-level="2" text="Waar deze gegevens vandaan komen"></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text>
              <p>Elk gegeven komt uit de wet. Hieronder staat per artikel welke gegevens het vraagt, en wie elk gegeven invult.</p>
            </nldd-text>
            <template v-for="a in herkomstPerArtikel" :key="a.artikel">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title heading-level="3" size="display-6" :text="a.artikel"></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-rich-text>
                <ul>
                  <li v-for="g in a.gegevens" :key="g.naam">{{ g.tekst }}</li>
                </ul>
              </nldd-rich-text>
            </template>
          </nldd-container>
        </nldd-simple-section>
        <nldd-simple-section v-else>
          <nldd-container>
            <nldd-title id="aanvraag-titel" size="display-2"><h2>Nieuwe aanvraag</h2></nldd-title>
            <template v-if="formulier && !(lopend && !kiestPeriode)">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-text>
                <p>
                  {{ aanhef }}Hieronder staan de
                  <nldd-link :href="AANVRAAG_WETTEN" text="gegevens die de wet voor deze beslissing nodig heeft"></nldd-link>.
                  Wat al bekend is, hoeft u niet in te vullen.
                </p>
              </nldd-text>
            </template>
            <nldd-spacer size="24"></nldd-spacer>
            <nldd-activity-indicator v-if="laden"></nldd-activity-indicator>
            <nldd-inline-dialog v-else-if="fout" icon="warning" icon-color="critical" text="Het formulier laadt niet" :supporting-text="fout"></nldd-inline-dialog>
            <!-- One application at a time (`single_open`): no empty form, but the way to the one that stands in the way. -->
            <nldd-inline-dialog
              v-else-if="formulier && lopend && !kiestPeriode"
              data-lopend
              icon="info"
              heading-level="3"
              :text="lopendKop"
              :supporting-text="lopendTekst"
            >
              <nldd-button slot="actions" appearance="primary" text="Bekijk deze aanvraag" @click="bekijk(lopend)"></nldd-button>
            </nldd-inline-dialog>
            <template v-else-if="formulier">
              <template v-if="lopend">
                <nldd-inline-dialog data-lopend heading-level="3" icon="warning" :text="lopendKop" :supporting-text="lopendTekst">
                  <nldd-button slot="actions" appearance="secondary" text="Bekijk deze aanvraag" @click="bekijk(lopend)"></nldd-button>
                </nldd-inline-dialog>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="overToekenning">
                <nldd-text><p>{{ overToekenning.uitleg }}</p></nldd-text>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="overToekenning && !op">
                <nldd-inline-dialog
                  icon="warning"
                  icon-color="critical"
                  text="Het is niet duidelijk waar deze aanvraag over gaat"
                  supporting-text="Begin bij het besluit in uw dossier."
                ></nldd-inline-dialog>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="vorm?.systeem_fout">
                <nldd-inline-dialog
                  icon="warning"
                  icon-color="critical"
                  :text="`Niet alles wat ${casus?.cel_naam ?? 'de organisatie'} invult, is te tonen`"
                  :supporting-text="vorm.systeem_fout"
                ></nldd-inline-dialog>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <!-- The browser judges the fields on submit: a field the UI spec
                   requires that is empty stops it, and nldd-form marks it. -->
              <nldd-form>
                <form @submit.prevent="indienen">
                  <SpecFormulier
                    :velden="velden"
                    :waarden="waarden"
                    :artikelen="false"
                    bekend-kop="We gebruiken de volgende gegevens voor uw aanvraag. Deze zijn al bij ons bekend."
                    :tabellen="vormen?.tabellen"
                    :meldingen="meldingen"
                    :fouten="vormFouten"
                    :bekend-eerst="vormen?.bekend_eerst"
                    :samen="vormen?.samen_aanpassen"
                    @bewerk="(n) => (bewerkt = new Set([...bewerkt, n]))"
                    @zet="(n, v) => (waarden[n] = v)" />
                  <template v-if="open && voorspelling && vorm && artikel && !overToekenning">
                    <nldd-spacer size="24"></nldd-spacer>
                    <component :is="voorspelling" :artikel="artikel" :vorm="vorm" :velden="aanvraagVelden(vorm, waarden, vormen?.delen, vormen?.voorwaarden, vormen?.bevestig_voorinvulling)" :naam="wie?.naam ?? null" />
                  </template>
                  <template v-if="melding">
                    <nldd-spacer size="16"></nldd-spacer>
                    <nldd-inline-dialog icon="warning" icon-color="critical" text="De aanvraag is niet ingediend" :supporting-text="melding"></nldd-inline-dialog>
                  </template>
                  <nldd-form-actions v-if="!lopend">
                    <nldd-button-group orientation="vertical">
                      <nldd-button appearance="primary" type="submit" text="Dien aanvraag in" :loading="bezig || undefined"></nldd-button>
                    </nldd-button-group>
                  </nldd-form-actions>
                </form>
              </nldd-form>
            </template>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>

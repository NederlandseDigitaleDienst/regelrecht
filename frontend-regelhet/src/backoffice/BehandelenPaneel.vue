<script setup lang="ts">
// One submission, for the decider of the cell that holds it: what was
// submitted, and under its title the button "Besluiten". A handler gets
// "Besluit voorbereiden" there instead: the same sheet with the findings,
// the preview and why, without the button that takes the decision. That opens a sheet
// with the findings the deciding article asks of the authority
// (`GET /api/formulier`, `besluiten`), the decision as it would be taken, and
// the button that takes it in one click, with no question after it: the line
// above the button says that it is recorded at once and not undone. Where the
// UI spec asks a confirmation (`confirm`, `bevestiging` of the forms), the
// button opens a dialog first, with what the decision rests on, in the words
// of the UI spec or the screen's own. The
// preview is the server's (`voorvertoning`): it
// runs when the pane opens and again when a finding changes, the chronicles
// change (a fact recorded, an advice received) or the test clock moves. It
// may ask more: a finding a policy leaves to the authority for this case
// (`stil`). The sheet also asks a finding the UI spec names on a condition
// (`ask_when`, `op_voorwaarde` of the decision form) while the submission
// holds the value it names, such as whether a proof of identity was seen for
// an application on paper: a finding the decision can do without, so the
// preview never asks for it. While the condition does not hold, the sheet
// neither asks nor sends it. A handler who prepares the decision to put it
// before the decider answers the same questions on the same sheet.
//
// Where the UI spec says so (`decision_flow: direct`, `besluit_direct` of the
// forms) that sheet is one screen without pages and without a dialog: on top
// the outcome of the preview with the last day to decide, then the findings
// that ask an answer, then folded shut what the system fills and which
// article leaves each finding to the executor, and at the bottom one button:
// "Neem besluit" for a decider, "Leg voor" for a handler where the UI spec
// has a list Te beslissen. Why folds open under the outcome. The words of
// `confirm` stand as a line above the button, and the button records at once.
// While a finding or a required motivation is missing, the field says so and
// the button, switched off, names what is missing.
// The preview and the decision taken show in one view
// (BesluitWeergave.vue), with why and the full chain; for the preview why
// comes only when the decider asks for it. The main pane beside
// the work queue (WerkvoorraadView.vue), which hands it what it loaded.
//
// What answers the submission comes from the server (`stand` of the
// chronicle): its decision stands; another decision took it back and holds a
// new one in its place; or a later record revoked it with nothing in its
// place. Whether it waits for a decision, the server's queue says (`open`:
// the work queue of the executor, or what waits for an external party), and
// nothing else: the button and the sheet show only for a submission in it.
// When the queue names a record to decide after (`na`), such as the receipt
// of a judgment that annulled a decision on objection, the decider decides
// again after it; after a withdrawal nothing waits.
//
// Where the message spec says so (`verzending.na_besluit`) the pane sends the
// message of the decision right after it took the decision, as the button
// "Bericht verzenden" would and on the name of the decider (verzenden.ts):
// only a complete message that goes through the portal. The banner then says
// both, or that the message is not sent yet and why; the button stays for
// that case. The decision stands either way.
//
// With `namens` it is the pane beside the admin panel (BeheerView.vue): the
// submission waits for an external party, such as an appeal for the court,
// is one of what the panel shows of that party (`open`), and the admin
// decides on its behalf through the panel's routes.
//
// What the executor's policy asked of another party for this application,
// such as the examination by the GGD, stands in the timeline of the
// application at the bottom (gedeeld/TijdlijnLijst.vue,
// `GET /api/backoffice/tijdlijn/{id}`). A request made for an earlier
// application of the same person, which this one waits on as well, is not in
// that timeline; the pane shows it on its own (`GET /api/backoffice/verzoeken`),
// from the executor's own records, never from the party's chronicle. A
// record of the executor in the timeline opens in a sheet over the pane
// (StukSheet.vue), not on the Kroniek tab.
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { ontbrekendeBevinding, weigeringInWoorden } from '@regelrecht/frontend-shared/chronolex/weigering';
import { kleineLetter, zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { longDate } from '../gedeeld/datum';
import { geldt, geordend, herkomstenOpStuk, ingevuld, opVolgorde, indieningTitel, isAanvraag, kaalSchermveld, schermveld, stukWaarde } from '../gedeeld/formulier';
import type { Formulierveld, Schermveld } from '../gedeeld/formulier';
import { metMotivering, motivering, motiveringOntbreekt, uitkomsten } from '../gedeeld/motivering';
import Gegevens from '../gedeeld/Gegevens.vue';
import { foutTekst } from '../gedeeld/http';
import { antwoordOp, artikelNaam, celNaam, heeftVerwijzing, herroeping as herroepingVan, herroepingTekst, omschrijving, rolVan, toegewezen, uitkomstTag } from '../gedeeld/keten';
import { grondRij } from '../gedeeld/stuktekst';
import TekstCel from '../gedeeld/TekstCel.vue';
import Verwezen from '../gedeeld/Verwezen.vue';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import { useSchermtitel } from '../gedeeld/schil';
import { voorMedewerker } from '../gedeeld/rollen';
import TabelUitKroniek from '../gedeeld/TabelUitKroniek.vue';
import ElementenPerRol from './ElementenPerRol.vue';
import BriefSheet from '../gedeeld/BriefSheet.vue';
import { berichtHash, heeftBrief } from '../gedeeld/verzending';
import TijdlijnLijst from '../gedeeld/TijdlijnLijst.vue';
import StukSheet from './StukSheet.vue';
import type { Casus, Gram, Ik, Rol, Tabellen, Tijdlijn, Veld, Voorvertoning, Vormen, Waarom } from '../gedeeld/types';
import { useActie } from '../gedeeld/useActie';
import { backofficeApi, beheerApi } from './api';
import BesluitWeergave from './BesluitWeergave.vue';
import { stukLinkIn } from './kroniekStuk';
import ConceptToelichting from './ConceptToelichting.vue';
import Notities from './Notities.vue';
import Voorleggen from './Voorleggen.vue';
import { berichtVan, directeSleutel, nietDirect, verzend } from './verzenden';
import { stapVan, VOORGELEGD } from './beslislijst';
import type { EigenVerzoek, Kroniek, Wachtend } from './api';
import { feitNaam } from './feit';
import { verzoekenBij } from '../gedeeld/verzoek';
import type { VerzoekBij } from '../gedeeld/verzoek';

const props = defineProps<{
  cel: string;
  id: string;
  casus: Casus;
  vormen: Vormen | null;
  wie: Ik | null;
  kronieken: Kroniek[];
  /** Decide on behalf of an external party, on one of its waiting submissions. */
  namens?: boolean;
  /**
   * What waits for a decision, as the server's queue says: the executor's
   * work queue, or what waits for the external party. Undefined until it
   * loaded.
   */
  open?: Wachtend[];
  /** Where the back button leads, in words, such as the list the submission was opened from. */
  terug?: string;
  /** The share in percent the list Te beslissen marks as in the sample, for a decider (`decide_list`). */
  steekproef?: number;
}>();
const emit = defineEmits<{ besloten: []; voorgelegd: [] }>();

const kroniek = computed(() => props.kronieken.find((k) => k.cel === props.cel));
/** The submission as the queue holds it, if it waits for a decision. */
const wachtend = computed(() => props.open?.find((w) => w.stuk.id === props.id));
const gevonden = computed(() => (props.namens ? wachtend.value?.stuk : kroniek.value?.grammen.find((g) => g.id === props.id)) ?? null);
// A submission the panel decided on leaves what waits for the party; the pane
// keeps showing it, with the decision.
const onthouden = ref<Gram | null>(null);
watch(gevonden, (g) => (onthouden.value = g ?? onthouden.value), { immediate: true });
const indiening = computed(() => gevonden.value ?? onthouden.value);
/** Per field a rule derived in the submission, the article of that rule ([`herkomstenOpStuk`]): for the case's application only. */
const herkomstVan = computed(() =>
  indiening.value?.basis === props.casus.artikel ? herkomstenOpStuk(props.vormen?.indieningen[props.casus.artikel]) : {},
);
/** What the account may do at the cell of this pane: none when it only reads it. */
const recht = computed(() => props.wie?.cellen.find((c) => c.cel === props.cel));
/** Whether the account decides here: a decider, or on behalf of an external party the admin panel. */
const mag = computed(() => (props.namens ? (props.wie?.partijen_invoeren ?? false) : (recht.value?.beslissen ?? false)));
/** Whether the account handles here, such as sending the message of a decision: a handler or more. */
const behandelt = computed(() => (props.namens ? mag.value : (recht.value?.behandelen ?? false)));
const api = props.namens ? beheerApi : backofficeApi;
const naamVanCel = (cel: string) => celNaam(cel, props.casus);
/**
 * A record a field refers to, in words: `besluit (beschikking) van 13 oktober
 * 2026`. Searched in every chronicle the panel has: an appeal sits with the
 * court, the decision it contests with the municipality.
 */
const noemStuk = (id: string) => {
  const k = props.kronieken.find((x) => x.grammen.some((g) => g.id === id));
  const g = k?.grammen.find((x) => x.id === id);
  return g && k ? noem(g, rolVan(g, k.stand)) : undefined;
};
/** A record in words with its day: `ontvangst van het afschrift van de uitspraak van 20 november 2026`. */
const noem = (g: Gram, rol: Rol | undefined) =>
  `${omschrijving(g, props.casus, rol).toLowerCase()} van ${longDate(g.recorded_on)}`;
const titel = computed(() =>
  indiening.value
    ? indieningTitel(
        indiening.value,
        props.casus,
        props.vormen,
        props.kronieken.flatMap((k) => k.grammen),
      )
    : 'Aanvraag',
);
useSchermtitel(() => titel.value);

/** The article the submission asks a decision of. */
const besluitArtikel = computed(() => {
  const g = indiening.value;
  return (g && props.vormen?.indieningen[g.basis]?.besluit) || '';
});
/** The decision form of that article. */
const besluitvorm = computed(() => (besluitArtikel.value ? props.vormen?.besluiten[besluitArtikel.value] : undefined));
/** The decision form as `on_form` in the UI spec names it: its kind, then its article. */
const opBesluit = computed(() => ['decision', besluitArtikel.value]);

// The findings the preview found a policy leaves to the authority.
const stil = ref<Veld[]>([]);
/** The findings the UI spec has the system fill: the form does not ask them, the server fills them on the decision. */
const doorSysteem = computed(() => besluitvorm.value?.systeem ?? {});
/** Those of them the UI spec does not hide, with the value the server would record, as a row under the form. */
const systeemwaarden = computed(() => {
  const verborgen = new Set(besluitvorm.value?.verborgen ?? []);
  return Object.fromEntries(
    Object.entries(doorSysteem.value)
      .filter(([naam]) => !verborgen.has(naam))
      .map(([naam, hoe]) => [naam, hoe.waarde]),
  );
});
/**
 * The findings the UI spec has the sheet ask on a condition (`ask_when`)
 * whose condition holds on what the submission holds: each as a field of the
 * sheet. One whose condition does not hold is no question here.
 */
const opVoorwaarde = computed<Veld[]>(() =>
  (besluitvorm.value?.op_voorwaarde ?? []).filter((v) => geldt(v.als, indiening.value?.fields)).map(({ als: _als, ...veld }) => veld),
);
const vragen = computed<Schermveld[]>(() => {
  const verborgen = new Set(besluitvorm.value?.verborgen ?? []);
  const teVragen = (v: Veld) => !(v.naam in doorSysteem.value) && !verborgen.has(v.naam);
  const eigen = (besluitvorm.value?.bevindingen ?? []).filter(teVragen);
  const gevraagd = [...eigen, ...opVoorwaarde.value.filter((v) => teVragen(v) && !eigen.some((e) => e.naam === v.naam))];
  const extra = stil.value.filter((s) => !gevraagd.some((e) => e.naam === s.naam));
  // The texts of a decision: a field may be named otherwise on it than on the application (`on_form`).
  return [...gevraagd, ...extra].map((v) => schermveld(v, props.vormen?.teksten, false, opBesluit.value));
});
const bevindingen = ref<Record<string, unknown>>({});
/**
 * The motivation of the decision as the UI spec gives it per outcome
 * (`motivation`), for the outcome the preview has: a standard text before
 * what the decider adds, and whether the decider must add something, such as
 * on a refusal. Only when the field that holds it is asked on the sheet;
 * without `motivation` the motivation is the decider's alone.
 */
const motiveringNu = computed(() => {
  const spec = props.vormen?.motivering;
  if (!spec || !vragen.value.some((v) => v.veld.naam === spec.field)) return null;
  const besluit = voorvertoning.value?.voorlopig?.besluit;
  // As `toewijzing` says it, which is declared further down.
  const toegewezen = besluit && !voorvertoningFout.value ? toewijzingVan(besluit) : undefined;
  return motivering(spec, uitkomsten(besluit?.outputs, toegewezen), {
    ...(indiening.value?.fields ?? {}),
    ...bevindingen.value,
    ...(besluit?.outputs ?? {}),
  });
});
/** The findings the sheet asks, the motivation named for what it now holds. */
const velden = computed<Formulierveld[]>(() => {
  const m = motiveringNu.value;
  return vragen.value.map((v) => {
    if (!m || v.veld.naam !== m.veld || (!m.standaard && !m.verplicht)) return v;
    const help = [
      m.standaard ? `Standaardmotivering: “${m.standaard}” Wat u hier invult, komt erachter.` : '',
      m.verplicht ? 'Bij dit besluit is een motivering van u verplicht.' : '',
    ]
      .filter(Boolean)
      .join(' ');
    return { ...v, label: m.standaard ? m.label : v.label, help, verplicht: m.verplicht || undefined };
  });
});
/**
 * The findings as the decision takes them: the motivation with its standard
 * text before it, and without a finding asked on a condition (`ask_when`)
 * that the sheet does not ask for this submission.
 */
const teSturen = () => {
  const uit: Record<string, unknown> = { ...zonderLeeg(metMotivering(bevindingen.value, motiveringNu.value)) };
  for (const v of besluitvorm.value?.op_voorwaarde ?? []) if (!vragen.value.some((g) => g.veld.naam === v.naam)) delete uit[v.naam];
  return uit;
};
/**
 * The order the findings stand in on the sheet: those there from the start in
 * the order of the UI spec, and each one the preview asks for later under
 * them, so a new question never pushes in between answers already given.
 */
const verschenen = ref<string[]>([]);
let verschenenVoor = '';
watch(
  [vragen, () => props.id],
  ([nu, id]) => {
    if (id !== verschenenVoor) [verschenenVoor, verschenen.value] = [id, []];
    const nieuw = nu.filter((v) => !verschenen.value.includes(v.veld.naam));
    if (nieuw.length) verschenen.value = [...verschenen.value, ...opVolgorde(nieuw, props.vormen?.volgorde, (v) => v.veld.naam).map((v) => v.veld.naam)];
  },
  { immediate: true },
);
/**
 * Per article, the findings it leaves to the executor, for the page that says
 * where they come from: the articles in the order of their first finding on
 * the form, and under each its findings in that order. Apart from those, per
 * article the findings a policy may still leave to it, which only a later
 * answer can bring onto the form.
 */
const herkomstPerArtikel = computed(() => {
  const per = new Map<string, { punten: string[]; mogelijk: string[] }>();
  const van = (basis: string | undefined) => {
    const artikel = basis ? artikelNaam(basis) : 'Zonder artikel';
    const bij = per.get(artikel) ?? { punten: [], mogelijk: [] };
    per.set(artikel, bij);
    return bij;
  };
  for (const v of geordend(velden.value, verschenen.value).flatMap((g) => g.velden)) van(v.veld.basis).punten.push(v.label);
  const nogNietGevraagd = (voorvertoning.value?.mogelijk ?? []).filter((m) => !velden.value.some((v) => v.veld.naam === m.naam));
  for (const m of opVolgorde(nogNietGevraagd, props.vormen?.volgorde)) van(m.basis).mogelijk.push(schermveld(m, props.vormen?.teksten, false, opBesluit.value).label);
  return [...per].map(([artikel, bij]) => ({ artikel, ...bij }));
});

const voorvertoning = ref<Voorvertoning | null>(null);
const genomen = ref<{ besluit: Gram; waarom: Waarom } | null>(null);
const { bezig, fout: melding, voer } = useActie();

/** What answers the submission now, as the server says; for the executor's own submissions. */
const antwoord = computed(() => (!props.namens && kroniek.value ? antwoordOp(props.id, kroniek.value.stand) : undefined));
/** The last decision on the submission, taken before this screen opened, whether it still stands or not. */
const laatste = computed(() => {
  const a = antwoord.value;
  if (!a || a.soort === 'open') return undefined;
  return kroniek.value?.grammen.find((g) => g.id === a.besluit);
});
/** What revoked the last decision, in a word and in a sentence. */
const herroeping = computed(() => {
  const k = kroniek.value;
  const h = laatste.value && k ? herroepingVan(laatste.value.id, k.stand, k.grammen) : undefined;
  return h && k ? { woord: h.woord, tekst: herroepingTekst(h, props.casus, k.stand), gram: h.gram } : null;
});
/** The decision another record took in the place of the revoked one, which answers the submission now. */
const inDePlaats = computed(() => (antwoord.value?.soort === 'in_de_plaats' ? antwoord.value.nieuw : null));
/** The record to decide after, when the queue says to decide again. */
const na = computed(() => wachtend.value?.na);
/** Whether the submission waits for a decision: when the server's queue holds it, and only then. */
const wacht = computed(() => !!wachtend.value);
/** A decision already on the submission that stands, taken before this screen opened. */
const eerder = computed(() => (antwoord.value?.soort === 'besloten' ? laatste.value : undefined));
const eerderWaarom = ref<Waarom | null>(null);
/** Whether why the earlier decision came out so is being fetched, and why that failed, in words for the screen. */
const eerderWaaromLaadt = ref(false);
const eerderWaaromFout = ref('');
const besluit = computed(() => genomen.value?.besluit ?? eerder.value ?? null);
const waarom = computed(() => genomen.value?.waarom ?? eerderWaarom.value);
const stand = (g: Pick<Gram, 'outputs'>) => toegewezen(g, props.casus);
const inDePlaatsUitkomst = computed(() => (inDePlaats.value ? uitkomstTag(stand(inDePlaats.value)) : null));

// Why the earlier decision came out so is also the statement of reasons in its message: a failure to fetch it is
// shown, and the message cannot be sent without it (bericht.ts reports the missing chain).
async function laadEerder() {
  if (!eerder.value || genomen.value) return;
  eerderWaaromLaadt.value = true;
  eerderWaaromFout.value = '';
  try {
    eerderWaarom.value = await backofficeApi.waarom(eerder.value.id);
  } catch (e) {
    eerderWaarom.value = null;
    eerderWaaromFout.value = foutTekst(e);
  } finally {
    eerderWaaromLaadt.value = false;
  }
}
onMounted(laadEerder);

// The requests of the executor's policy, for the executor's own submissions.
const alleVerzoeken = ref<EigenVerzoek[]>([]);
const verzoekenFout = ref('');
async function laadVerzoeken() {
  if (props.namens) return;
  try {
    alleVerzoeken.value = (await backofficeApi.verzoeken()).verzoeken;
    verzoekenFout.value = '';
  } catch (e) {
    verzoekenFout.value = foutTekst(e);
  }
}
onMounted(laadVerzoeken);

/**
 * Whom this submission waits on and why: its open requests, each in words with
 * the day and the article it was asked by. Nothing once it is decided here.
 */
const wachtOp = computed(() => {
  if (!indiening.value || genomen.value) return null;
  const open = verzoekenBij(indiening.value, alleVerzoeken.value).filter((v) => v.open);
  if (!open.length) return null;
  const wie = [...new Set(open.map((v) => v.aan_naam))];
  const waarom = open.map(
    (v) =>
      `${omschrijving(v.verzoek, props.casus, 'vastlegging')} op ${longDate(v.verzoek.recorded_on)}${v.eerder ? ', bij een eerdere aanvraag' : ''}, volgens ${artikelNaam(v.verzoek.basis)}.`,
  );
  return { tekst: `Wacht op ${wie.join(' en ')}`, waarom: waarom.join(' ') };
});

/** The requests made for an earlier submission that this one waits on as well ([`verzoekenBij`]); the timeline holds the rest. */
const eerdereVerzoeken = computed(() => (indiening.value ? verzoekenBij(indiening.value, alleVerzoeken.value).filter((v) => v.eerder) : []));

/** What became of a request, in words. */
function standVan(v: VerzoekBij): string {
  const gevraagd = `Aan ${v.aan_naam}, op ${longDate(v.verzoek.recorded_on)}`;
  const antwoord = v.antwoord_ontvangen;
  if (!antwoord) return `${gevraagd}. Het antwoord is nog niet binnen.`;
  return `${gevraagd}. ${omschrijving(antwoord, props.casus, 'vastlegging')} op ${longDate(antwoord.recorded_on)}.`;
}

// The preview follows what it depends on. Only the answer to the last
// request counts: a newer request breaks off the one before it, so the
// server drops a preview nobody reads any more while it waits for its turn.
// The preview holds the outcome alone. Why it comes out so (`waarom`) takes
// the decision again with the engine's whole trace, so it comes only when the
// decider asks (`vraagWaarom`), with the same findings; the next preview
// drops it again.
const voorvertoningFout = ref('');
const rekent = ref(false);
const waaromLaadt = ref(false);
const waaromFout = ref('');
let vraag = 0;
let lopend: AbortController | undefined;
async function voorvertonen(waarom = false) {
  const deze = ++vraag;
  lopend?.abort();
  const afbreken = new AbortController();
  lopend = afbreken;
  // Asking why changes no outcome; what shows stays current.
  if (waarom) waaromLaadt.value = true;
  else rekent.value = true;
  waaromFout.value = '';
  try {
    const v = await api.voorvertoning({ op: props.id, na: na.value, bevindingen: teSturen() }, { waarom, signaal: afbreken.signal });
    if (deze !== vraag) return;
    voorvertoning.value = v;
    voorvertoningFout.value = '';
    for (const s of v.stil) if (!stil.value.some((x) => x.naam === s.naam)) stil.value.push(s);
  } catch (e) {
    if (deze !== vraag) return;
    // The outcome on screen still holds when only why failed.
    if (waarom) waaromFout.value = foutTekst(e);
    else voorvertoningFout.value = foutTekst(e);
  } finally {
    if (deze === vraag) {
      rekent.value = false;
      waaromLaadt.value = false;
      lopend = undefined;
    }
  }
}
/** Why the preview comes out so, on request: the same preview, with `waarom`. */
const vraagWaarom = () => voorvertonen(true);
/**
 * Why no decision can be computed yet, in Dutch: what the decision misses,
 * by the label of the UI spec; for a refusal it has no words for, the cell's
 * own message.
 */
const weigering = computed(() => {
  const v = voorvertoning.value;
  if (!v?.geweigerd) return '';
  const woorden = {
    veld: (naam: string) => kaalSchermveld(naam, props.vormen?.teksten).label,
    rol: props.casus.rol ?? 'het bestuursorgaan',
    artikel: artikelNaam,
  };
  return v.weigering
    ? weigeringInWoorden(v.weigering, woorden)
    : `Het besluit is nog niet te berekenen. De melding van het systeem, in het Engels: ${v.geweigerd}`;
});
/**
 * The findings as far as they can change the preview. Of the motivation
 * (`motivation` of the UI spec) only whether the decider filled it: its words
 * change no outcome, and a whole evaluation per pause in typing is what
 * makes a heavy case pile up on the server. The decision itself takes the
 * words as they stand ([`teSturen`]).
 */
const voorvertoningsBevindingen = computed(() => {
  const veld = props.vormen?.motivering?.field;
  if (!veld || !(veld in bevindingen.value)) return JSON.stringify(bevindingen.value);
  const tekst = bevindingen.value[veld];
  return JSON.stringify({ ...bevindingen.value, [veld]: typeof tekst === 'string' ? tekst.trim() !== '' : tekst != null });
});
/**
 * Whether this pane may prepare a decision now, and so shows the sheet with
 * the findings and the preview: a handler or more, on a submission that waits.
 */
const kanVoorbereiden = computed(() => !!indiening.value && !genomen.value && !eerder.value && wacht.value && behandelt.value);
/** Whether this pane may also take the decision: a decider. A handler prepares it and stops before the button. */
const kanBeslissen = computed(() => kanVoorbereiden.value && mag.value);
let wachttijd: ReturnType<typeof setTimeout> | undefined;
watch(
  () => [
    kanVoorbereiden.value,
    props.id,
    na.value,
    // Not the standard motivation: it follows the outcome the preview gave,
    // and asking again for it would only give that outcome a second time.
    voorvertoningsBevindingen.value,
    props.kronieken.map((k) => k.kop).join(','),
    props.open?.length,
    props.casus.vandaag,
  ],
  () => {
    clearTimeout(wachttijd);
    if (!kanVoorbereiden.value) return;
    // What shows is stale from now until the new answer is in.
    rekent.value = true;
    // A finding typed in: ask once it settles.
    wachttijd = setTimeout(() => voorvertonen(), voorvertoning.value ? 300 : 0);
  },
  { immediate: true },
);
onUnmounted(() => {
  clearTimeout(wachttijd);
  lopend?.abort();
});

// The tables of the UI spec beside the submission (`table`), such as the
// numbers it holds next to the records of another cell they come from; for
// every employee, the reader included. Again when a chronicle changes. A
// table of the executor's data (`edit`, `beheertabellen` of the forms) is not
// among them: the panel Gegevens shows it.
/** Whether the table `naam` holds the executor's data (`edit`): the panel Gegevens shows it, this pane never. */
const beheerd = (naam: string) => props.vormen?.beheertabellen?.includes(naam) ?? false;
const tabellen = ref<Tabellen | null>(null);
const tabellenFout = ref('');
async function laadTabellen() {
  if (props.namens || !props.vormen?.tabellen?.some((t) => !beheerd(t.naam))) return;
  try {
    tabellen.value = await backofficeApi.tabellen(props.id);
    tabellenFout.value = '';
  } catch (e) {
    tabellenFout.value = foutTekst(e);
  }
}
watch(() => [props.id, props.vormen?.tabellen?.length, props.kronieken.map((k) => k.kop).join(',')], laadTabellen, { immediate: true });

/** The tables for this employee's role: a table without a role is for every employee. */
const mijnTabellen = computed(() =>
  (tabellen.value?.tabellen ?? []).filter((t) => !beheerd(t.tabel.naam) && (!t.tabel.rol || voorMedewerker(t.tabel.rol, props.wie?.niveau, t.tabel.rol_generiek))),
);
/** Whether an element of the UI spec is for this employee's role, so its block shows. */
const mijnElementen = computed(() => (props.vormen?.elementen ?? []).some((e) => voorMedewerker(e.rol, props.wie?.niveau, e.rol_generiek)));
/** What is known of the submission for the elements of the UI spec: its fields and what its decision gives. */
const bekend = computed(() => ({
  ...(indiening.value?.fields ?? {}),
  ...(voorvertoning.value?.voorlopig?.besluit.outputs ?? {}),
  ...(besluit.value?.outputs ?? {}),
}));

// The timeline of the application, for the executor's own submissions:
// again when a chronicle changes.
const tijdlijn = ref<Tijdlijn | null>(null);
const tijdlijnFout = ref('');
let tijdlijnVraag = 0;
async function laadTijdlijn() {
  if (props.namens) return;
  const deze = ++tijdlijnVraag;
  try {
    const t = await backofficeApi.tijdlijn(props.id);
    if (deze !== tijdlijnVraag) return;
    tijdlijn.value = t;
    tijdlijnFout.value = '';
  } catch (e) {
    if (deze === tijdlijnVraag) tijdlijnFout.value = foutTekst(e);
  }
}
watch(() => props.kronieken.map((k) => k.kop).join(','), laadTijdlijn, { immediate: true });
/** The record of the timeline open in a sheet over this panel, looked up in the chronicles as they now stand. */
const stukId = ref<string | null>(null);
const stukKroniek = computed(() => props.kronieken.find((k) => k.cel === props.casus.cel));
const stuk = computed(() => stukKroniek.value?.grammen.find((g) => g.id === stukId.value) ?? null);
/** A record of the executor opens in that sheet; a record of another cell has no screen on this side. */
function opent(g: Gram) {
  if (g.recording_actor !== props.casus.cel || !stukKroniek.value?.grammen.some((x) => x.id === g.id)) return undefined;
  return () => (stukId.value = g.id);
}

/**
 * The letter about a record of the timeline, such as the acknowledgement of
 * the application, opens in a bottom sheet over this panel, as on the
 * citizen's side (gedeeld/BriefSheet.vue).
 */
function bericht(g: Gram) {
  const t = tijdlijn.value;
  if (!t || !heeftBrief(g, t.stand, props.vormen?.berichten)) return undefined;
  return () => void router.push({ path: route.path, query: route.query, hash: berichtHash(g.id) });
}

/** The submission decided on, with the day it came in to tell it from another of the same person. */
const besluitOver = computed(() => (indiening.value ? `${titel.value} · ${longDate(indiening.value.recorded_on)}` : titel.value));
/**
 * Today and the last day to decide on the submission, for the heading of the
 * findings, where the UI spec names the outcome that holds that day
 * (`deadline`, given here as `uiterste_datum`): from the preview, else from
 * what the submission itself holds. Nothing without it, as before; today
 * alone while the day is not known.
 */
const kopDatums = computed(() => {
  const naam = props.vormen?.uiterste_datum;
  if (!naam) return '';
  const dag = [voorvertoning.value?.voorlopig?.besluit.outputs?.[naam], indiening.value?.outputs?.[naam], indiening.value?.fields?.[naam]].find(
    (w): w is string => typeof w === 'string' && /^\d{4}-\d{2}-\d{2}/.test(w),
  );
  const vandaag = `Vandaag: ${longDate(props.casus.vandaag)}`;
  return dag ? `${vandaag} · ${kaalSchermveld(naam, props.vormen?.teksten).label}: ${longDate(dag)}` : vandaag;
});

/**
 * The addresses of the sheet in which the decider decides: a hash on the
 * address of the submission, as the citizen's new application has one, so a
 * link opens it and the back button closes it. It has two pages: the findings
 * first, then the summary with the decision as it would be taken and the
 * button that takes it. Beside the findings, as on the citizen's new
 * application, a page says which article leaves each to the executor.
 */
const BESLUITEN = '#besluiten';
const SAMENVATTING = '#besluiten-samenvatting';
const HERKOMST = '#besluiten-herkomst';
const route = useRoute();
const router = useRouter();
/** Whether the sheet is one screen (`decision_flow: direct` of the UI spec): no pages and no dialog. */
const direct = computed(() => !!props.vormen?.besluit_direct);
/** Whether the sheet in which the decider decides is open. */
const besluiten = computed(() => [BESLUITEN, SAMENVATTING, HERKOMST].includes(route.hash));
/**
 * The page of that sheet: the findings, where they come from, or the summary.
 * A decision that asks no findings has only the summary.
 */
const pagina = computed(() =>
  direct.value ? 'direct' : route.hash === SAMENVATTING || !velden.value.length ? 'samenvatting' : route.hash === HERKOMST ? 'herkomst' : 'bevindingen',
);
const paginaTitel = computed(() =>
  pagina.value === 'samenvatting' ? `Samenvatting: ${kleineLetter(besluitOver.value)}` : pagina.value === 'direct' ? `Besluiten: ${kleineLetter(besluitOver.value)}` : pagina.value === 'herkomst' ? 'Waar deze punten vandaan komen' : `Besluiten: ${kleineLetter(besluitOver.value)}`,
);
/** The finding on the sheet the preview still needs a judgement on, if the refusal names one. */
const ontbreekt = computed(() => {
  const naam = ontbrekendeBevinding(voorvertoning.value?.weigering);
  return naam && velden.value.some((v) => v.veld.naam === naam) ? naam : '';
});
/** Whether the decider tried to go on without it; from then on that question says what it lacks. */
const verderGeprobeerd = ref(false);
watch([besluiten, () => props.id], () => (verderGeprobeerd.value = false));
/** Whether the UI spec requires a motivation of the decider on this outcome that the sheet does not hold yet. */
const motiveringMist = computed(() => motiveringOntbreekt(bevindingen.value, motiveringNu.value));
const fouten = computed(() =>
  verderGeprobeerd.value && ontbreekt.value ? { [ontbreekt.value]: 'Een oordeel: het besluit kan niet zonder deze bevinding.' } : {},
);
/**
 * On the one screen (`direct`) what is missing stands at its field from the
 * start, not after a try: the finding the decision cannot do without, or the
 * motivation the UI spec requires on this outcome.
 */
const directFouten = computed(() => {
  if (ontbreekt.value) return { [ontbreekt.value]: 'Een oordeel: het besluit kan niet zonder deze bevinding.' };
  const m = motiveringNu.value;
  return m && motiveringMist.value ? { [m.veld]: 'Bij dit besluit is een motivering van u verplicht.' } : {};
});
/** What the one screen still misses before its button works, in the words of the field; nothing when it can go. */
const nogNodig = computed(() => {
  const naam = ontbreekt.value || (motiveringMist.value ? motiveringNu.value?.veld : '');
  return naam ? (velden.value.find((v) => v.veld.naam === naam)?.label ?? naam) : '';
});
/** Whether the one screen has an outcome that is current and complete: then its button works at once. */
const kanDirect = computed(
  () => !!voorvertoning.value?.voorlopig && !voorvertoningFout.value && !rekent.value && !nogNodig.value,
);
/** What the button of the one screen says: what it does, or switched off what is still missing. */
const directKnop = (doet: string) => (nogNodig.value ? `Nog nodig: ${kleineLetter(nogNodig.value)}` : doet);

// Where a handler puts the submission before the decider from the one screen
// (`decide_list`): whether it is there already, from the notes.
const stappen = ref<Awaited<ReturnType<typeof backofficeApi.notities>>>([]);
const legtVoor = computed(() => direct.value && !props.namens && !!props.vormen?.beslislijst && kanVoorbereiden.value && !kanBeslissen.value);
const alVoorgelegd = computed(() => stapVan(stappen.value, props.id)?.soort === VOORGELEGD);
/** Counts what this pane wrote to the list, so the block under the title reads the notes again. */
const voorgelegdKeer = ref(0);
async function laadStappen() {
  if (!legtVoor.value) return;
  stappen.value = await backofficeApi.notities().catch(() => stappen.value);
}
watch([legtVoor, () => props.id], laadStappen, { immediate: true });
/** Put the submission before the decider, in one click; advice goes with the block under the title. */
async function legVoor() {
  if (bezig.value || !kanDirect.value) return;
  await voer(
    () => backofficeApi.notitieSchrijven(props.id, '', VOORGELEGD),
    (n) => {
      stappen.value = [...stappen.value, n];
      voorgelegdKeer.value += 1;
      sluitBesluiten();
      emit('voorgelegd');
    },
  );
}
const bevindingenEl = ref<HTMLElement>();
async function verder() {
  if (!ontbreekt.value && !motiveringMist.value) return naarSamenvatting();
  verderGeprobeerd.value = true;
  await nextTick();
  bevindingenEl.value?.querySelector('[invalid]')?.closest('nldd-form-field')?.scrollIntoView?.({ block: 'center', behavior: 'smooth' });
}
/** Why the button did not ask yet; it goes once the preview changes or the sheet opens again. */
const nogNiet = ref('');
watch([voorvertoning, voorvertoningFout, besluiten, rekent], () => (nogNiet.value = ''));
/**
 * Whether the decision as previewed grants the application. Undefined when
 * the submission is no application, such as an objection, or when the preview
 * on screen does not say: it failed or computes no decision.
 */
const toewijzing = computed(() => {
  const v = voorvertoning.value?.voorlopig;
  return v && !voorvertoningFout.value ? toewijzingVan(v.besluit) : undefined;
});
/** Whether decision `g` grants the submission, when that is an application; undefined otherwise. */
function toewijzingVan(g: Pick<Gram, 'outputs'>): boolean | undefined {
  return indiening.value && isAanvraag(indiening.value, props.casus) ? stand(g) : undefined;
}
/** The button that takes the decision names what it does, as an order: a direct action. A refusal is a destructive one. */
const beslisKnop = computed(() => (toewijzing.value === true ? 'Wijs aanvraag toe' : toewijzing.value === false ? 'Wijs aanvraag af' : 'Neem besluit'));
/** What the button does, above it: the decision as previewed, with what is known now, recorded at once. */
const gevolg = computed(() => {
  const wat = toewijzing.value === true ? 'wordt de aanvraag toegewezen' : toewijzing.value === false ? 'wordt de aanvraag afgewezen' : 'wordt het besluit genomen';
  return `Met de knop hieronder ${wat} zoals hierboven staat, met de bevindingen en de kroniek van dit moment. Het besluit wordt direct vastgelegd en is niet terug te draaien.`;
});
/** On the findings page, above the way on: how the application would be decided on these findings. */
const uitkomst = computed(() =>
  toewijzing.value === undefined
    ? undefined
    : `Op basis van deze bevindingen wordt de aanvraag ${toewijzing.value ? 'toegewezen' : 'afgewezen'}.`,
);

/** Whether the confirmation the UI spec asks before a decision is open. */
const bevestigen = ref(false);
watch([besluiten, () => props.id], () => (bevestigen.value = false));
/**
 * The confirmation the UI spec asks before a decision is recorded, if it asks
 * one: its question, the line under it, and its buttons, in the words of the
 * UI spec where it gives them. The line may name values the decision rests on
 * (`{field}`); with one that has no value, the screen's own line stands.
 */
const bevestiging = computed(() => {
  const b = props.vormen?.bevestiging;
  if (!b) return null;
  const bekendNu = {
    ...(indiening.value?.fields ?? {}),
    ...bevindingen.value,
    ...(voorvertoning.value?.voorlopig?.besluit.outputs ?? {}),
  };
  return {
    titel: b.title || 'Weet u zeker dat u dit besluit neemt?',
    tekst: ingevuld(b.text, bekendNu) ?? 'Het besluit wordt direct vastgelegd en is niet terug te draaien. Hieronder staat waarop het rust.',
    ja: b.confirm || beslisKnop.value,
    nee: b.cancel || 'Terug naar de samenvatting',
  };
});
/**
 * What the decision rests on, for the confirmation: what it is about, its
 * outcome, the article it is taken under and every finding given, in the
 * order of the sheet and the words of the UI spec.
 */
const waaropBesloten = computed(() => {
  const rijen = [{ label: 'Besluit over', waarde: besluitOver.value }];
  if (toewijzing.value !== undefined) rijen.push({ label: 'Uitkomst', waarde: toewijzing.value ? 'Toewijzen' : 'Afwijzen' });
  const basis = voorvertoning.value?.voorlopig?.besluit.basis;
  if (basis) rijen.push({ label: 'Op grond van', waarde: grondRij(basis, props.vormen).waarde });
  // The motivation whole, standard text included, under the field's own name.
  const gegeven = metMotivering(bevindingen.value, motiveringNu.value);
  for (const v of geordend(vragen.value, verschenen.value).flatMap((g) => g.velden)) {
    const w = gegeven[v.veld.naam];
    if (w !== undefined && w !== null && w !== '') rijen.push({ label: v.label, waarde: stukWaarde(v.veld.naam, w, props.vormen?.teksten, noemStuk) });
  }
  return rijen;
});

/**
 * Take the decision the summary shows. While the preview is being updated,
 * say so instead: the button names the outcome of the preview, and a stale
 * one may name the wrong one. Where the UI spec asks a confirmation, open it
 * first; its own button takes the decision.
 */
function neem() {
  melding.value = '';
  const bevestigd = bevestigen.value;
  bevestigen.value = false;
  if (rekent.value) nogNiet.value = 'De voorvertoning wordt nog bijgewerkt. Kijk of de uitkomst klopt en probeer het dan opnieuw.';
  else if (motiveringMist.value) nogNiet.value = 'Bij dit besluit is een motivering van u verplicht. Vul die aan bij Besluiten.';
  else if (bevestiging.value && !bevestigd && !direct.value) bevestigen.value = true;
  else void beslissen();
}

function openBesluiten() {
  melding.value = '';
  if (!besluiten.value) void router.push({ path: route.path, query: route.query, hash: BESLUITEN });
}
function naarSamenvatting() {
  void router.push({ path: route.path, query: route.query, hash: SAMENVATTING });
}
function sluitBesluiten() {
  if (besluiten.value) void router.push({ path: route.path, query: route.query });
}

/**
 * What became of the message of the decision this pane just took, where the
 * message spec has the screen send it right after the decision
 * (`verzending.na_besluit`): sent, or not, with why. Null without that key,
 * and for a decision entered on behalf of an external party.
 */
const directVerzonden = ref<{ verzonden: boolean; waarom: string } | null>(null);
watch(
  () => props.id,
  () => (directVerzonden.value = null),
);
/**
 * Send the message of the decision just taken, as the button "Bericht
 * verzenden" would, on the name of the decider: only a complete message that
 * goes through the portal (verzenden.ts `nietDirect`). A failure leaves the
 * decision as it is and the button where it was. One key per decision: a
 * second try sends nothing twice.
 */
async function verzendDirect(g: { besluit: Gram; waarom: Waarom }) {
  const spec = props.vormen?.berichten;
  if (props.namens || !spec?.verzending?.na_besluit) return;
  const grammen = [...(kroniek.value?.grammen ?? []).filter((x) => x.id !== g.besluit.id), g.besluit];
  try {
    const model = berichtVan({ gram: g.besluit, grammen, vormen: props.vormen, waarom: g.waarom, celNaam: naamVanCel });
    const waarom = nietDirect(model, spec);
    if (waarom || !model) {
      directVerzonden.value = { verzonden: false, waarom };
      return;
    }
    await verzend(model, g.besluit, grammen, spec, directeSleutel(g.besluit.id));
    directVerzonden.value = { verzonden: true, waarom: '' };
  } catch (e) {
    directVerzonden.value = { verzonden: false, waarom: foutTekst(e) };
  }
}

async function beslissen() {
  if (bezig.value) return;
  await voer(
    (sleutel) => api.beslissen({ op: props.id, na: na.value, bevindingen: teSturen() }, sleutel),
    async (g) => {
      genomen.value = g;
      sluitBesluiten();
      // The decision stands, whatever becomes of its message.
      await verzendDirect(g);
      emit('besloten');
      await laadVerzoeken();
    },
  );
}
</script>

<template>
  <nldd-page landmarks="page" sticky-header :accessible-label="titel">
    <nldd-top-title-bar slot="header" :text="titel" :back-text="terug ?? (namens ? 'Beheerpaneel' : 'Aanvragen')" collapse-anchor="indiening-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-inline-dialog
        v-if="!indiening"
        :text="namens ? 'Deze aanvraag wacht niet op een externe partij' : 'Deze aanvraag staat niet in een kroniek die u mag lezen'"
      ></nldd-inline-dialog>
      <nldd-container v-else>
        <template v-if="namens">
          <nldd-banner
            variant="neutral"
            :text="`U voert dit besluit in namens ${naamVanCel(cel)}`"
            supporting-text="De kroniek legt vast dat het via het beheerpaneel is ingevoerd, door uw account."
          ></nldd-banner>
          <nldd-spacer size="24"></nldd-spacer>
        </template>
        <nldd-title
          id="indiening-titel"
          size="display-3"
          heading-level="3"
          :text="titel"
          :supporting-text="`Ontvangen ${longDate(indiening.recorded_on)} door ${naamVanCel(indiening.recording_actor)}`"
        ></nldd-title>
        <template v-if="kanVoorbereiden">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-button-group orientation="horizontal">
            <nldd-button :appearance="kanBeslissen ? 'primary' : 'secondary'" :text="kanBeslissen ? 'Besluiten' : 'Besluit voorbereiden'" @click="openBesluiten"></nldd-button>
          </nldd-button-group>
        </template>
        <template v-if="wachtOp">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-banner variant="neutral" icon="time" :text="wachtOp.tekst" :supporting-text="wachtOp.waarom"></nldd-banner>
        </template>
        <!-- Where the UI spec has a list Te beslissen: put before the decider, or sent back. -->
        <template v-if="!namens && vormen?.beslislijst && wacht && !genomen">
          <nldd-spacer size="16"></nldd-spacer>
          <Voorleggen :key="`${id}-${voorgelegdKeer}`" :over="id" :beslist="mag" :steekproef="steekproef" @gewijzigd="(laadStappen(), emit('voorgelegd'))" />
        </template>
        <nldd-spacer size="24"></nldd-spacer>
        <Gegevens
          :waarden="indiening.fields"
          :teksten="vormen?.teksten"
          :volgorde="vormen?.volgorde"
          :noem="noemStuk"
          :herkomst="herkomstVan"
          :bij="[grondRij(indiening.basis, vormen, indiening.fields)]"
          :formulier="indiening.basis"
          label="Gegevens van de aanvraag"
        />

        <template v-if="tabellenFout">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-inline-dialog icon="warning" icon-color="critical" text="De tabellen laden niet" :supporting-text="tabellenFout"></nldd-inline-dialog>
        </template>
        <template v-for="t in mijnTabellen" :key="t.tabel.naam">
          <nldd-spacer size="24"></nldd-spacer>
          <TabelUitKroniek
            :tabel="t.tabel"
            :rijen="t.rijen"
            :leeg="t.leeg"
            :cel-naam="(cel: string) => tabellen?.cel_namen[cel] ?? naamVanCel(cel)"
            :teksten="vormen?.teksten"
            :stuk-link="stukLinkIn(kronieken)"
          />
        </template>

        <template v-if="!namens && mijnElementen">
          <nldd-spacer size="24"></nldd-spacer>
          <ElementenPerRol :elementen="vormen?.elementen" :niveau="wie?.niveau" :waarden="bekend" :teksten="vormen?.teksten" :tabellen="vormen?.tabellen" />
        </template>

        <template v-if="verzoekenFout">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-inline-dialog icon="warning" icon-color="critical" text="Wat aan anderen is gevraagd, laadt niet" :supporting-text="verzoekenFout"></nldd-inline-dialog>
        </template>
        <template v-if="eerdereVerzoeken.length">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-title
            heading-level="4"
            size="display-5"
            text="Gevraagd bij een eerdere aanvraag"
            supporting-text="Deze aanvraag wacht ook op het antwoord."
          ></nldd-title>
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-list appearance="box-base" accessible-label="Gevraagd bij een eerdere aanvraag">
            <nldd-list-item v-for="v in eerdereVerzoeken" :key="v.verzoek.id" size="md">
              <nldd-text-cell :text="omschrijving(v.verzoek, casus, 'vastlegging')" :supporting-text="standVan(v)"></nldd-text-cell>
              <nldd-cell>
                <nldd-tag :text="v.open ? 'Loopt' : 'Antwoord binnen'" :color="v.open ? 'warning' : 'success'" size="sm"></nldd-tag>
              </nldd-cell>
            </nldd-list-item>
          </nldd-list>
        </template>

        <template v-if="laatste && herroeping && !genomen">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-title heading-level="4" size="display-5" text="Het eerdere besluit">
            <nldd-badge slot="end" :text="herroeping.woord" color="warning" size="sm"></nldd-badge>
          </nldd-title>
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-banner
            variant="warning"
            :text="`Het besluit van ${longDate(laatste.recorded_on)} geldt niet meer`"
            :supporting-text="`${herroeping.tekst}.`"
          ></nldd-banner>
          <nldd-spacer size="16"></nldd-spacer>
          <Gegevens :waarden="laatste.outputs" :teksten="vormen?.teksten" :tabellen="vormen?.tabellen" label="Uitkomst van het eerdere besluit" />
        </template>

        <template v-if="inDePlaats && herroeping && !genomen">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-title
            heading-level="4"
            size="display-5"
            text="Het geldende besluit"
            :supporting-text="`Genomen in de plaats van het eerdere besluit. ${herroeping.tekst}.`"
          >
            <nldd-tag
              v-if="inDePlaatsUitkomst"
              slot="end"
              :text="inDePlaatsUitkomst.tekst"
              :color="inDePlaatsUitkomst.kleur"
            ></nldd-tag>
          </nldd-title>
          <nldd-spacer size="8"></nldd-spacer>
          <Gegevens :waarden="inDePlaats.outputs" :teksten="vormen?.teksten" :tabellen="vormen?.tabellen" label="Uitkomst van het geldende besluit" />
        </template>

        <template v-if="besluit">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-banner
            v-if="genomen && directVerzonden && !directVerzonden.verzonden"
            variant="warning"
            text="Besluit genomen; het bericht is nog niet verzonden"
            :supporting-text="directVerzonden.waarom"
          ></nldd-banner>
          <nldd-banner
            v-else
            :variant="genomen ? 'success' : 'neutral'"
            :text="genomen ? (directVerzonden ? 'Besluit genomen en bericht verzonden' : 'Het besluit is genomen') : `Op deze aanvraag is besloten op ${longDate(besluit.recorded_on)}`"
          ></nldd-banner>
          <nldd-spacer size="24"></nldd-spacer>
          <BesluitWeergave
            :besluit="besluit"
            :waarom="waarom"
            :waarom-laadt="!genomen && eerderWaaromLaadt"
            :waarom-fout="genomen ? '' : eerderWaaromFout"
            :casus="casus"
            :vormen="vormen"
            :cel-naam="naamVanCel"
            :grammen="kroniek?.grammen"
            :toegewezen="toewijzingVan(besluit)"
            :verzenden="behandelt"
            @verzonden="emit('besloten')"
          />
          <template v-if="!namens && wie?.concepttoelichting">
            <nldd-spacer size="24"></nldd-spacer>
            <ConceptToelichting :key="besluit.id" :besluit="besluit.id" />
          </template>
        </template>
        <template v-else-if="wacht && !mag">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-inline-dialog icon="info" text="Een beslisser van deze cel neemt het besluit"></nldd-inline-dialog>
        </template>

        <!-- The employees' own notes, where the UI spec keeps them: no part of the submission. -->
        <template v-if="!namens && vormen?.notities">
          <nldd-spacer size="24"></nldd-spacer>
          <Notities :key="id" :over="id" />
        </template>
        <template v-if="!namens">
          <nldd-spacer size="24"></nldd-spacer>
          <TijdlijnLijst
            :tijdlijn="tijdlijn"
            :fout="tijdlijnFout"
            :casus="casus"
            kant="medewerker"
            :teksten="vormen?.teksten"
            :huidig="id"
            :opent="opent"
            :bericht="bericht"
          />
        </template>
      </nldd-container>
    </nldd-simple-section>
  </nldd-page>

  <Teleport to="body">
    <nldd-sheet width="720px" :open="besluiten && kanVoorbereiden ? true : undefined" accessible-label="Besluiten" @close="sluitBesluiten">
      <nldd-page :key="pagina" sticky-header>
        <nldd-top-title-bar
          slot="header"
          heading-level="2"
          :text="paginaTitel"
          :back-text="pagina !== 'bevindingen' && pagina !== 'direct' && velden.length ? 'Besluiten' : ''"
          :back-href="pagina !== 'bevindingen' && pagina !== 'direct' && velden.length ? BESLUITEN : ''"
          dismiss-text="Annuleer"
          :collapse-anchor="`${pagina}-titel`"
        ></nldd-top-title-bar>
        <nldd-simple-section v-if="kanVoorbereiden">
          <!-- One screen (`decision_flow: direct`): outcome, findings, what the system fills, one button. -->
          <nldd-container v-if="pagina === 'direct'" data-besluit-direct>
            <nldd-title id="direct-titel" size="display-2" heading-level="2" text="Besluiten" :supporting-text="besluitOver"></nldd-title>
            <template v-if="kopDatums">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-text color="secondary"><p>{{ kopDatums }}</p></nldd-text>
            </template>
            <nldd-spacer size="24"></nldd-spacer>
            <template v-if="na">
              <nldd-banner
                variant="neutral"
                text="Opnieuw beslissen"
                :supporting-text="`Het nieuwe besluit volgt op ${noemStuk(na) ?? 'het stuk dat het eerdere besluit vernietigde'}.`"
              ></nldd-banner>
              <nldd-spacer size="24"></nldd-spacer>
            </template>

            <!-- 1. The outcome of the preview. -->
            <div data-deel="uitkomst">
              <nldd-banner v-if="voorvertoningFout" variant="critical" text="De voorvertoning lukt niet" :supporting-text="voorvertoningFout"></nldd-banner>
              <nldd-activity-indicator v-else-if="!voorvertoning" text="Het besluit wordt berekend" show-text></nldd-activity-indicator>
              <nldd-banner
                v-else-if="voorvertoning.geweigerd && !ontbreekt"
                variant="warning"
                text="Er is nog geen besluit te berekenen"
                :supporting-text="weigering"
              ></nldd-banner>
              <nldd-text v-else-if="ontbreekt" color="secondary"><p>De uitkomst volgt zodra het punt hieronder is beantwoord.</p></nldd-text>
              <BesluitWeergave
                v-else-if="voorvertoning.voorlopig"
                :besluit="voorvertoning.voorlopig.besluit"
                :waarom="voorvertoning.voorlopig.waarom"
                :waarom-te-vragen="!rekent"
                :waarom-laadt="waaromLaadt"
                :waarom-fout="waaromFout"
                :casus="casus"
                :vormen="vormen"
                :cel-naam="naamVanCel"
                :grammen="kroniek?.grammen"
                :toegewezen="toewijzing"
                :niveau="3"
                voorlopig
                inklapbaar
                @waarom="vraagWaarom"
              />
              <template v-if="rekent && voorvertoning">
                <nldd-spacer size="8"></nldd-spacer>
                <nldd-text size="sm" color="secondary" role="status"><p>De uitkomst wordt bijgewerkt.</p></nldd-text>
              </template>
            </div>

            <!-- 2. The findings that ask an answer. -->
            <div v-if="velden.length" data-deel="bevindingen">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title heading-level="3" size="display-5" :text="velden.length === 1 ? 'Nog te beantwoorden' : 'Te beantwoorden'"></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <SpecFormulier
                :velden="velden"
                :waarden="bevindingen"
                :volgorde="verschenen"
                :artikelen="false"
                :fouten="directFouten"
                oordeel
                @zet="(n, v) => (bevindingen[n] = v)"
              />
            </div>

            <!-- 3. Folded shut: what the system fills, and where the findings come from. -->
            <div data-deel="systeem">
              <template v-if="Object.keys(systeemwaarden).length || (voorvertoning?.voorlopig && voorvertoning.automatisch?.length)">
                <nldd-spacer size="24"></nldd-spacer>
                <details data-systeem>
                  <summary><nldd-text><span>Wat het systeem invult</span></nldd-text></summary>
                  <template v-if="Object.keys(systeemwaarden).length">
                    <nldd-spacer size="8"></nldd-spacer>
                    <Gegevens :waarden="systeemwaarden" :teksten="vormen?.teksten" :volgorde="vormen?.volgorde" label="Vult het systeem in" />
                  </template>
                  <template v-if="voorvertoning?.voorlopig && voorvertoning.automatisch?.length">
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-text color="secondary"><p>Daarna legt het systeem zelf vast:</p></nldd-text>
                    <nldd-list appearance="box-base" accessible-label="Wat het systeem daarna zelf vastlegt">
                      <nldd-list-item v-for="(a, i) in voorvertoning.automatisch" :key="i" size="md">
                        <TekstCel :text="feitNaam(a.feit)" :supporting-text="`Volgens ${artikelNaam(a.artikel)}`" />
                      </nldd-list-item>
                    </nldd-list>
                  </template>
                </details>
              </template>
              <template v-if="herkomstPerArtikel.length">
                <nldd-spacer size="8"></nldd-spacer>
                <details data-herkomst>
                  <summary>
                    <nldd-text><span>Punten die de wet aan {{ naamVanCel(cel) }} overlaat</span></nldd-text>
                  </summary>
                  <template v-for="a in herkomstPerArtikel" :key="a.artikel">
                    <nldd-spacer size="8"></nldd-spacer>
                    <nldd-text>
                      <p><Verwezen v-if="heeftVerwijzing(a.artikel)" :tekst="a.artikel" /><template v-else>{{ a.artikel }}</template></p>
                    </nldd-text>
                    <nldd-rich-text>
                      <ul>
                        <li v-for="p in a.punten" :key="p">{{ p }}</li>
                        <li v-for="p in a.mogelijk" :key="`m-${p}`">{{ p }} (kan nog gevraagd worden, afhankelijk van eerdere antwoorden)</li>
                      </ul>
                    </nldd-rich-text>
                  </template>
                </details>
              </template>
            </div>

            <!-- 4. One button per role. -->
            <div data-deel="knop">
              <template v-if="melding">
                <nldd-spacer size="24"></nldd-spacer>
                <nldd-banner variant="critical" text="Dat lukt niet" :supporting-text="melding"></nldd-banner>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <template v-if="kanBeslissen">
                <!-- The words of `confirm` of the UI spec, or the screen's own: a line, no dialog. -->
                <nldd-text data-bevestigregel>
                  <p>{{ bevestiging?.tekst ?? 'Het besluit wordt direct vastgelegd en is niet terug te draaien.' }}</p>
                </nldd-text>
                <nldd-spacer size="16"></nldd-spacer>
                <nldd-button-group orientation="vertical">
                  <nldd-button
                    :appearance="toewijzing === false ? 'destructive' : 'primary'"
                    :text="directKnop('Neem besluit')"
                    :loading="bezig || undefined"
                    :disabled="!kanDirect || undefined"
                    @click="kanDirect && neem()"
                  ></nldd-button>
                </nldd-button-group>
              </template>
              <template v-else-if="legtVoor">
                <nldd-inline-dialog v-if="alVoorgelegd" icon="info" text="Voorgelegd aan de beslisser"></nldd-inline-dialog>
                <template v-else>
                  <nldd-text><p>De beslisser krijgt deze aanvraag in de lijst Te beslissen. Een advies kunt u erbij zetten onder de titel van de aanvraag.</p></nldd-text>
                  <nldd-spacer size="16"></nldd-spacer>
                  <nldd-button-group orientation="vertical">
                    <nldd-button
                      appearance="primary"
                      :text="directKnop('Leg voor')"
                      :loading="bezig || undefined"
                      :disabled="!kanDirect || undefined"
                      @click="legVoor"
                    ></nldd-button>
                  </nldd-button-group>
                </template>
              </template>
              <nldd-inline-dialog v-else icon="info" text="Een beslisser van deze cel neemt het besluit"></nldd-inline-dialog>
            </div>
          </nldd-container>

          <nldd-container v-else-if="pagina === 'bevindingen'" ref="bevindingenEl">
            <nldd-title id="bevindingen-titel" size="display-2" heading-level="2" text="Besluiten" :supporting-text="besluitOver"></nldd-title>
            <template v-if="kopDatums">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-text color="secondary"><p>{{ kopDatums }}</p></nldd-text>
            </template>
            <nldd-spacer size="24"></nldd-spacer>
            <template v-if="na">
              <nldd-banner
                variant="neutral"
                text="Opnieuw beslissen"
                :supporting-text="`Het nieuwe besluit volgt op ${noemStuk(na) ?? 'het stuk dat het eerdere besluit vernietigde'}.`"
              ></nldd-banner>
              <nldd-spacer size="24"></nldd-spacer>
            </template>
            <nldd-text>
              <p>
                Hieronder staan de
                <nldd-link :href="HERKOMST" :text="`punten die de wet aan ${naamVanCel(cel)} overlaat`"></nldd-link>.
              </p>
            </nldd-text>
            <nldd-spacer size="16"></nldd-spacer>
            <SpecFormulier
              :velden="velden"
              :waarden="bevindingen"
              :volgorde="verschenen"
              :artikelen="false"
              :fouten="fouten"
              oordeel
              @zet="(n, v) => (bevindingen[n] = v)"
            />
            <template v-if="Object.keys(systeemwaarden).length">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title heading-level="3" size="display-6" text="Vult het systeem in" supporting-text="Volgens de UI-beschrijving; het systeem legt ze vast bij het besluit."></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <Gegevens :waarden="systeemwaarden" :teksten="vormen?.teksten" :volgorde="vormen?.volgorde" label="Vult het systeem in" />
            </template>
            <nldd-spacer size="24"></nldd-spacer>
            <nldd-banner v-if="voorvertoningFout" variant="critical" text="De voorvertoning lukt niet" :supporting-text="voorvertoningFout"></nldd-banner>
            <nldd-activity-indicator v-else-if="!voorvertoning" text="Het besluit wordt berekend" show-text></nldd-activity-indicator>
            <nldd-banner
              v-else-if="voorvertoning.geweigerd && !ontbreekt"
              variant="warning"
              text="Er is nog geen besluit te berekenen"
              :supporting-text="weigering"
            ></nldd-banner>
            <template v-else-if="voorvertoning.voorlopig || ontbreekt">
              <template v-if="rekent || uitkomst">
                <nldd-text :color="rekent ? 'secondary' : undefined"><p>{{ rekent ? 'De uitkomst wordt bijgewerkt.' : uitkomst }}</p></nldd-text>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <template v-if="verderGeprobeerd && !ontbreekt && motiveringMist">
                <nldd-banner variant="warning" text="Vul de motivering aan" supporting-text="Bij dit besluit is een motivering van u verplicht."></nldd-banner>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <nldd-button-group orientation="vertical">
                <nldd-button appearance="primary" text="Verder naar samenvatting" @click="verder"></nldd-button>
              </nldd-button-group>
            </template>
          </nldd-container>

          <nldd-container v-else-if="pagina === 'herkomst'">
            <nldd-title id="herkomst-titel" size="display-2" heading-level="2" text="Waar deze punten vandaan komen"></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text>
              <p>Elk punt komt uit de wet. Hieronder staat per artikel welke punten het aan {{ naamVanCel(cel) }} overlaat.</p>
            </nldd-text>
            <template v-for="a in herkomstPerArtikel" :key="a.artikel">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title v-if="heeftVerwijzing(a.artikel)" heading-level="3" size="display-6"><h3><Verwezen :tekst="a.artikel" /></h3></nldd-title>
              <nldd-title v-else heading-level="3" size="display-6" :text="a.artikel"></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-rich-text v-if="a.punten.length">
                <ul>
                  <li v-for="p in a.punten" :key="p">{{ p }}</li>
                </ul>
              </nldd-rich-text>
              <template v-if="a.mogelijk.length">
                <nldd-spacer v-if="a.punten.length" size="16"></nldd-spacer>
                <nldd-text><p>Kan nog gevraagd worden, afhankelijk van eerdere antwoorden:</p></nldd-text>
                <nldd-spacer size="8"></nldd-spacer>
                <nldd-rich-text>
                  <ul>
                    <li v-for="p in a.mogelijk" :key="p">{{ p }}</li>
                  </ul>
                </nldd-rich-text>
              </template>
            </template>
          </nldd-container>

          <nldd-container v-else>
            <nldd-title id="samenvatting-titel" size="display-2" heading-level="2" text="Samenvatting" :supporting-text="besluitOver"></nldd-title>
            <nldd-spacer size="24"></nldd-spacer>
            <template v-if="na && !velden.length">
              <nldd-banner
                variant="neutral"
                text="Opnieuw beslissen"
                :supporting-text="`Het nieuwe besluit volgt op ${noemStuk(na) ?? 'het stuk dat het eerdere besluit vernietigde'}.`"
              ></nldd-banner>
              <nldd-spacer size="24"></nldd-spacer>
            </template>
            <template v-if="!velden.length">
              <nldd-text color="secondary"><p>Dit besluit vraagt {{ naamVanCel(cel) }} geen bevindingen.</p></nldd-text>
              <nldd-spacer size="24"></nldd-spacer>
            </template>
            <nldd-banner v-if="voorvertoningFout" variant="critical" text="De voorvertoning lukt niet" :supporting-text="voorvertoningFout"></nldd-banner>
            <nldd-activity-indicator v-else-if="!voorvertoning" text="Het besluit wordt berekend" show-text></nldd-activity-indicator>
            <nldd-banner
              v-else-if="voorvertoning.geweigerd"
              variant="warning"
              text="Er is nog geen besluit te berekenen"
              :supporting-text="weigering"
            ></nldd-banner>
            <BesluitWeergave
              v-else-if="voorvertoning.voorlopig"
              :besluit="voorvertoning.voorlopig.besluit"
              :waarom="voorvertoning.voorlopig.waarom"
              :waarom-te-vragen="!rekent"
              :waarom-laadt="waaromLaadt"
              :waarom-fout="waaromFout"
              :casus="casus"
              :vormen="vormen"
              :cel-naam="naamVanCel"
              :grammen="kroniek?.grammen"
              :toegewezen="toewijzing"
              :niveau="3"
              voorlopig
              @waarom="vraagWaarom"
            />
            <template v-if="voorvertoning?.voorlopig && voorvertoning.automatisch?.length">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title heading-level="3" size="display-5" text="Daarna doet het systeem zelf"></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-list appearance="box-base" accessible-label="Wat het systeem daarna zelf vastlegt">
                <nldd-list-item v-for="(a, i) in voorvertoning.automatisch" :key="i" size="md">
                  <TekstCel :text="feitNaam(a.feit)" :supporting-text="`Volgens ${artikelNaam(a.artikel)}`" />
                </nldd-list-item>
              </nldd-list>
            </template>
            <template v-if="rekent && voorvertoning">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-text size="sm" color="secondary"><p>De voorvertoning wordt bijgewerkt.</p></nldd-text>
            </template>

            <template v-if="melding">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-banner variant="critical" text="Dat lukt niet" :supporting-text="melding"></nldd-banner>
            </template>
            <template v-if="voorvertoning?.voorlopig && !voorvertoningFout">
              <template v-if="nogNiet && !melding">
                <nldd-spacer size="24"></nldd-spacer>
                <nldd-banner variant="neutral" text="Nog niet" :supporting-text="nogNiet"></nldd-banner>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <template v-if="kanBeslissen">
                <nldd-text><p>{{ gevolg }}</p></nldd-text>
                <nldd-spacer size="16"></nldd-spacer>
                <nldd-button-group orientation="vertical">
                  <nldd-button
                    :appearance="toewijzing === false ? 'destructive' : 'primary'"
                    :text="beslisKnop"
                    :loading="bezig || undefined"
                    @click="neem"
                  ></nldd-button>
                </nldd-button-group>
              </template>
              <nldd-inline-dialog v-else icon="info" text="Een beslisser van deze cel neemt het besluit"></nldd-inline-dialog>
            </template>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
    <!-- Only where the UI spec asks it (`confirm`): the way back comes first. -->
    <nldd-modal-dialog
      v-if="bevestiging && !direct"
      variant="alert"
      :open="(bevestigen && besluiten && kanBeslissen) || undefined"
      :text="bevestiging.titel"
      :supporting-text="bevestiging.tekst"
      :accessible-label="bevestiging.titel"
      @close="bevestigen = false"
    >
      <nldd-list appearance="box-base" accessible-label="Waarop het besluit rust">
        <nldd-list-item v-for="r in waaropBesloten" :key="r.label">
          <nldd-text-cell :text="r.label"></nldd-text-cell>
          <nldd-spacer-cell size="16"></nldd-spacer-cell>
          <TekstCel :text="r.waarde" width="fit-content" horizontal-alignment="right" />
        </nldd-list-item>
      </nldd-list>
      <nldd-button slot="actions" :appearance="toewijzing === false ? 'primary' : 'secondary'" :text="bevestiging.nee" @click="bevestigen = false"></nldd-button>
      <nldd-button
        slot="actions"
        :appearance="toewijzing === false ? 'destructive' : 'primary'"
        :text="bevestiging.ja"
        :loading="bezig || undefined"
        @click="neem"
      ></nldd-button>
    </nldd-modal-dialog>
  </Teleport>

  <StukSheet
    :stuk="stuk"
    :kroniek="stukKroniek"
    :casus="casus"
    :vormen="vormen"
    :huidig="id"
    @sluit="stukId = null"
  />
  <BriefSheet
    v-if="tijdlijn"
    :casus="casus"
    :vormen="vormen"
    :grammen="tijdlijn.grammen"
    :stand="tijdlijn.stand"
    weergave="medewerker"
    :uitkomsten="backofficeApi.uitkomsten"
  />
</template>

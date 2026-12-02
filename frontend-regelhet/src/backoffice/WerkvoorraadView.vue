<script setup lang="ts">
// The work queue of the executor, the one cell the employee works for: the
// submissions that wait for its decision, as the server gives them
// (`GET /api/backoffice/werkvoorraad`), the grants whose acts are not all done
// (`na_toekenning` in the case file), and the facts it records itself. A
// submission waits when no decision was taken on it yet, or when a later
// record revoked its last decision with nothing in its place, such as the
// receipt of a judgment that annulled a decision on objection: then it is to
// be decided again, after that record (`na`).
//
// Laid out as the editor's library: the lists in the primary sidebar (Te doen
// first, Alle aanvragen last, see lijsten.ts), the rows of the chosen list
// beside them, and the
// submission being handled in the main pane (BehandelenPaneel.vue). The list
// is in the address (`?lijst=`), so it stays when a submission opens. Every
// employee opens a submission to read it; a handler records the next act
// after a grant from its row, and only a decider decides on the submission
// (BehandelenPaneel.vue). What the account may not do
// does not show. What an external party does, such as the GGD's advice, comes
// in through the admin panel.
//
// Where the UI spec turns it on (`queue_search`), Te doen and Alle aanvragen
// have a search field and a filter on the applicant and on the status of a
// row (zoeken.ts), kept in the address beside the list.
//
// Where the UI spec has it (`decide_list`), a decider has a list Te beslissen:
// what an employee put before the decider, each opening on the submission,
// where the decider decides or sends it back with a reason (beslislijst.ts,
// Voorleggen.vue). A share of it may be marked as in the sample. Nothing is
// decided without the decider.
//
// Where the UI spec has it (`paper_intake`), a handler enters an application
// that came in on paper, on behalf of the applicant, from a button under the
// lists (PapierenAanvraag.vue). Once recorded, it opens in Te doen.

import { computed, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { toon } from '@regelrecht/frontend-shared/chronolex/waarden';
import { aanvragerNaam } from '../gedeeld/formulier';
import { longDate } from '../gedeeld/datum';
import { foutTekst } from '../gedeeld/http';
import { isIndiening } from '../gedeeld/keten';
import { useMenuactie } from '../gedeeld/schil';
import { indieningInWoorden, wachtOpBij } from '../gedeeld/werkvoorraad';
import type { Gram, Handeling, Notitie } from '../gedeeld/types';
import { backofficeApi } from './api';
import type { EigenVerzoek, Kroniek, Werkvoorraad } from './api';
import BehandelenPaneel from './BehandelenPaneel.vue';
import { inSteekproef, stapVan, TERUGGESTUURD, VOORGELEGD } from './beslislijst';
import { feitNaam, vastlegNaam } from './feit';
import { LIJSTEN, lijstVan, lijstenVanIndiening, lijstenVanToekenning, nieuwsteEerst, oudsteEerst } from './lijsten';
import type { Lijst } from './lijsten';
import { medewerkerStand, vervolgFeiten } from '../gedeeld/vervolg';
import type { Vervolgstand } from '../gedeeld/types';
import FeitVastleggen from './FeitVastleggen.vue';
import PapierenAanvraag from './PapierenAanvraag.vue';
import { isFeit, useVastlegKeuze } from './vastlegadres';
import { filterQuery, filterVan, filtert, gefilterd, GEEN_FILTER, namenVan, statussenVan } from './zoeken';
import type { Filter, Status } from './zoeken';
import { useBackoffice } from './useBackoffice';

const props = defineProps<{ cel?: string; id?: string }>();
const route = useRoute();
const router = useRouter();
const { casus, vormen, wie, kronieken, fout, laden, laad: laadBackoffice } = useBackoffice();

/** What waits for a decision of the executor. */
const werkvoorraad = ref<Werkvoorraad | null>(null);
/** The submission that was open when the queue last loaded. */
const geladenVoor = ref<string | undefined>();
/** The grants of the executor and how far their acts are. */
const vervolg = ref<Vervolgstand[]>([]);
const vervolgFout = ref('');
/** The requests the executor's policy made, to tell what waits on an answer. */
const verzoeken = ref<EigenVerzoek[]>([]);
const verzoekenFout = ref('');
/** The notes of the list Te beslissen, where the UI spec has one: what stands before the decider and what was sent back. */
const notities = ref<Notitie[]>([]);
const notitiesFout = ref('');
/**
 * Load the queue, the chronicles, the grants and the requests; `stil` keeps
 * what shows while it loads, as when another submission is opened.
 */
async function laad(stil = false) {
  // What the pane may decide on is the queue as loaded for the submission
  // now open, never one loaded before it opened.
  geladenVoor.value = undefined;
  const voor = props.id;
  await laadBackoffice(stil);
  try {
    werkvoorraad.value = await backofficeApi.werkvoorraad();
    geladenVoor.value = voor;
  } catch (e) {
    werkvoorraad.value = null;
    fout.value = foutTekst(e);
  }
  try {
    vervolg.value = await backofficeApi.vervolg();
    vervolgFout.value = '';
  } catch (e) {
    vervolgFout.value = foutTekst(e);
  }
  try {
    verzoeken.value = (await backofficeApi.verzoeken()).verzoeken;
    verzoekenFout.value = '';
  } catch (e) {
    verzoeken.value = [];
    verzoekenFout.value = foutTekst(e);
  }
  if (vormen.value?.beslislijst) {
    try {
      notities.value = await backofficeApi.notities();
      notitiesFout.value = '';
    } catch (e) {
      notities.value = [];
      notitiesFout.value = foutTekst(e);
    }
  }
}
onMounted(() => laad());
// Opening a submission loads the queue again, so a decision another
// employee took in the meantime shows, and its button does not.
watch(
  () => props.id,
  (id, voor) => id && id !== voor && laad(true),
);

/**
 * The submission open in the main pane: the one the address names, once the
 * chronicle holds it. An address that names no submission of this cell, such
 * as one from a test store since emptied, opens nothing.
 */
const gekozen = computed(() => {
  if (!props.id) return undefined;
  const bekend = kronieken.value.find((k) => k.cel === props.cel)?.grammen.some((g) => g.id === props.id);
  return bekend || laden.value ? props.id : undefined;
});

/** What the account may do at the executor; none when it may not read its chronicle. */
const recht = computed(() => wie.value?.cellen.find((c) => c.cel === casus.value?.cel));
/** The list Te beslissen, where the UI spec has one. */
const beslislijst = computed(() => vormen.value?.beslislijst ?? null);
/** Whether the account has the list Te beslissen: where there is one, for a decider. */
const beslist = computed(() => !!beslislijst.value && !!recht.value?.beslissen);

/** The route for an application on paper, where the UI spec has it and the account handles applications. */
const papierenInvoer = computed(() => (recht.value?.behandelen ? (vormen.value?.papieren_invoer ?? null) : null));
const papierOpen = ref(false);
/** An application entered from paper: it waits in Te doen, and opens there. */
async function ingevoerd(aanvraag: Gram) {
  papierOpen.value = false;
  await laad(true);
  if (casus.value) await router.push({ name: 'behandelen', params: { cel: casus.value.cel, id: aanvraag.id }, query: { lijst: 'te-doen' } });
}

/**
 * The facts the executor records on their own; an act after a grant is
 * recorded beside that grant, and the executor's data in the panel Gegevens.
 */
const handelingen = computed(() => {
  const eigen = vormen.value?.eigen;
  return recht.value?.behandelen && eigen?.cel === recht.value.cel
    ? eigen.handelingen.filter((h) => !vervolgFeiten(casus.value).has(h.feit) && !h.gegevensbeheer)
    : [];
});

// The facts the executor records on their own, in the shell's bar beside the account.
useMenuactie(() => {
  const cel = recht.value?.cel;
  if (!cel) return null;
  return {
    tekst: 'Vastleggen',
    icoon: 'add',
    opties: handelingen.value.map((h) => ({ tekst: vastlegNaam(h.feit), kies: () => kiesFeit({ cel, handeling: h }) })),
  };
});

/**
 * A row of a list: a submission, decided or not, or a grant whose next act
 * waits. `sinds` is the day it waits since, `ontvangen` the day it came in,
 * `naam` the applicant's name where one is known, `status` where it stands.
 */
type Rij = { naam?: string; status: Status } & (
  | {
      soort: 'indiening';
      sleutel: string;
      sinds: string;
      ontvangen: string;
      lijsten: Lijst[];
      tekst: string;
      regel: string;
      opnieuw: boolean;
      /** Sent back by the decider, so to do again. */
      terug?: boolean;
      /** Before the decider, and in the sample the list marks. */
      steekproef?: boolean;
    }
  | {
      soort: 'toekenning';
      sleutel: string;
      sinds: string;
      ontvangen: string;
      lijsten: Lijst[];
      tekst: string;
      regel: string;
      knop: string;
      handeling?: Handeling;
    }
);

/** The day the decision that answers a submission no longer waiting was taken: the new one in the place of a revoked one, else its own. */
function beslotenOp(stuk: Gram, kroniek: Kroniek): string | undefined {
  const a = kroniek.stand.antwoorden[stuk.id];
  if (!a || a.soort === 'open') return undefined;
  if (a.soort === 'in_de_plaats') return a.nieuw.recorded_on;
  return kroniek.grammen.find((g) => g.id === a.besluit)?.recorded_on;
}

/**
 * A submission in words: when it came in, and while it waits for a decision
 * (`open`), when its decision was revoked the record to decide after and whom
 * it waits on when a request about it is still open; once decided, when.
 */
function indieningsRij(stuk: Gram, open: { na?: string } | undefined, kroniek: Kroniek): Rij {
  const wachtOp = open ? wachtOpBij(stuk, verzoeken.value) : [];
  const grammen = kronieken.value.flatMap((k) => k.grammen);
  const woorden = indieningInWoorden({
    stuk,
    casus: casus.value,
    vormen: vormen.value,
    kroniek,
    na: open?.na,
    wachtOp,
    besloten: open ? undefined : beslotenOp(stuk, kroniek),
    grammen,
  });
  // Where it stands with the decider, while it waits for a decision.
  const stap = beslislijst.value && open ? stapVan(notities.value, stuk.id) : undefined;
  const voor = stap?.soort === VOORGELEGD;
  const terug = stap?.soort === TERUGGESTUURD;
  const bijBeslisser = stap ? (voor ? `Voorgelegd ${longDate(stap.dag)}` : `Teruggestuurd ${longDate(stap.dag)}: ${stap.tekst}`) : '';
  return {
    soort: 'indiening',
    sleutel: stuk.id,
    sinds: voor && stap ? stap.dag : woorden.sinds,
    ontvangen: stuk.recorded_on,
    lijsten: lijstenVanIndiening(!!open, wachtOp.length > 0, voor),
    tekst: woorden.tekst,
    regel: [woorden.regel, bijBeslisser].filter(Boolean).join(' · '),
    opnieuw: woorden.opnieuw,
    terug,
    steekproef: voor && inSteekproef(stuk.id, beslislijst.value?.steekproef),
    naam: aanvragerNaam(stuk, vormen.value, grammen),
    status: !open ? 'besloten' : wachtOp.length ? 'wacht' : voor ? 'voorgelegd' : terug ? 'teruggestuurd' : woorden.opnieuw ? 'opnieuw' : 'open',
  };
}

/** Per grant whose acts are not all done: how far it is and the next act, as the case names it. */
function toekenningsRijen(): Rij[] {
  const na = casus.value?.na_toekenning;
  if (!na) return [];
  return vervolg.value.flatMap((s): Rij[] => {
    if (!s.volgende) return [];
    const volgende = na.handelingen.find((h) => h.feit === s.volgende);
    // An act the system takes itself has no button: it waits for the system.
    const doorSysteem = !!volgende?.door_het_systeem;
    // By name where the application recorded one, else by the login field.
    const wie = s.naam || (s.aanvrager ? toon(s.aanvrager) : '');
    const knop = doorSysteem ? 'wacht op het systeem' : (volgende?.knop ?? `${feitNaam(s.volgende)} vastleggen`);
    const regel = medewerkerStand(s, na);
    const gedaan = s.stappen.flatMap((st) => (st.gedaan ? [st.gedaan] : [])).sort();
    return [
      {
        soort: 'toekenning',
        naam: wie || undefined,
        status: 'na-toekenning',
        sleutel: s.toekenning,
        sinds: gedaan.at(-1) ?? s.toegekend_op ?? '',
        ontvangen: s.toegekend_op ?? '',
        lijsten: lijstenVanToekenning(doorSysteem),
        tekst: [casus.value?.titel, wie ? `voor ${wie}` : ''].filter(Boolean).join(' '),
        regel: recht.value?.behandelen ? `${regel} · Volgende stap: ${knop}` : regel,
        knop,
        handeling: doorSysteem ? undefined : vormen.value?.eigen.handelingen.find((h) => h.feit === s.volgende),
      },
    ];
  });
}

/**
 * Every row, whatever list it is in: each submission in the executor's
 * chronicle, waiting as the server's queue says or decided, and the grants.
 */
const rijen = computed((): Rij[] => {
  const kroniek = kronieken.value.find((k) => k.cel === casus.value?.cel);
  if (!kroniek) return toekenningsRijen();
  const open = new Map((werkvoorraad.value?.cel === kroniek.cel ? werkvoorraad.value.open : []).map((w) => [w.stuk.id, w]));
  // A waiting submission comes from the queue; one the chronicle lacks still shows.
  const stukken = [...kroniek.grammen.filter((g) => isIndiening(g, kroniek.stand) && !open.has(g.id)), ...[...open.values()].map((w) => w.stuk)];
  return [...stukken.map((stuk) => indieningsRij(stuk, open.get(stuk.id), kroniek)), ...toekenningsRijen()];
});
/**
 * The list the address names. When it names none, the list of the open
 * submission, so the row of what the main pane shows is in view; else Te doen.
 */
const lijst = computed((): Lijst => {
  const gevraagd = route.query.lijst ? lijstVan(route.query.lijst) : rijen.value.find((r) => r.soort === 'indiening' && r.sleutel === props.id)?.lijsten[0];
  // Te beslissen is only for whoever has it; anyone else sees what is to do.
  return gevraagd === 'te-beslissen' && !beslist.value ? 'te-doen' : (gevraagd ?? 'te-doen');
});
const huidigeLijst = computed(() => LIJSTEN.find((l) => l.naam === lijst.value) ?? LIJSTEN[0]);
const aantallen = computed(
  () => Object.fromEntries(LIJSTEN.map((l) => [l.naam, rijen.value.filter((r) => r.lijsten.includes(l.naam)).length])) as Record<Lijst, number>,
);
/** The lists the sidebar offers: Te doen always, another when it holds something or is open. */
const lijsten = computed(() =>
  LIJSTEN.filter((l) => (l.naam === 'te-beslissen' ? beslist.value : l.naam === 'te-doen' || l.naam === lijst.value || aantallen.value[l.naam] > 0)),
);
/** The rows of the open list: what waited longest first, in Alle aanvragen what came in last. */
const inLijst = computed(() => {
  const rs = rijen.value.filter((r) => r.lijsten.includes(lijst.value));
  return lijst.value === 'alle' ? nieuwsteEerst(rs) : oudsteEerst(rs);
});
/** Whether the open list has the search and the filters: where the UI spec turns them on, in Te doen and Alle aanvragen. */
const zoeken = computed(() => !!vormen.value?.werkvoorraad_zoeken && ['te-doen', 'te-beslissen', 'alle'].includes(lijst.value));
/** The search and the filters as the address holds them; none where the list has no search. */
const filter = computed((): Filter => (zoeken.value ? filterVan(route.query) : GEEN_FILTER));
/** The rows of the open list that the filter lets through. */
const zichtbaar = computed(() => gefilterd(inLijst.value, filter.value));
/** The applicants and the statuses the filters offer: those of the open list. */
const aanvragers = computed(() => namenVan(inLijst.value));
const statussen = computed(() => statussenVan(inLijst.value));
/** How many of the filters behind the Filter button are on (the search shows itself). */
const aantalFilters = computed(() => [filter.value.aanvrager, filter.value.status].filter(Boolean).length);
/** The words of a status, as the filter offers it. */
const statusTekst = (naam: string) => statussen.value.find((s) => s.naam === naam)?.tekst ?? naam;
/** Change the filter in the address, in place, so the way back does not step through every keystroke. */
function zetFilter(deel: Partial<Filter>) {
  const { zoek: _z, aanvrager: _a, status: _s, ...rest } = route.query;
  void router.replace({ query: { ...rest, ...filterQuery({ ...filter.value, ...deel }) } });
}
/** The value a field of the design system reports, from its `input` or `change` event. */
function waarde(e: Event): string {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLInputElement | HTMLSelectElement | null)?.value ?? '';
}

/** What an empty list says: for Te doen, that the work is done and what still waits on someone else. */
const leeg = computed(() => {
  if (lijst.value !== 'te-doen') return huidigeLijst.value.leeg;
  const wacht = aantallen.value.wacht;
  return {
    tekst: 'U bent helemaal klaar',
    uitleg:
      wacht === 0
        ? 'Er ligt geen stap bij u. Een nieuwe aanvraag komt hier te staan.'
        : `Er ligt geen stap bij u. ${wacht === 1 ? 'Eén aanvraag wacht' : `${wacht} aanvragen wachten`} op een andere partij of op het systeem.`,
  };
});

/** Nothing in the list and nothing open: the main pane says so, and the list column steps aside. */
const alleenHoofd = computed(() => !inLijst.value.length && !gekozen.value);

/** What happened beside the list: a recorded fact, or what did not load. */
const meldingen = computed(() =>
  [
    vastgelegd.value && { banner: true, tekst: `${vastgelegd.value} is vastgelegd`, uitleg: undefined },
    vervolgFout.value && { banner: false, tekst: 'De toekenningen laden niet', uitleg: vervolgFout.value },
    verzoekenFout.value && { banner: false, tekst: 'Niet bekend wat op een antwoord wacht', uitleg: verzoekenFout.value },
    notitiesFout.value && { banner: false, tekst: 'Niet bekend wat aan de beslisser is voorgelegd', uitleg: notitiesFout.value },
  ].filter((m) => !!m),
);

/** Open the list `naam`; the open submission stays only when it is in that list, so the main pane shows a row of it. */
function kies(naam: Lijst) {
  const blijft = rijen.value.some((r) => r.soort === 'indiening' && r.sleutel === props.id && r.lijsten.includes(naam));
  router.push(blijft ? { query: { ...route.query, lijst: naam } } : { path: '/backoffice', query: { ...filterQuery(filter.value), lijst: naam } });
}

function openIndiening(id: string) {
  if (!casus.value) return;
  const query = { ...(route.query.lijst ? { lijst: lijst.value } : {}), ...filterQuery(filter.value) };
  // Where the decision is one screen (`decision_flow: direct`), the list Te beslissen opens that screen at once.
  const hash = vormen.value?.besluit_direct && lijst.value === 'te-beslissen' ? '#besluiten' : undefined;
  router.push({ name: 'behandelen', params: { cel: casus.value.cel, id }, query, hash });
}

// The back button of the list (or of the empty state in its place) leads to the lists, that of the submission to its list.
const lijstPagina = ref<HTMLElement | null>(null);
const leegPagina = ref<HTMLElement | null>(null);
function terug(e: Event) {
  const pad = e.composedPath();
  if ([lijstPagina.value, leegPagina.value].some((p) => p && pad.includes(p))) router.push({ path: '/backoffice' });
  else router.push({ path: '/backoffice', query: { lijst: lijst.value, ...filterQuery(filter.value) } });
}

// The fact the sheet records, in the cell `cel`.
// The fact the sheet records, in the cell `cel`, by the address: beside a row
// of a grant, or one of the facts of the menu.
const { keuze, kies: kiesFeit, sluit } = useVastlegKeuze<{ cel: string; handeling: Handeling; verwijst_naar?: string; titel?: string }>((a) => {
  if (a.cel !== recht.value?.cel) return null;
  if (a.bij) {
    for (const r of rijen.value) {
      if (r.soort !== 'indiening' && r.sleutel === a.bij && r.handeling && isFeit(r.handeling, a)) {
        return { cel: a.cel, handeling: r.handeling, verwijst_naar: a.bij, titel: r.knop };
      }
    }
    return null;
  }
  const h = handelingen.value.find((h) => isFeit(h, a));
  return h ? { cel: a.cel, handeling: h } : null;
});
const vastgelegd = ref('');

async function klaar(naam: string) {
  vastgelegd.value = naam;
  sluit();
  await laad(true);
}
</script>

<template>
  <nldd-navigation-split-view @back="terug">
    <nldd-page slot="primary-sidebar" sticky-header accessible-label="Aanvragen">
      <nldd-top-title-bar slot="header" text="Aanvragen" heading-level="3" collapse-anchor="werkvoorraad-titel"></nldd-top-title-bar>
      <nldd-simple-section width="full">
        <nldd-title id="werkvoorraad-titel" size="display-3"><h3>Aanvragen</h3></nldd-title>
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-activity-indicator v-if="laden" text="De aanvragen laden" show-text></nldd-activity-indicator>
        <nldd-inline-dialog v-else-if="fout" icon="warning" icon-color="critical" text="De aanvragen laden niet" :supporting-text="fout"></nldd-inline-dialog>
        <template v-else-if="casus">
          <nldd-inline-dialog v-if="!recht" text="Geen aanvragen" supporting-text="Dit account mag geen kroniek lezen."></nldd-inline-dialog>
          <template v-else>
            <nldd-list appearance="simple" accessible-label="Lijsten">
              <nldd-list-item
                v-for="l in lijsten"
                :key="l.naam"
                size="md"
                button
                :current="l.naam === lijst || undefined"
                @click="kies(l.naam)"
              >
                <nldd-icon-cell size="20"><nldd-icon :icon="l.icoon"></nldd-icon></nldd-icon-cell>
                <nldd-spacer-cell size="8"></nldd-spacer-cell>
                <nldd-text-cell :text="l.tekst"></nldd-text-cell>
                <nldd-spacer-cell size="8"></nldd-spacer-cell>
                <nldd-text-cell :text="String(aantallen[l.naam])" color="secondary" width="fit-content" horizontal-alignment="right"></nldd-text-cell>
                <nldd-spacer-cell size="2"></nldd-spacer-cell>
                <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
              </nldd-list-item>
            </nldd-list>
            <template v-if="papierenInvoer">
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-button-group>
                <nldd-button appearance="secondary" start-icon="add" text="Aanvraag op papier invoeren" @click="papierOpen = true"></nldd-button>
              </nldd-button-group>
            </template>
          </template>
        </template>
      </nldd-simple-section>
    </nldd-page>

    <nldd-page
      v-if="!laden && !fout && casus && recht && !alleenHoofd"
      ref="lijstPagina"
      slot="secondary-sidebar"
      sticky-header
      :accessible-label="huidigeLijst.tekst"
      :empty="route.query.lijst ? undefined : true"
    >
      <nldd-top-title-bar slot="header" :text="huidigeLijst.tekst" heading-level="3" back-text="Aanvragen" :collapse-anchor="inLijst.length ? 'lijst-titel' : undefined"></nldd-top-title-bar>
      <nldd-simple-section width="full">
        <template v-if="inLijst.length">
          <nldd-title id="lijst-titel" size="display-3">
            <h3>{{ huidigeLijst.tekst }}</h3>
            <!-- The filters on the applicant and the status sit behind one button beside the title, so the narrow
                 list column keeps its rows in view; the search field stays under the title. -->
            <nldd-button
              v-if="zoeken"
              slot="end"
              appearance="secondary"
              size="sm"
              expandable
              :text="aantalFilters ? `Filter (${aantalFilters})` : 'Filter'"
              :accessible-label="`Filter ${huidigeLijst.tekst}`"
            >
              <nldd-popover slot="popup" role="region" :accessible-label="`Filter ${huidigeLijst.tekst}`">
                <nldd-container padding="16" gap="8">
                  <nldd-form-field v-if="aanvragers.length" label="Aanvrager">
                    <nldd-dropdown accessible-label="Aanvrager">
                      <select :value="filter.aanvrager" @change="zetFilter({ aanvrager: waarde($event) })">
                        <option value="">Alle aanvragers</option>
                        <option v-for="n in aanvragers" :key="n" :value="n">{{ n }}</option>
                      </select>
                    </nldd-dropdown>
                  </nldd-form-field>
                  <nldd-form-field label="Status">
                    <nldd-dropdown accessible-label="Status">
                      <select :value="filter.status" @change="zetFilter({ status: waarde($event) as Filter['status'] })">
                        <option value="">Elke status</option>
                        <option v-for="st in statussen" :key="st.naam" :value="st.naam">{{ st.tekst }}</option>
                      </select>
                    </nldd-dropdown>
                  </nldd-form-field>
                  <nldd-button-group v-if="filtert(filter)">
                    <nldd-button appearance="secondary" size="sm" text="Filter wissen" @click="zetFilter(GEEN_FILTER)"></nldd-button>
                  </nldd-button-group>
                </nldd-container>
              </nldd-popover>
            </nldd-button>
            <nldd-icon-button slot="end" appearance="neutral-base" size="sm" icon="info" tooltip-timing="never" :text="`Over ${huidigeLijst.tekst}`">
              <nldd-popover slot="popup" role="region" :accessible-label="`Over ${huidigeLijst.tekst}`">
                <nldd-container padding="16">
                  <nldd-text><p>{{ huidigeLijst.uitleg }}</p></nldd-text>
                </nldd-container>
              </nldd-popover>
            </nldd-icon-button>
          </nldd-title>
          <nldd-spacer size="16"></nldd-spacer>
        </template>
        <template v-if="zoeken && inLijst.length">
          <nldd-search-field
            size="md"
            placeholder="Zoek op naam of datum"
            :accessible-label="`Zoek in ${huidigeLijst.tekst}`"
            :value="filter.zoek"
            @input="zetFilter({ zoek: waarde($event) })"
          ></nldd-search-field>
          <nldd-spacer size="8"></nldd-spacer>
          <template v-if="!zichtbaar.length">
            <nldd-inline-dialog text="Geen aanvraag gevonden" :supporting-text="`Niets in ${huidigeLijst.tekst} past bij de zoekopdracht of het filter.`"></nldd-inline-dialog>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-button-group>
              <nldd-button appearance="secondary" text="Filter wissen" @click="zetFilter(GEEN_FILTER)"></nldd-button>
            </nldd-button-group>
            <nldd-spacer size="16"></nldd-spacer>
          </template>
          <template v-else-if="filtert(filter)">
            <!-- What the filter lets through, and which filters are on, in one line under the search. -->
            <nldd-container layout="row" gap="8">
              <nldd-text size="sm" color="secondary"><p>{{ zichtbaar.length }} van {{ inLijst.length }}</p></nldd-text>
              <nldd-tag v-if="filter.aanvrager" size="sm" color="neutral" :text="filter.aanvrager"></nldd-tag>
              <nldd-tag v-if="filter.status" size="sm" color="neutral" :text="statusTekst(filter.status)"></nldd-tag>
            </nldd-container>
            <nldd-spacer size="8"></nldd-spacer>
          </template>
        </template>
        <template v-for="m in meldingen" :key="m.tekst">
          <nldd-banner v-if="m.banner" variant="success" :text="m.tekst"></nldd-banner>
          <nldd-inline-dialog v-else icon="warning" icon-color="critical" :text="m.tekst" :supporting-text="m.uitleg"></nldd-inline-dialog>
          <nldd-spacer size="16"></nldd-spacer>
        </template>
        <nldd-list appearance="simple" :accessible-label="huidigeLijst.tekst">
          <template v-for="r in zichtbaar" :key="r.sleutel">
            <nldd-list-item v-if="r.soort === 'indiening'" size="md" button :current="r.sleutel === id || undefined" @click="openIndiening(r.sleutel)">
              <nldd-text-cell :text="r.tekst" :supporting-text="r.regel"></nldd-text-cell>
              <nldd-cell v-if="r.opnieuw">
                <nldd-badge text="Opnieuw beslissen" color="warning" size="sm"></nldd-badge>
              </nldd-cell>
              <nldd-cell v-if="r.terug && lijst === 'te-doen'">
                <nldd-badge text="Terug van de beslisser" color="warning" size="sm"></nldd-badge>
              </nldd-cell>
              <!-- Only in Te beslissen: whoever prepares a submission does not know beforehand whether it is in the sample. -->
              <nldd-cell v-if="r.steekproef && lijst === 'te-beslissen'">
                <nldd-badge text="In steekproef" color="accent" size="sm"></nldd-badge>
              </nldd-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
            </nldd-list-item>
            <!-- For a handler the row of a grant opens the sheet of its next act; a reader only sees how far it is. -->
            <nldd-list-item
              v-else
              size="md"
              :button="(recht.behandelen && r.handeling) || undefined"
              @click="recht.behandelen && r.handeling && kiesFeit({ cel: recht.cel, handeling: r.handeling, verwijst_naar: r.sleutel, titel: r.knop })"
            >
              <nldd-text-cell :text="r.tekst" :supporting-text="r.regel"></nldd-text-cell>
              <template v-if="recht.behandelen && r.handeling">
                <nldd-spacer-cell size="8"></nldd-spacer-cell>
                <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
              </template>
            </nldd-list-item>
          </template>
        </nldd-list>
        <template v-if="!recht.beslissen && zichtbaar.some((r) => r.soort === 'indiening')">
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-text size="sm" color="secondary">
            <p>{{ recht.behandelen ? 'Een beslisser neemt het besluit; u behandelt de aanvragen.' : 'Een beslisser neemt het besluit; u ziet de aanvragen wel.' }}</p>
          </nldd-text>
        </template>
      </nldd-simple-section>
    </nldd-page>

    <!-- Stacked, the main pane stands in for the list only once a list is open; before that the lists show. -->
    <div slot="main" :empty="gekozen || (alleenHoofd && route.query.lijst) ? undefined : true">
      <BehandelenPaneel
        v-if="cel && gekozen && casus"
        :key="gekozen"
        :cel="cel"
        :id="gekozen"
        :casus="casus"
        :vormen="vormen"
        :wie="wie"
        :kronieken="kronieken"
        :open="werkvoorraad && werkvoorraad.cel === cel && geladenVoor === id ? werkvoorraad.open : undefined"
        :terug="huidigeLijst.tekst"
        :steekproef="beslist && beslislijst?.steekproef ? beslislijst.steekproef : undefined"
        @besloten="laad(true)"
        @voorgelegd="laad(true)"
      />
      <!-- An empty list has no title: the dialog says what matters, and is the heading. -->
      <nldd-page v-else-if="!laden && !fout && casus && recht && alleenHoofd" ref="leegPagina" landmarks="page" sticky-header>
        <nldd-top-title-bar slot="header" back-text="Aanvragen"></nldd-top-title-bar>
        <nldd-simple-section>
          <template v-for="m in meldingen" :key="m.tekst">
            <nldd-banner v-if="m.banner" variant="success" :text="m.tekst"></nldd-banner>
            <nldd-inline-dialog v-else icon="warning" icon-color="critical" :text="m.tekst" :supporting-text="m.uitleg"></nldd-inline-dialog>
            <nldd-spacer size="16"></nldd-spacer>
          </template>
          <nldd-inline-dialog heading-level="3" :text="leeg.tekst" :supporting-text="leeg.uitleg"></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
      <nldd-page v-else landmarks="page">
        <nldd-simple-section v-if="inLijst.length">
          <nldd-inline-dialog text="Kies een aanvraag"></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
    </div>
  </nldd-navigation-split-view>

  <PapierenAanvraag
    v-if="papierenInvoer && casus && vormen"
    :open="papierOpen"
    :casus="casus"
    :vormen="vormen"
    :invoer="papierenInvoer"
    @sluit="papierOpen = false"
    @ingevoerd="ingevoerd"
  />
  <FeitVastleggen :keuze="keuze" :teksten="vormen?.teksten" :volgorde="vormen?.volgorde" :vastleggen="backofficeApi.vastleggen" @sluit="sluit" @vastgelegd="klaar" />
</template>

/**
 * The rows of the work queue's lists, from what the back office loaded: each
 * submission of the executor, waiting or decided, and per grant each act its
 * state allows now. A pure function of what it is given; the view only feeds it.
 */
import { toon } from '@regelrecht/frontend-shared/chronolex/waarden';
import { isIndiening } from '../gedeeld/keten';
import type { Casus, Gram, Handeling, Vervolgstand, Vormen } from '../gedeeld/types';
import { medewerkerStand } from '../gedeeld/vervolg';
import { indieningInWoorden, wachtOpBij } from '../gedeeld/werkvoorraad';
import type { EigenVerzoek, Kroniek, Werkvoorraad } from './api';
import { feitNaam } from './feit';
import { lijstenVanIndiening, lijstenVanToekenning } from './lijsten';
import type { Lijst } from './lijsten';

/** What the rows are made from. */
export interface Bronnen {
  casus: Casus | null;
  vormen: Vormen | null;
  kronieken: Kroniek[];
  /** The executor's queue, as the server gives it. */
  werkvoorraad: Werkvoorraad | null;
  verzoeken: EigenVerzoek[];
  vervolg: Vervolgstand[];
  /** Whether the account decides for the executor: then a row names the next step. */
  magBeslissen: boolean;
}

/**
 * A row of a list: a submission, decided or not, or an act after a grant that
 * its state allows now (`bij` is the grant). `sinds` is the day it waits
 * since, `ontvangen` the day it came in.
 */
export type Rij =
  | { soort: 'indiening'; sleutel: string; sinds: string; ontvangen: string; lijsten: Lijst[]; tekst: string; regel: string; opnieuw: boolean }
  | {
      soort: 'toekenning';
      sleutel: string;
      bij: string;
      sinds: string;
      ontvangen: string;
      lijsten: Lijst[];
      tekst: string;
      regel: string;
      knop: string;
      handeling?: Handeling;
    };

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
function indieningsRij(stuk: Gram, open: { na?: string } | undefined, kroniek: Kroniek, b: Bronnen): Rij {
  const wachtOp = open ? wachtOpBij(stuk, b.verzoeken) : [];
  const woorden = indieningInWoorden({
    stuk,
    casus: b.casus,
    vormen: b.vormen,
    kroniek,
    na: open?.na,
    wachtOp,
    besloten: open ? undefined : beslotenOp(stuk, kroniek),
    grammen: b.kronieken.flatMap((k) => k.grammen),
  });
  return {
    soort: 'indiening',
    sleutel: stuk.id,
    sinds: woorden.sinds,
    ontvangen: stuk.recorded_on,
    lijsten: lijstenVanIndiening(!!open, wachtOp.length > 0),
    tekst: woorden.tekst,
    regel: woorden.regel,
    opnieuw: woorden.opnieuw,
  };
}

/**
 * Per grant, a row for each act its state allows now (`kan`), as the case
 * names it: how far the grant is and that act. More than one act can be
 * possible at once; a grant whose state allows none has no row.
 */
function toekenningsRijen(b: Bronnen): Rij[] {
  const na = b.casus?.na_toekenning;
  if (!na) return [];
  return b.vervolg.flatMap((s): Rij[] => {
    // By name where the application recorded one, else by the login field.
    const wie = s.naam || (s.aanvrager ? toon(s.aanvrager) : '');
    const regel = medewerkerStand(s, na);
    const gedaan = s.stappen.flatMap((st) => (st.gedaan ? [st.gedaan] : [])).sort();
    return s.kan.map((feit): Rij => {
      const handeling = na.handelingen.find((h) => h.feit === feit);
      // An act the system takes itself has no button: it waits for the system.
      const doorSysteem = !!handeling?.door_het_systeem;
      const knop = doorSysteem ? 'wacht op het systeem' : (handeling?.knop ?? `${feitNaam(feit)} vastleggen`);
      return {
        soort: 'toekenning',
        sleutel: `${s.toekenning} ${feit}`,
        bij: s.toekenning,
        sinds: gedaan.at(-1) ?? s.toegekend_op ?? '',
        ontvangen: s.toegekend_op ?? '',
        lijsten: lijstenVanToekenning(doorSysteem),
        tekst: [b.casus?.titel, wie ? `voor ${wie}` : ''].filter(Boolean).join(' '),
        regel: b.magBeslissen ? `${regel} · Volgende stap: ${knop}` : regel,
        knop,
        handeling: doorSysteem ? undefined : b.vormen?.eigen.handelingen.find((h) => h.feit === feit),
      };
    });
  });
}

/**
 * Every row, whatever list it is in: each submission in the executor's
 * chronicle, waiting as the server's queue says or decided, and the grants.
 */
export function rijenVan(b: Bronnen): Rij[] {
  const kroniek = b.kronieken.find((k) => k.cel === b.casus?.cel);
  if (!kroniek) return toekenningsRijen(b);
  const open = new Map((b.werkvoorraad?.cel === kroniek.cel ? b.werkvoorraad.open : []).map((w) => [w.stuk.id, w]));
  // A waiting submission comes from the queue; one the chronicle lacks still shows.
  const stukken = [...kroniek.grammen.filter((g) => isIndiening(g, kroniek.stand) && !open.has(g.id)), ...[...open.values()].map((w) => w.stuk)];
  return [...stukken.map((stuk) => indieningsRij(stuk, open.get(stuk.id), kroniek, b)), ...toekenningsRijen(b)];
}

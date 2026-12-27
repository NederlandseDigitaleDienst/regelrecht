/**
 * The rows of the work queue's lists, from what the back office loaded: each
 * submission of the executor, waiting or decided, and each fact the law
 * requires the executor to record by hand (`open_work`). A pure function of
 * what it is given; the view only feeds it.
 */
import { longDate } from '../gedeeld/datum';
import { aanvragerNaam } from '../gedeeld/formulier';
import { besluitStand, isBesluit, isIndiening, kenmerk, omschrijving, rolVan } from '../gedeeld/keten';
import type { Casus, Gram, OpenWork, Vormen, Waiting } from '../gedeeld/types';
import { indieningInWoorden, wachtOpBij } from '../gedeeld/werkvoorraad';
import type { Kroniek, Werkvoorraad } from './api';
import { feitNaam } from './feit';
import { lijstenVanIndiening } from './lijsten';
import type { Lijst } from './lijsten';
import type { Status } from './zoeken';

/** What the rows are made from. */
export interface Bronnen {
  casus: Casus | null;
  vormen: Vormen | null;
  kronieken: Kroniek[];
  /** The executor's queue, as the server gives it. */
  werkvoorraad: Werkvoorraad | null;
  /** What the law requires the executor to record by hand and nobody recorded yet. */
  openWerk: OpenWork[];
  /** What the executor's records wait for from another authority. */
  wachtOp: Waiting[];
}

/**
 * A row of a list: a submission, decided or not, or a fact the law requires
 * the executor to record for an earlier record (`werk`, about the record
 * `bij`). `sinds` is the day it waits since, `ontvangen` the day it came in,
 * `naam` the applicant's name where one is known, `status` where it stands.
 */
export type Rij = { naam?: string; status: Status } & (
  | {
      soort: 'indiening';
      sleutel: string;
      sinds: string;
      ontvangen: string;
      lijsten: Lijst[];
      tekst: string;
      regel: string;
      opnieuw: boolean;
    }
  | {
      soort: 'open-werk';
      sleutel: string;
      bij: string;
      sinds: string;
      ontvangen: string;
      lijsten: Lijst[];
      tekst: string;
      regel: string;
      knop: string;
      werk: OpenWork;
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
 * it waits on while a fact another authority establishes is missing; once
 * decided, when.
 */
function indieningsRij(stuk: Gram, open: { na?: string } | undefined, kroniek: Kroniek, b: Bronnen): Rij {
  const wachtOp = open ? wachtOpBij(stuk, b.wachtOp, b.casus) : [];
  const grammen = b.kronieken.flatMap((k) => k.grammen);
  const woorden = indieningInWoorden({
    stuk,
    casus: b.casus,
    vormen: b.vormen,
    kroniek,
    na: open?.na,
    wachtOp,
    besloten: open ? undefined : beslotenOp(stuk, kroniek),
    grammen,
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
    naam: aanvragerNaam(stuk, b.vormen, grammen),
    status: !open ? 'besloten' : wachtOp.length ? 'wacht' : woorden.opnieuw ? 'opnieuw' : 'open',
  };
}

/**
 * A row for each fact the law requires the executor to record by hand
 * (`open_work`), such as handing out a card that was granted: what to record,
 * and for whom. It waits since the day of the record that requires it.
 */
function openWerkRijen(b: Bronnen): Rij[] {
  const grammen = b.kronieken.flatMap((k) => k.grammen);
  const kroniek = b.kronieken.find((k) => k.cel === b.casus?.cel);
  /** The record a fact is required for, in words with its day. */
  const noem = (g: Gram) =>
    b.casus && kroniek ? `${omschrijving(g, b.casus, rolVan(g, kroniek.stand))} van ${longDate(g.recorded_on)}` : longDate(g.recorded_on);
  return b.openWerk.map((werk): Rij => {
    const bij = grammen.find((g) => g.id === werk.record);
    // The applicant of the application the record answers, by name where one is known.
    const aanvraag = bij?.refers_to ? grammen.find((g) => g.id === bij.refers_to) : bij;
    const wie = aanvraag ? aanvragerNaam(aanvraag, b.vormen, grammen) : undefined;
    const knop = `${feitNaam(werk.feit)} vastleggen`;
    return {
      soort: 'open-werk',
      naam: wie,
      status: 'vastleggen',
      sleutel: `${werk.record} ${werk.feit}`,
      bij: werk.record,
      sinds: bij?.recorded_on ?? '',
      ontvangen: bij?.recorded_on ?? '',
      lijsten: ['te-doen'],
      tekst: [b.casus?.titel, wie ? `voor ${wie}` : ''].filter(Boolean).join(' ') || feitNaam(werk.feit),
      regel: [bij ? noem(bij) : '', `Volgende stap: ${knop}`].filter(Boolean).join(' · '),
      knop,
      werk,
    };
  });
}

/**
 * The decisions in the executor's chronicle a fact can be about, the newest
 * first, each in words: its day, the applicant where one is known, how it
 * stands, and its reference, which tells two of one day apart.
 */
export function besluitKeuzes({ casus, vormen, kronieken }: Pick<Bronnen, 'casus' | 'vormen' | 'kronieken'>): { id: string; tekst: string }[] {
  const kroniek = kronieken.find((k) => k.cel === casus?.cel);
  if (!casus || !kroniek) return [];
  const { grammen, stand } = kroniek;
  return grammen
    .filter((g) => isBesluit(g, stand))
    .reverse()
    .map((g) => {
      const wie = aanvragerNaam(g, vormen, grammen);
      const uitkomst = besluitStand(g, stand, grammen, casus)?.tekst.toLowerCase();
      const wat = `Besluit van ${longDate(g.recorded_on)}${wie ? ` voor ${wie}` : ''}`;
      return { id: g.id, tekst: `${uitkomst ? `${wat}, ${uitkomst}` : wat} (${kenmerk(g)})` };
    });
}

/**
 * Every row, whatever list it is in: each submission in the executor's
 * chronicle, waiting as the server's queue says or decided, and the open work.
 */
export function rijenVan(b: Bronnen): Rij[] {
  const kroniek = b.kronieken.find((k) => k.cel === b.casus?.cel);
  if (!kroniek) return openWerkRijen(b);
  const open = new Map((b.werkvoorraad?.cel === kroniek.cel ? b.werkvoorraad.open : []).map((w) => [w.stuk.id, w]));
  // A waiting submission comes from the queue; one the chronicle lacks still shows.
  const stukken = [...kroniek.grammen.filter((g) => isIndiening(g, kroniek.stand) && !open.has(g.id)), ...[...open.values()].map((w) => w.stuk)];
  return [...stukken.map((stuk) => indieningsRij(stuk, open.get(stuk.id), kroniek, b)), ...openWerkRijen(b)];
}

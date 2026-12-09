// A submission in a work queue, in words, for the back office of a process
// (backoffice/WerkvoorraadView.vue).
import { longDate } from './datum';
import { indieningTitel } from './formulier';
import { celNaam, omschrijving, rolVan } from './keten';
import type { Casus, Gram, Kroniek, Vormen, Waiting } from './types';

/**
 * Whom the open submission `stuk` waits on: per fact its record requires of
 * another authority (`waiting_for`), that authority by the name of its cell,
 * or as the declaration names it when the case has no cell for it.
 */
export const wachtOpBij = (stuk: Gram, wachtend: readonly Waiting[], casus: Casus | null): string[] => [
  ...new Set(
    wachtend
      .filter((w) => w.record === stuk.id)
      .map((w) => (w.cell && casus ? celNaam(w.cell, casus) : w.authority)),
  ),
];

/** What a row says of a submission. */
export interface IndieningInWoorden {
  /** The submission, by its kind and the name its form records. */
  tekst: string;
  /** When it came in; then what it waits for, or when it was decided. The article stands with what was submitted. */
  regel: string;
  /** Whether its last decision was revoked, so it is to be decided again. */
  opnieuw: boolean;
  /** The day it waits since: the record to decide after, else the day it came in. */
  sinds: string;
}

/** What the words of a submission are made from; only `stuk` and `casus` are always known. */
export interface IndieningBron {
  stuk: Gram;
  casus: Casus | null;
  /** The forms, for the name a form records, on this record or the one it is about. */
  vormen?: Vormen | null;
  /** The executor's chronicle, to name the record to decide after. */
  kroniek?: Kroniek;
  /** The record to decide after, when its last decision was revoked. */
  na?: string;
  /** Whom it waits on, while a request about it is open. */
  wachtOp?: readonly string[];
  /** The day it was decided, once it was. */
  besloten?: string;
  /** Every record at hand, to name the applicant of the application an objection is about. */
  grammen?: Gram[];
}

/**
 * A submission in words. Without the chronicle a revoked decision is still
 * marked (`opnieuw`), only without naming after what.
 */
export function indieningInWoorden({ stuk, casus, vormen, kroniek, na, wachtOp = [], besloten, grammen = [] }: IndieningBron): IndieningInWoorden {
  const naGram = na ? kroniek?.grammen.find((g) => g.id === na) : undefined;
  const regel = [
    `Ontvangen ${longDate(stuk.recorded_on)}`,
    naGram && casus && kroniek
      ? `Opnieuw beslissen na ${omschrijving(naGram, casus, rolVan(naGram, kroniek.stand)).toLowerCase()} van ${longDate(naGram.recorded_on)}`
      : '',
    wachtOp.length ? `Wacht op ${wachtOp.join(' en ')}` : '',
    besloten ? `Besloten ${longDate(besloten)}` : '',
  ];
  return {
    tekst: casus ? indieningTitel(stuk, casus, vormen, grammen) : stuk.kind,
    regel: regel.filter(Boolean).join(' · '),
    opnieuw: !!na,
    sinds: naGram?.recorded_on ?? stuk.recorded_on,
  };
}

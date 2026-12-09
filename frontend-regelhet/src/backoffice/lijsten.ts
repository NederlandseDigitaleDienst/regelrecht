// The lists the work queue sorts its rows into (WerkvoorraadView.vue). Te
// doen holds everything whose next step is on the executor's side: a
// submission to decide on, and a fact the law requires the executor to record
// by hand (`open_work`), such as handing out a card that was granted. Wacht
// op anderen holds a submission that waits on a fact another authority
// establishes (`waiting_for`), such as the GGD's advice. Alle aanvragen holds
// every submission that came in, decided or not, the newest first: the place
// to find one again.

/** The lists, in the order the sidebar shows them. */
export const LIJSTEN = [
  {
    naam: 'te-doen',
    tekst: 'Te doen',
    icoon: 'to-do',
    uitleg: 'Alles waarvan de volgende stap hier ligt, wat het langst wacht bovenaan.',
    // The view says this one itself, with what still waits on someone else.
    leeg: { tekst: 'U bent helemaal klaar', uitleg: '' },
  },
  {
    naam: 'wacht',
    tekst: 'Wacht op anderen',
    icoon: 'time',
    uitleg: 'Wat wacht op een gegeven dat een andere partij vastlegt, zoals een advies.',
    leeg: {
      tekst: 'Er wacht niets op een ander',
      uitleg: 'Alles wat open staat, ligt bij u.',
    },
  },
  {
    naam: 'alle',
    tekst: 'Alle aanvragen',
    icoon: 'all-tasks',
    uitleg: 'Elke aanvraag die is binnengekomen, besloten of niet, de nieuwste bovenaan.',
    leeg: {
      tekst: 'Nog niets binnengekomen',
      uitleg: 'Een aanvraag die binnenkomt, staat hier.',
    },
  },
] as const;

export type Lijst = (typeof LIJSTEN)[number]['naam'];

/** The list a query value names; Te doen when it names none. */
export function lijstVan(waarde: unknown): Lijst {
  return LIJSTEN.find((l) => l.naam === waarde)?.naam ?? 'te-doen';
}

/**
 * The lists a submission is in: every one is in Alle aanvragen, and one
 * without a decision is also to do, unless it waits on a fact another
 * authority establishes.
 */
export function lijstenVanIndiening(open: boolean, wachtOpAnderen: boolean): Lijst[] {
  if (!open) return ['alle'];
  return wachtOpAnderen ? ['wacht', 'alle'] : ['te-doen', 'alle'];
}

/** The rows that waited longest first, by the day they wait since; equal days by key, so the order holds between loads. */
export function oudsteEerst<T extends { sinds: string; sleutel: string }>(rijen: T[]): T[] {
  return [...rijen].sort((a, b) => a.sinds.localeCompare(b.sinds) || a.sleutel.localeCompare(b.sleutel));
}

/** The rows that came in last first, by the day they came in; equal days by key, so the order holds between loads. */
export function nieuwsteEerst<T extends { ontvangen: string; sleutel: string }>(rijen: T[]): T[] {
  return [...rijen].sort((a, b) => b.ontvangen.localeCompare(a.ontvangen) || a.sleutel.localeCompare(b.sleutel));
}

// The lists the work queue sorts its rows into (WerkvoorraadView.vue). Te
// doen holds everything whose next step is on the executor's side, Wacht op
// anderen what waits on someone else, such as an external party's answer to a
// request or an act the system takes itself. Na toekenning shows the grants
// whose acts are not all done, how far each is, whoever takes the next act.
// Alle aanvragen holds every submission that came in, decided or not, the
// newest first: the place to find one again. Te beslissen, where the UI spec
// has it (`decide_list`, beslislijst.ts), holds what an employee put before
// the decider; only a decider sees it.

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
    naam: 'te-beslissen',
    tekst: 'Te beslissen',
    icoon: 'tasks',
    uitleg: 'De aanvragen die een medewerker aan u voorlegde: besluit erop, of stuur ze met een reden terug. Het systeem besluit nooit zelf.',
    leeg: {
      tekst: 'Niets te beslissen',
      uitleg: 'Een aanvraag die aan u wordt voorgelegd, staat hier.',
    },
  },
  {
    naam: 'na-toekenning',
    tekst: 'Na toekenning',
    icoon: 'checked-text-document',
    uitleg: 'De toekenningen waarvan nog niet elke stap is gezet.',
    leeg: {
      tekst: 'Geen toekenning onderweg',
      uitleg: 'Een toekenning staat hier tot elke stap erna is gezet.',
    },
  },
  {
    naam: 'wacht',
    tekst: 'Wacht op anderen',
    icoon: 'time',
    uitleg: 'Wat wacht op het antwoord van een andere partij, of op een stap die het systeem zelf zet.',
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
 * without a decision is also to do, unless it waits on the answer to a
 * request, or stands before the decider (`voorgelegd`, only where there is a
 * list Te beslissen).
 */
export function lijstenVanIndiening(open: boolean, wachtOpAntwoord: boolean, voorgelegd = false): Lijst[] {
  if (!open) return ['alle'];
  if (wachtOpAntwoord) return ['wacht', 'alle'];
  return voorgelegd ? ['te-beslissen', 'alle'] : ['te-doen', 'alle'];
}

/**
 * The lists a grant whose acts are not all done is in: to do unless the
 * system takes its next act.
 */
export function lijstenVanToekenning(doorHetSysteem: boolean): Lijst[] {
  return doorHetSysteem ? ['na-toekenning', 'wacht'] : ['te-doen', 'na-toekenning'];
}

/** The rows that waited longest first, by the day they wait since; equal days by key, so the order holds between loads. */
export function oudsteEerst<T extends { sinds: string; sleutel: string }>(rijen: T[]): T[] {
  return [...rijen].sort((a, b) => a.sinds.localeCompare(b.sinds) || a.sleutel.localeCompare(b.sleutel));
}

/** The rows that came in last first, by the day they came in; equal days by key, so the order holds between loads. */
export function nieuwsteEerst<T extends { ontvangen: string; sleutel: string }>(rijen: T[]): T[] {
  return [...rijen].sort((a, b) => b.ontvangen.localeCompare(a.ontvangen) || a.sleutel.localeCompare(b.sleutel));
}

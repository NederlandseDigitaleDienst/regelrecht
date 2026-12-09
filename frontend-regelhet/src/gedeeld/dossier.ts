// A citizen's dossier summed up as their applications: a row per
// application, with what was applied for, when and by which cell, and how it
// stands (`stand`: what answers it now). The citizen's own list in a process
// (burger/DossierView.vue) makes its rows with it.
import { antwoordOp, HERROEPEN_ZONDER_WOORD, herroeping, isIndiening, ketens, omschrijving, rolVan, toegewezen, uitkomstTag } from './keten';
import type { Knoop } from './keten';
import type { Casus, Gram, Stand } from './types';

/** The dossier as the server sends it (`GET /api/dossier`): the records about the citizen and what the kern says of them. */
export interface Dossier {
  grammen: Gram[];
  stand: Stand;
}

/** How an application stands, as a word and the colour of the dot beside it. */
export interface AanvraagStand {
  tekst: string;
  kleur: string;
}

/** An application of the dossier, as a row of a list. */
export interface Aanvraag {
  gram: Gram;
  /** What it asks, in words. */
  tekst: string;
  stand: AanvraagStand | null;
}

/** `k` and every record under it. */
const alleKnopen = (k: Knoop): Knoop[] => [k, ...k.onder.flatMap(alleKnopen)];

/**
 * Every application in the dossier `d` of the case `casus`, as one row each.
 * What followed on it (an investigation, the decision, an objection) belongs
 * to its row.
 */
export function aanvragen(casus: Casus, d: Dossier): Aanvraag[] {
  const isAanvraag = (g: Gram) => isIndiening(g, d.stand) && g.basis === casus.artikel;
  return ketens(d.grammen)
    .flatMap(alleKnopen)
    .filter((k) => isAanvraag(k.gram))
    .map((k) => ({ gram: k.gram, tekst: aanvraagNaam(k.gram, casus, d), stand: aanvraagStand(k.gram, casus, d) }));
}

/** What an application asks, in words: its kind after the case's title. */
function aanvraagNaam(g: Gram, casus: Casus, d: Dossier): string {
  const soort = omschrijving(g, casus, rolVan(g, d.stand));
  return casus.titel ? `${soort} ${casus.titel.toLowerCase()}` : soort;
}

/** How a submission of the dossier stands, by what answers it now (`stand`), an objection as well as an application. */
export function aanvraagStand(g: Gram, casus: Casus, d: Dossier): AanvraagStand | null {
  const a = antwoordOp(g.id, d.stand);
  if (!a) return null;
  // Revoked with a new decision to follow, after a ruling: it waits again.
  if (a.soort === 'open' || (a.soort === 'vervallen' && a.na)) return { tekst: 'In behandeling', kleur: 'accent' };
  if (a.soort === 'vervallen') {
    return { tekst: herroeping(a.besluit, d.stand, d.grammen)?.woord ?? HERROEPEN_ZONDER_WOORD, kleur: 'warning' };
  }
  return uitkomstTag(toegewezen(a.soort === 'in_de_plaats' ? a.nieuw : (d.grammen.find((x) => x.id === a.besluit) ?? {}), casus));
}

// The eight jural positions of Hohfeld and the two tables that relate them. This module knows
// nothing of any branch of law: role ids and acts are opaque strings. What a role means, and
// which act sets which position, belongs to a profile, which is data.
//
// A relation (the shared contract):
//   { holder, position, counterparty, act, ground: { element, path } }
//   holder, counterparty  opaque role ids
//   position              one of POSITIONS
//   act                   '<law>#<article>' or '<law>#<article>#<term>'
//   ground                where the relation comes from: 'regelwerk', 'profiel' or 'annotatie'

/** The eight positions, in Hohfeld's order: the four first-order, then the four second-order. */
export const POSITIONS = [
  'aanspraak',
  'plicht',
  'vrijheid',
  'geen-aanspraak',
  'bevoegdheid',
  'gebondenheid',
  'immuniteit',
  'onbevoegdheid',
];

/** The position the counterparty holds whenever the holder holds this one. */
export const CORRELATIVE = Object.freeze({
  aanspraak: 'plicht',
  plicht: 'aanspraak',
  vrijheid: 'geen-aanspraak',
  'geen-aanspraak': 'vrijheid',
  bevoegdheid: 'gebondenheid',
  gebondenheid: 'bevoegdheid',
  immuniteit: 'onbevoegdheid',
  onbevoegdheid: 'immuniteit',
});

/** The position the same holder cannot hold at the same time on the same act (jural opposite). */
export const OPPOSITE = Object.freeze({
  aanspraak: 'geen-aanspraak',
  'geen-aanspraak': 'aanspraak',
  plicht: 'vrijheid',
  vrijheid: 'plicht',
  bevoegdheid: 'onbevoegdheid',
  onbevoegdheid: 'bevoegdheid',
  gebondenheid: 'immuniteit',
  immuniteit: 'gebondenheid',
});

/** Dutch labels and one-line explanations for the UI. */
export const LABELS = Object.freeze({
  aanspraak: { label: 'Aanspraak', uitleg: 'Kan van de ander verlangen dat die de handeling verricht.' },
  plicht: { label: 'Plicht', uitleg: 'Moet de handeling tegenover de ander verrichten.' },
  vrijheid: { label: 'Vrijheid', uitleg: 'Hoeft de handeling tegenover de ander niet te verrichten, of mag haar laten.' },
  'geen-aanspraak': { label: 'Geen aanspraak', uitleg: 'Kan van de ander niet verlangen dat die de handeling verricht.' },
  bevoegdheid: { label: 'Bevoegdheid', uitleg: 'Kan met de handeling de rechtspositie van de ander veranderen.' },
  gebondenheid: { label: 'Gebondenheid', uitleg: 'Ondergaat de verandering die de ander met de handeling teweegbrengt.' },
  immuniteit: { label: 'Immuniteit', uitleg: 'De ander kan deze rechtspositie met de handeling niet veranderen.' },
  onbevoegdheid: { label: 'Onbevoegdheid', uitleg: 'Kan met de handeling de rechtspositie van de ander niet veranderen.' },
});

export function isPosition(p) {
  return Object.hasOwn(CORRELATIVE, p);
}

/** The same relation seen from the other side: holder and counterparty swap, the position maps. */
export function correlativeOf(relation) {
  if (!isPosition(relation.position)) throw new TypeError(`Unknown position: ${relation.position}`);
  return {
    ...relation,
    holder: relation.counterparty,
    position: CORRELATIVE[relation.position],
    counterparty: relation.holder,
  };
}

/** Identity of a relation without its ground: two relations with the same key say the same thing. */
export function relationKey(r) {
  return `${r.act}|${r.holder}|${r.position}|${r.counterparty}`;
}

/** Identity of a relation and its correlative together: the same for both sides. */
export function pairKey(r) {
  const a = relationKey(r);
  const b = relationKey(correlativeOf(r));
  return a < b ? a : b;
}

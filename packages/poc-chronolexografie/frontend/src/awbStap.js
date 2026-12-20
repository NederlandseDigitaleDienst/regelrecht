/**
 * Welke Awb-stap van deze pagina een stap van een scenario speelt, en met
 * welke voorbeeldwaarden zijn formulier begint. Een scenario noemt geen stap
 * van de Awb; de soort van een indiening komt uit de wet
 * (`casus.indieningen`, zoals het spel die afleidt). Los van awb.js, dat de
 * Awb-stappen via de API speelt, zodat de gids (scenarioGuides.js) dit
 * zonder de API kan lezen.
 */

import { actsOf, kindOf, producedItems } from '@regelrecht/frontend-shared/produces';

/**
 * De indiening van soort `soort` die de casus kent, of null. Vestigen twee
 * artikelen een indiening van dezelfde soort, dan neemt de app de eerste:
 * de pagina heeft per Awb-stap één formulier. Het spel weigert dat niet,
 * want de wet mag het.
 */
export const indiening = (casus, soort) => casus?.indieningen?.find((i) => i.soort === soort) ?? null;

/**
 * De soort van de indiening onder `artikel` zoals de wet haar voortbrengt
 * (`AANVRAAG`, `BEZWAAR`, `BEROEP`), of null. Het artikel van de casus
 * vestigt haar aanvraag, ook als `casus.indieningen` ontbreekt.
 */
const soortVan = (casus, artikel) =>
  casus?.indieningen?.find((i) => i.artikel === artikel)?.soort ??
  (artikel && artikel === casus?.artikel ? 'AANVRAAG' : null);

// Per soort van een indiening, zoals het schema de soorten noemt
// (`SUBMISSION_KINDS`): het formulier van deze pagina dat haar indient. De
// pagina heeft vaste formulieren; welke soort een indiening is, zegt de wet.
const INDIENEN = { AANVRAAG: 'aanvraag', BEZWAAR: 'bezwaar', BEROEP: 'beroep' };
// Per formulier van een indiening: het formulier dat erop beslist.
const BESLISSEN = { aanvraag: 'besluit', bezwaar: 'beslissing_op_bezwaar', beroep: 'uitspraak' };

/**
 * De Awb-stap die deze pagina speelt voor de stap `stap` van een scenario,
 * met `eerder` per kenmerk de Awb-stap van een eerdere stap. Een scenario
 * noemt geen stap van de Awb: het dient in onder een artikel, beslist op de
 * indiening waar het naar verwijst, of stuurt een afschrift. Welke soort
 * indiening dat is, zegt de wet (de `acts` van het artikel). Een beslissing
 * op een bezwaar ná een afschrift van de uitspraak (`na`) is het opnieuw
 * beslissen. Null voor een stap die geen Awb-stap van deze pagina is.
 *
 * Het keuzescherm leest de casus voordat het spel haar laadt; het geeft
 * `casus.indieningen` mee uit de regelwerken zelf ([`indieningenUitWet`]).
 */
export function awbStap(stap, eerder, casus) {
  switch (stap.stap) {
    case 'indienen':
      return INDIENEN[soortVan(casus, stap.artikel)] ?? null;
    case 'beslissen': {
      const op = BESLISSEN[eerder[stap.verwijst_naar]] ?? null;
      return op === 'beslissing_op_bezwaar' && stap.na ? 'opnieuw_beslissen' : op;
    }
    case 'afschrift':
      return eerder[stap.verwijst_naar] === 'uitspraak' ? 'toezenden' : null;
    default:
      return stap.stap;
  }
}

/**
 * De voorbeeldwaarden van de casus waarmee het formulier van Awb-stap
 * `soort` begint: die van het artikel van de indiening, of van het artikel
 * dat op haar beslist (`voorbeeld.indieningen`, `voorbeeld.besluiten`). Een
 * leeg object als de casus er geen geeft, null voor een stap zonder
 * formulier met voorbeeldwaarden.
 */
export function voorbeeldVan(casus, soort) {
  const v = casus?.voorbeeld ?? {};
  const van = (groep, artikel) => (artikel ? (v[groep]?.[artikel] ?? {}) : {});
  const bezwaar = indiening(casus, 'BEZWAAR');
  const beroep = indiening(casus, 'BEROEP');
  switch (soort) {
    case 'aanvraag':
      return van('indieningen', casus?.artikel);
    case 'besluit':
      return van('besluiten', casus?.besluit);
    case 'bezwaar':
      return van('indieningen', bezwaar?.artikel);
    // Het oordeel van het bestuursorgaan over de ontvankelijkheid (Awb 7:11).
    case 'beslissing_op_bezwaar':
    case 'opnieuw_beslissen':
      return van('besluiten', bezwaar?.besluit);
    case 'beroep':
      return van('indieningen', beroep?.artikel);
    case 'uitspraak':
      return van('besluiten', beroep?.besluit);
    default:
      return null;
  }
}

/**
 * De indieningen die de regelwerken `wetten` vestigen (elk een regelwerk
 * zoals zijn YAML het geeft), zoals het spel ze uit de wet afleidt: per
 * artikel waaronder een indiening wordt verricht (`acts`, of `produces` in
 * een wet vóór schema v0.10.0, met een soort van het schema) het artikel, de soort en het artikel waarop het om een besluit
 * vraagt. Voor het keuzescherm, dat de casus leest voordat het spel haar
 * laadt.
 */
export function indieningenUitWet(wetten) {
  const soorten = Object.keys(INDIENEN);
  return wetten.flatMap((wet) =>
    (wet?.articles ?? []).flatMap((a) => {
      const items = producedItems(actsOf(a.machine_readable?.execution));
      return items
        .filter((p) => soorten.includes(kindOf(p)))
        .map((p) => ({ artikel: `${wet.$id}#${a.number}`, soort: kindOf(p), besluit: p.requests ?? `${wet.$id}#${a.number}` }));
    }),
  );
}

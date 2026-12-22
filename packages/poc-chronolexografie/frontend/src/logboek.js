/**
 * Het logboek leesbaar: per handeling wat er gebeurde en met welke uitslag,
 * en de keten van een besluit als boom van stappen. Het spel leidt alles
 * af uit de kroniek en het besluit opnieuw genomen (`api.logboek`); dit
 * bestand zet het alleen in woorden.
 *
 * Een stap uit de keten heeft een `soort`: `artikel` (een artikel wordt
 * uitgevoerd), `hook` (een artikel dat bij een fase van het besluit meeloopt),
 * `uitkomst` (een uitvoer van het artikel) of `begrip` (een open begrip, met
 * wie het invulde).
 */
import { genummerd, stapTekst as gedeeldeStapTekst } from '@regelrecht/frontend-shared/chronolex/keten';
import {
  artikelNaam as gedeeldArtikelNaam,
  basisNaam as gedeeldeBasisNaam,
  toon,
  wetNaam as gedeeldeWetNaam,
} from '@regelrecht/frontend-shared/chronolex/waarden';
import { missingFacts } from '@regelrecht/frontend-shared/values';
import { bezwaarBasis, isBesluitSoort, kort, leesbaar, state, toegewezen } from './state.js';

/** A value from the chain in words, shared with RegelHet. */
export { toon };

/** The name the case gives a regelwerk, if any (`api.casus`). */
const naamInCasus = (wet) => state.casus?.regelwerken?.find((r) => r.id === wet)?.naam;

/** The name of a regelwerk, shared with RegelHet, with the names of this case. */
export const wetNaam = (wet) => gedeeldeWetNaam(wet, naamInCasus);

/** `leerplichtwet_1969`, `13a` → `Leerplichtwet 1969 artikel 13a`. */
export const artikelNaam = (wet, artikel) => gedeeldArtikelNaam(wet, artikel, naamInCasus);

/** The article a field rests on (`<regelwerk>#<article>`), with the names of this case. */
export const basisNaam = (basis) => gedeeldeBasisNaam(basis, naamInCasus);

/** Het chronolexogram `id` als `bezwaar 0000aaaa`, als het in `grammen` staat. */
export function gramNaam(id, grammen) {
  const g = grammen.find((x) => x.id === id);
  return `${g ? g.kind.toLowerCase() : 'chronolexogram'} ${kort(id)}`;
}

/** Hoe ver de cel haar kroniek las voor een antwoord (`AnswerProvenance`). */
export const gelezen = (p, grammen) =>
  p.last_record
    ? `${p.records_read} chronolexogram${p.records_read === 1 ? '' : 'men'} t/m ${gramNaam(p.last_record, grammen)}`
    : 'niets uit de kroniek gelezen';

/**
 * De cel die een begrip beantwoordde, zoals de bezoeker haar kent: de naam
 * uit de casus (OBS De Klimop, gemeente Wilgendaal, GGD Wilgendaal) als zij
 * de cel van de casus of een andere cel van de casus is (RFC-048), anders
 * haar id.
 */
export const celNaam = (cel) =>
  (cel === state.casus?.cel && state.casus?.cel_naam) ||
  state.casus?.andere_cellen?.find((a) => a.cel === cel)?.cel_naam ||
  `cel ${cel}`;

/**
 * De kroniek van de cel `cel`: die van de casus, of die van een andere cel
 * van de casus (RFC-048), om daar het laatst gelezen chronolexogram te
 * vinden.
 */
export const grammenVan = (cel, grammen) =>
  cel === state.casus?.cel ? grammen : (state.andere?.find((a) => a.cel === cel)?.grammen ?? grammen);

/** Namen als Nederlandse opsomming: "A", "A en B", "A, B en C". */
export function opsomming(namen) {
  if (namen.length < 2) return namen.join('');
  return `${namen.slice(0, -1).join(', ')} en ${namen[namen.length - 1]}`;
}

/**
 * Eén antwoord van een cel (`AnswerProvenance`): de cel, de reductie waaruit
 * zij antwoordde en hoe ver zij haar kroniek las.
 */
const vanCel = (a, grammen) =>
  `${celNaam(a.answerer)} (reductie ${a.law_id}, ${gelezen(a, grammenVan(a.answerer, grammen))})`;

/**
 * Een koppeling van beleid aan antwoorden van cellen (RFC-048) in woorden:
 * `beleid <id> art. <n>, antwoord <naam> van <cel> (reductie <id>, …)`. Nam
 * het artikel antwoorden van meer cellen op verschillende vragen, dan staan
 * die achter elkaar (synthese, RFC-048). Eén vraag gaat naar één cel.
 */
export function koppeling(by, grammen) {
  const beleid = `beleid ${by.law_id} art. ${by.article}`;
  if (!by.answers.length) return `${beleid}, geen antwoord van een cel`;
  return `${beleid}, ${opsomming(by.answers.map((a) => `antwoord ${a.answer} van ${vanCel(a, grammen)}`))}`;
}

/** Wie een open begrip invulde (`FilledBy`), in een zin. */
export function ingevuldDoor(by, grammen) {
  if (by === 'finding') return 'bevinding van het bestuursorgaan';
  if (by?.regulation) return `ingevuld door ${artikelNaam(by.regulation.law_id, by.regulation.article)}`;
  if (by?.answer) return `ingevuld door ${koppeling(by.answer, grammen)}`;
  return 'niet ingevuld';
}

/** How this app names what the chain names, for the shared chain (frontend-shared/chronolex/keten). */
export const NAMEN = Object.freeze({ wet: wetNaam, artikel: artikelNaam, veld: leesbaar });

/** Een stap uit de keten in woorden: een regel tekst en een toelichting. */
export const stapTekst = (stap) => gedeeldeStapTekst(stap, NAMEN);

/**
 * The chain as a tree. Each step gets a `nummer` (`1`, `1.2`, `1.2.3`) that
 * serves as its key; the chain does not show it.
 */
export { genummerd };

/** Wat een handeling uitkwam, als badge: tekst en kleur. */
export function uitslag(g) {
  const o = g.outputs ?? {};
  if (g.kind === 'AANVRAAG' || g.kind === 'BEZWAAR') return { tekst: 'ontvangen', kleur: 'neutral' };
  if (g.kind === 'EXECUTOGRAM' || g.fact) return { tekst: 'vastgelegd', kleur: 'neutral' };
  if (g.basis === bezwaarBasis()) {
    if (o.bezwaar_ontvankelijk === false) return { tekst: 'niet-ontvankelijk', kleur: 'warning' };
    return o.bestreden_besluit_herroepen
      ? { tekst: 'gegrond', kleur: 'success' }
      : { tekst: 'ongegrond', kleur: 'neutral' };
  }
  if (toegewezen(g) === true) return { tekst: 'toegewezen', kleur: 'success' };
  if (toegewezen(g) === false) return { tekst: 'afgewezen', kleur: 'critical' };
  return { tekst: 'besluit', kleur: 'neutral' };
}

// How an unknown value names a value a hook read from the record the act
// refers to (`$act.refers_to.<name>`) without the act referring to one.
const VIA_VERWIJZING = 'act.refers_to.';

/**
 * What the hooks on act `g` read from the record it refers to while it
 * refers to none (`refers_to` absent), each name once: the names an unknown
 * output misses under `act.refers_to.`. Empty for an act that refers to a
 * record, whatever it misses there: that is the record's gap, not the act's.
 */
export function zonderVerwijzing(g) {
  if (g.refers_to) return [];
  const namen = Object.values(g.outputs ?? {})
    .flatMap(missingFacts)
    .map((f) => String(f.name))
    .filter((n) => n.startsWith(VIA_VERWIJZING))
    .map((n) => n.slice(VIA_VERWIJZING.length).split('.').at(-1));
  return [...new Set(namen)];
}

/** The line the log shows for [`zonderVerwijzing`], or null when the act misses nothing so. */
export function verwijzingOntbreekt(g) {
  const namen = zonderVerwijzing(g);
  if (!namen.length) return null;
  return `De handeling verwijst niet naar een besluit. Wat de regelgeving uit dat besluit leest (${opsomming(namen.map(leesbaar))}), is daarom onbekend.`;
}

/**
 * Why a record without its own explanation (`waarom`) is no decision, as a
 * line of the log, or null for a decision and a fact: a submission holds
 * what its submitter submitted, an announcement or a sending makes the
 * decision it refers to known, and any other act takes no decision itself,
 * following the decision it refers to if it refers to one.
 */
export function geenBesluit(g) {
  if (g.kind === 'EXECUTOGRAM' || g.fact) return null;
  const regel = (toelichting) => ({ naam: 'Geen besluit', toelichting });
  if (state.casus?.indieningen?.some((i) => i.soort === g.kind)) {
    return regel('De cel legde vast wat de indiener indiende.');
  }
  if (isBesluitSoort(g)) return null;
  if (g.kind === 'BEKENDMAKING') return regel('De cel maakte het besluit bekend waarnaar deze bekendmaking verwijst.');
  if (g.kind === 'TOEZENDING') return regel('De cel zond het besluit toe waarnaar deze toezending verwijst.');
  return regel(
    g.refers_to
      ? 'Deze handeling volgt op het besluit waarnaar zij verwijst. Zij neemt zelf geen besluit.'
      : 'Deze handeling neemt zelf geen besluit.',
  );
}

/**
 * Waar staat een begrip uit het model in de tekst van zijn artikel?
 *
 * Het model legt die plek niet vast, dus dit is zoeken, in twee stappen:
 * 1. de beschrijving van het begrip citeert vaak de wettekst tussen
 *    aanhalingstekens ('het post- en bezoekadres'): staat dat citaat in de
 *    tekst, dan is dat de plek;
 * 2. anders de woorden van de naam zelf (`gebouw_of_complex_van_gebouwen`):
 *    alleen als de hele naam in de tekst terugkomt, waarbij er een enkel
 *    woord tussen mag staan en een woord verbogen mag zijn.
 * Geeft `{ woorden, hoe }`: de letterlijke stukken tekst om te arceren, en
 * 'citaat', 'naam' of null als er niets gevonden is.
 */

// Woorden die in de naam staan om het model leesbaar te maken, niet omdat de wet ze gebruikt.
const VULSEL = new Set(['is', 'of', 'en', 'van', 'de', 'het', 'een', 'in', 'op', 'te', 'met', 'door', 'voor', 'als', 'dat', 'die', 'opnemen', 'aanwezig', 'nodig', 'geldt', 'sprake']);
// Eén los woord dat te algemeen is om een plek aan te wijzen.
const TE_ALGEMEEN = new Set(['opgave', 'andere', 'plaats', 'voldoende', 'onvoldoende', 'oordeelt', 'kamer', 'activiteiten', 'redelijke']);
const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// "beeindiging" in de naam is "beëindiging" in de wet.
const letter = (c) => ({ e: '[eéèëê]', i: '[iïí]', o: '[oóö]', u: '[uüú]', a: '[aáä]' }[c] ?? esc(c));
const woordRe = (w) => `${[...w].map(letter).join('')}[\\wÀ-ÿ]*`;

/** Het begrip in het artikel: parameter, invoer, open term of uitvoer. */
export function begripIn(art, naam) {
  const mr = art?.machine_readable ?? {};
  const ex = mr.execution ?? {};
  return [...(ex.parameters ?? []), ...(ex.input ?? []), ...(ex.output ?? [])].find((x) => x.name === naam)
    ?? (mr.open_terms ?? []).find((t) => t.id === naam) ?? null;
}

function uitCitaat(beschrijving, tekst) {
  const laag = tekst.toLowerCase();
  const gevonden = [];
  for (const m of String(beschrijving ?? '').matchAll(/['‘"“]([^'’"”]{4,})['’"”]/g)) {
    const i = laag.indexOf(m[1].toLowerCase());
    if (i >= 0) gevonden.push(tekst.slice(i, i + m[1].length));
  }
  return gevonden;
}

function uitNaam(naam, tekst) {
  // De naam zonder het vulsel aan begin en eind; wat overblijft moet in zijn
  // geheel in de tekst staan. Een deel van de naam is geen vindplaats.
  const reeks = naam.split('_').filter(Boolean);
  while (reeks.length && VULSEL.has(reeks[0])) reeks.shift();
  while (reeks.length && VULSEL.has(reeks[reeks.length - 1])) reeks.pop();
  if (!reeks.length || (reeks.length === 1 && (reeks[0].length < 6 || TE_ALGEMEEN.has(reeks[0])))) return [];
  // Tussen twee woorden: een streepje of spatie, en hooguit twee woorden extra.
  const re = new RegExp(`(?<![\\wÀ-ÿ])${reeks.map(woordRe).join('[\\s-]+(?:[\\wÀ-ÿ]+[\\s-]+){0,2}?')}`, 'gi');
  return [...new Set([...tekst.matchAll(re)].map((m) => m[0]))];
}

export function vindplaats(art, naam) {
  const tekst = String(art?.text ?? '');
  if (!tekst || !naam) return { woorden: [], hoe: null };
  const citaat = uitCitaat(begripIn(art, naam)?.description, tekst);
  if (citaat.length) return { woorden: citaat, hoe: 'citaat' };
  const uit = uitNaam(naam, tekst);
  return { woorden: uit, hoe: uit.length ? 'naam' : null };
}

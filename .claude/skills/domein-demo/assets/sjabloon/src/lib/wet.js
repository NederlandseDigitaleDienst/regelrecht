/**
 * Hulpjes rond een geladen regelwerk: artikelen vinden, de wettekst met zijn
 * verwijzingen ontleden en het machine_readable-deel samenvatten.
 */

// Korte namen per regelwerk; useWetten vult ze uit laws/index.json.
export const KORT = {};

export const LAAG = { WET: 'wet', AMVB: 'algemene maatregel van bestuur' };

export function artikel(wet, nummer) {
  return wet?.doc?.articles?.find((a) => String(a.number) === String(nummer)) ?? null;
}

export function artikelLabel(wetId, nummer) {
  return `${KORT[wetId] ?? wetId} art. ${nummer}`;
}

/** BWB-id → wet-id, uit de geladen regelwerken. */
export function bwbIndex(wetten) {
  return Object.fromEntries(wetten.map((w) => [w.bwb_id, w.id]));
}

/**
 * Splitst de wettekst in de lopende tekst en de verwijzingen. De harvester
 * schrijft verwijzingen als markdown-referentielinks: `[artikel 5][ref1]` in de
 * tekst en `[ref1]: https://wetten.overheid.nl/BWBR…#Artikel5` eronder.
 *
 * Geeft `{ delen, verwijzingen }`: `delen` is de tekst als reeks stukken
 * (`{ tekst }` of `{ tekst, ref }`), `verwijzingen` per ref de url en het doel.
 */
export function ontleedTekst(text, bwb = {}) {
  const defs = {};
  const romp = String(text ?? '')
    .split('\n')
    .filter((regel) => {
      const m = regel.match(/^\s*\[(ref\d+)\]:\s*(\S+)/);
      if (m) defs[m[1]] = m[2];
      return !m;
    })
    .join('\n')
    .trimEnd();

  const verwijzingen = {};
  for (const [ref, url] of Object.entries(defs)) {
    const m = url.match(/(BWBR\d+)[^#]*#?(?:.*Artikel([0-9a-zA-Z:.]+))?/);
    verwijzingen[ref] = { url, bwb: m?.[1] ?? null, wet: m ? bwb[m[1]] ?? null : null, artikel: m?.[2] ?? null };
  }

  const delen = [];
  const re = /\[([^\]]+)\]\[(ref\d+)\]/g;
  let pos = 0;
  for (const m of romp.matchAll(re)) {
    if (m.index > pos) delen.push({ tekst: romp.slice(pos, m.index) });
    delen.push({ tekst: m[1], ref: m[2], ...verwijzingen[m[2]] });
    pos = m.index + m[0].length;
  }
  if (pos < romp.length) delen.push({ tekst: romp.slice(pos) });
  // Witregels van de harvester (dubbele lege regels tussen onderdelen) terug naar één.
  for (const d of delen) d.tekst = d.tekst.replace(/\n{3,}/g, '\n\n');
  return { delen, verwijzingen };
}

/** Het machine_readable-deel van een artikel in vaste vakken. */
export function machine(art) {
  const mr = art?.machine_readable;
  if (!mr) return null;
  const ex = mr.execution ?? {};
  return {
    bevoegd: mr.competent_authority ?? null,
    parameters: ex.parameters ?? [],
    invoer: ex.input ?? [],
    openTermen: mr.open_terms ?? [],
    implementeert: mr.implements ?? [],
    markeringen: mr.markings ?? mr.untranslatables ?? [],
    uitvoer: ex.output ?? [],
    acties: ex.actions ?? [],
  };
}

/** Leesbare naam van een technische naam: underscores eruit. */
export const mens = (naam) => String(naam ?? '').replaceAll('_', ' ');

/**
 * Wet of uitvoeringsbeleid? Van een geladen regelwerk: de soort (voor kleur
 * en groepering) en hoe we het noemen. Beleid is alles wat de organisatie zelf
 * vaststelt om een open norm in te vullen (in laws/index.json: `beleid`).
 * De rest is wet- en regelgeving.
 */
export function herkomst(wet) {
  if (!wet) return null;
  const kort = KORT[wet.id] ?? wet.kort ?? wet.id;
  if (wet.beleid) return { soort: 'beleid', kort, label: 'uitvoeringsbeleid' };
  return { soort: 'wet', kort, label: wet.doc?.regulatory_layer === 'AMVB' ? 'besluit' : 'wet' };
}

/** Welke regelwerken in een trace meededen, in volgorde van eerste gebruik. */
export function regelwerkenInTrace(root, wetVan) {
  const gezien = new Map();
  const loop = (k) => {
    const id = k?.anchor?.law_id;
    if (id && !gezien.has(id)) { const h = herkomst(wetVan(id)); if (h) gezien.set(id, { id, ...h }); }
    for (const c of k?.children ?? []) loop(c);
  };
  loop(root);
  return [...gezien.values()];
}

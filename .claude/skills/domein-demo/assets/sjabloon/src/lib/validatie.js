/**
 * De stand van de controle: per punt het oordeel van een mens en een notitie.
 *
 * In de ontwikkelserver staat de stand in een bestand (dossier/validatie.json
 * naast de app; zie vite.config.js), zodat de bevindingen verwerkt kunnen
 * worden zonder ze over te tikken. In een gebouwde app: localStorage.
 */
import { reactive, watch } from 'vue';
import { b } from '../basePad.js';
import { REGELING } from '../data/regeling.js';

const SLEUTEL = `validatie:${REGELING.id}`;
export const validatie = reactive({ geladen: false, afgerond: null, punten: {}, opBestand: false });

let laden = null;
export function laadValidatie() {
  laden ??= (async () => {
    let stand = null;
    try {
      const r = await fetch(b('/__validatie'));
      if (r.ok && (r.headers.get('content-type') ?? '').includes('json')) { stand = await r.json(); validatie.opBestand = true; }
    } catch { /* geen ontwikkelserver */ }
    if (!stand) { try { stand = JSON.parse(localStorage.getItem(SLEUTEL) ?? 'null'); } catch { stand = null; } }
    validatie.afgerond = stand?.afgerond ?? null;
    validatie.punten = Object.fromEntries((stand?.punten ?? []).map((p) => [p.id, p]));
    validatie.geladen = true;
    let wacht = null;
    watch(() => JSON.stringify([validatie.afgerond, validatie.punten]), () => { clearTimeout(wacht); wacht = setTimeout(bewaar, 300); });
  })();
  return laden;
}

function bewaar() {
  const stand = { regeling: REGELING.id, bijgewerkt: new Date().toISOString(), afgerond: validatie.afgerond, punten: Object.values(validatie.punten) };
  try { localStorage.setItem(SLEUTEL, JSON.stringify(stand)); } catch { /* vol of geblokkeerd */ }
  if (validatie.opBestand) fetch(b('/__validatie'), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(stand, null, 2) }).catch(() => {});
}

/** Zet het oordeel over een punt. `beschrijving` maakt het bestand leesbaar zonder de app. */
export function oordeel(punt, stap, waarde, beschrijving) {
  const oud = validatie.punten[punt.id];
  if (oud?.oordeel === waarde) { validatie.punten[punt.id] = { ...oud, oordeel: null }; return; }
  validatie.punten[punt.id] = { id: punt.id, stap, oordeel: waarde, notitie: oud?.notitie ?? '', beschrijving, signaal: punt.signaal ?? null, op: new Date().toISOString() };
}
export function notitie(punt, stap, tekst, beschrijving) {
  const oud = validatie.punten[punt.id];
  validatie.punten[punt.id] = { id: punt.id, stap, oordeel: oud?.oordeel ?? null, notitie: tekst, beschrijving, signaal: punt.signaal ?? null, op: new Date().toISOString() };
}
export const standVan = (id) => validatie.punten[id] ?? null;

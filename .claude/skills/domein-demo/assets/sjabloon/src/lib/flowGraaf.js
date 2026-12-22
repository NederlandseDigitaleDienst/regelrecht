/**
 * De graaf voor vue-flow, in de vorm van de RegelRecht-demo: een kader per
 * artikel, daarin vakken (invoer, open termen, uitvoer) met een rij per item.
 * Lijnen lopen van leverancier naar afnemer:
 *
 *  - binding:    een uitvoer → de invoer die hem leest (input.source);
 *  - delegatie:  de uitvoer van het invullende artikel → de open term (implements);
 *  - verwijzing: kader → kader, een link in de wettekst;
 *  - hook:       het besluit → het artikel dat erop haakt (produces ↔ hooks,
 *                zoals de Awb op elke BESCHIKKING).
 *
 * Twee standen. 'keten': de artikelen van de casus, uitgeklapt, in de kolommen
 * van de keten. 'stelsel': alle artikelen van alle geladen regelwerken, de
 * uitvoerbare uitgeklapt, de rest als kaartje, in een kolom per regelwerk.
 */
import { MarkerType } from '@vue-flow/core';
import { bwbIndex, herkomst, ontleedTekst, KORT } from './wet.js';
import { besluitSoorten, haaktOp } from './besluit.js';
import { KETEN } from '../data/keten.js';

export const ITEM_H = 26;
const ITEM_GAP = 4;
const BOX_PAD = 8;
const BOX_LABEL_H = 22;
const HEADER_H = 48;
const PAD = 10;
export const W = 300;
const COMPACT_H = 44;
const COL_GAP = 140;
const ROW_GAP = 28;

const id = (wet, nr) => `${wet}#${nr}`;

function vakken(art) {
  const mr = art.machine_readable;
  if (!mr) return [];
  const ex = mr.execution ?? {};
  const v = [];
  const invoer = (ex.input ?? []).map((i) => ({ naam: i.name, ref: i.source ?? null }));
  if (invoer.length) v.push({ soort: 'invoer', label: 'Invoer uit ander artikel', items: invoer });
  const params = (ex.parameters ?? []).map((p) => ({ naam: p.name }));
  if (params.length) v.push({ soort: 'gegevens', label: 'Gegevens uit de aanvraag', items: params });
  const ot = (mr.open_terms ?? []).map((t) => ({ naam: t.id, perGeval: !!t.decided_per_case_by }));
  if (ot.length) v.push({ soort: 'open', label: 'Open termen', items: ot });
  const uit = (ex.output ?? []).map((o) => ({ naam: o.name }));
  if (uit.length) v.push({ soort: 'uitvoer', label: 'Uitvoer', items: uit });
  return v;
}

const vakHoogte = (n) => BOX_LABEL_H + n * ITEM_H + (n - 1) * ITEM_GAP + BOX_PAD;
const kaderHoogte = (vs) => (vs.length ? HEADER_H + vs.reduce((s, v) => s + vakHoogte(v.items.length) + PAD, 0) : COMPACT_H);

export function bouwFlow(wetten, stand = 'keten', toon = { binding: true, delegatie: true, verwijzing: true, hook: true }) {
  const bwb = bwbIndex(wetten);
  const perWet = Object.fromEntries(wetten.map((w) => [w.id, w]));
  const artikelVan = (wet, nr) => perWet[wet]?.doc.articles.find((a) => String(a.number) === String(nr));

  // Welke artikelen, en waar.
  const plek = new Map(); // id -> {wet, nr, kolom, stap?}
  if (stand === 'keten') {
    KETEN.forEach((s, k) => s.artikelen.forEach((a) => plek.set(id(a.wet, a.nr), { wet: a.wet, nr: a.nr, kolom: k, stap: s })));
    // Het uitvoerbare beleid in een eigen kolom rechts: daar komen de
    // delegatielijnen vandaan die de open termen van de keten invullen.
    for (const w of wetten.filter((x) => x.beleid)) {
      for (const a of w.doc.articles) if (a.machine_readable) plek.set(id(w.id, a.number), { wet: w.id, nr: String(a.number), kolom: KETEN.length + 1, beleid: true });
    }
  } else {
    wetten.forEach((w, k) => w.doc.articles.forEach((a) => plek.set(id(w.id, a.number), { wet: w.id, nr: String(a.number), kolom: k })));
  }

  // Hooks: welk artikel haakt aan op welk soort besluit. In de keten-stand
  // komen de hook-artikelen (de Awb) in een eigen kolom, rechts van alles.
  const haakt = {};
  for (const w of wetten) for (const a of w.doc.articles) for (const h of a.machine_readable?.hooks ?? []) {
    const lc = haaktOp(h.applies_to);
    if (lc) (haakt[lc] ??= []).push({ wet: w.id, nr: String(a.number), stage: h.applies_to.stage ?? (h.applies_to.submission ? 'AANVRAAG' : 'BESLUIT'), punt: h.hook_point });
  }
  const hooks = [];
  for (const [kid, p] of [...plek]) {
    for (const lc of besluitSoorten(artikelVan(p.wet, p.nr)?.machine_readable?.execution?.produces)) for (const h of haakt[lc] ?? []) {
      const doel = id(h.wet, h.nr);
      if (!plek.has(doel)) plek.set(doel, { wet: h.wet, nr: h.nr, kolom: KETEN.length + 2, hook: true });
      hooks.push({ van: kid, naar: doel, label: `${lc} · ${h.stage} · ${h.punt}` });
    }
  }

  // Verwijzingen uit de tekst; in de keten-stand komen genoemde artikelen erbij.
  const verwijzingen = [];
  for (const [kid, p] of [...plek]) {
    const art = artikelVan(p.wet, p.nr);
    if (!art) continue;
    const gezien = new Set();
    for (const v of Object.values(ontleedTekst(art.text, bwb).verwijzingen)) {
      if (!v.wet || !v.artikel || !artikelVan(v.wet, v.artikel)) continue;
      const doel = id(v.wet, v.artikel);
      if (doel === kid || gezien.has(doel)) continue;
      gezien.add(doel);
      if (!plek.has(doel)) plek.set(doel, { wet: v.wet, nr: v.artikel, kolom: stand === 'keten' ? KETEN.length : wetten.findIndex((w) => w.id === v.wet), extra: true });
      verwijzingen.push({ van: kid, naar: doel });
    }
  }

  // Indeling: per kolom onder elkaar; in de stelsel-stand per regelwerk een
  // paar subkolommen, telkens de laagste aanvullend.
  const nodes = [];
  const kolomX = [];
  let x = 0;
  const kolommen = new Map();
  for (const [kid, p] of plek) (kolommen.get(p.kolom) ?? kolommen.set(p.kolom, []).get(p.kolom)).push([kid, p]);
  const volgorde = [...kolommen.keys()].sort((a, b) => a - b);
  const posities = {};
  for (const k of volgorde) {
    const lijst = kolommen.get(k).sort((a, b) => String(a[1].nr).localeCompare(String(b[1].nr), 'nl', { numeric: true }));
    const sub = stand === 'stelsel' ? Math.max(1, Math.ceil(lijst.length / 30)) : 1;
    const hoogtes = Array(sub).fill(60);
    kolomX[k] = x;
    for (const [kid, p] of lijst) {
      const art = artikelVan(p.wet, p.nr);
      const vs = vakken(art);
      const h = kaderHoogte(vs);
      const s = hoogtes.indexOf(Math.min(...hoogtes));
      posities[kid] = { x: x + s * (W + 30), y: hoogtes[s], h, vs, art, p };
      hoogtes[s] += h + ROW_GAP;
    }
    x += sub * (W + 30) + COL_GAP;
  }

  // Kaders, vakken en items.
  const itemId = {}; // `${artikelId}|${soort}|${naam}` -> node id
  for (const [kid, pos] of Object.entries(posities)) {
    const { p, art, vs } = pos;
    nodes.push({
      id: kid,
      type: 'artikel',
      position: { x: pos.x, y: pos.y },
      style: { width: `${W}px`, height: `${pos.h}px` },
      data: { wet: p.wet, nr: p.nr, label: `${KORT[p.wet] ?? p.wet} ${/^\d/.test(p.nr) ? 'art. ' : ''}${p.nr}`, sub: p.stap?.vraag ?? (p.hook ? 'haakt aan op elk besluit' : null) ?? (perWet[p.wet]?.beleid ? `beleid (${perWet[p.wet].beleid})` : art?.machine_readable ? 'uitvoerbaar' : 'alleen tekst'), uitvoerbaar: !!art?.machine_readable, extra: !!p.extra, beleid: !!perWet[p.wet]?.beleid, laag: herkomst(perWet[p.wet])?.label ?? null },
    });
    let y = HEADER_H;
    for (const v of vs) {
      const vid = `${kid}|${v.soort}`;
      const vh = vakHoogte(v.items.length);
      nodes.push({ id: vid, type: 'vak', parentNode: kid, extent: 'parent', draggable: false, selectable: false, position: { x: PAD, y }, style: { width: `${W - 2 * PAD}px`, height: `${vh}px` }, data: { soort: v.soort, label: v.label } });
      v.items.forEach((it, n) => {
        const iid = `${vid}|${it.naam}`;
        itemId[`${kid}|${v.soort}|${it.naam}`] = iid;
        nodes.push({ id: iid, type: 'item', parentNode: vid, extent: 'parent', draggable: false, selectable: false, position: { x: 6, y: BOX_LABEL_H + n * (ITEM_H + ITEM_GAP) }, style: { width: `${W - 2 * PAD - 12}px`, height: `${ITEM_H}px` }, data: { soort: v.soort, naam: it.naam, perGeval: it.perGeval, ref: it.ref } });
      });
      y += vh + PAD;
    }
  }

  // Wie levert welke uitvoer.
  const levert = {};
  for (const [kid, pos] of Object.entries(posities)) for (const v of pos.vs) if (v.soort === 'uitvoer') for (const it of v.items) levert[`${pos.p.wet}#${it.naam}`] = itemId[`${kid}|uitvoer|${it.naam}`];

  const edges = [];
  const kleur = { binding: 'var(--primitives-color-accent-600, #154273)', delegatie: '#c27400', verwijzing: 'var(--primitives-color-neutral-400, #999)', hook: '#6b3fa0' };
  const lijn = (eid, source, target, soort, label) => {
    if (!source || !target || !toon[soort]) return;
    edges.push({
      id: eid, source, target, type: 'default', // gebogen lijnen label: undefined,
      data: { soort, label },
      markerEnd: { type: MarkerType.ArrowClosed, color: kleur[soort] },
      style: { stroke: kleur[soort], strokeWidth: soort === 'verwijzing' ? 1.2 : 2, strokeDasharray: soort === 'verwijzing' ? '4 3' : undefined },
      zIndex: soort === 'verwijzing' ? 0 : 10,
    });
  };
  for (const [kid, pos] of Object.entries(posities)) {
    for (const v of pos.vs) {
      if (v.soort !== 'invoer') continue;
      for (const it of v.items) {
        const wet = it.ref?.regulation ?? pos.p.wet;
        lijn(`b:${kid}:${it.naam}`, levert[`${wet}#${it.ref?.output}`], itemId[`${kid}|invoer|${it.naam}`], 'binding', it.ref?.output);
      }
    }
    for (const imp of pos.art?.machine_readable?.implements ?? []) {
      const doel = id(imp.law, imp.article);
      lijn(`d:${kid}:${imp.open_term}`, levert[`${pos.p.wet}#${imp.open_term}`] ?? kid, itemId[`${doel}|open|${imp.open_term}`] ?? doel, 'delegatie', imp.open_term);
    }
  }
  for (const v of verwijzingen) lijn(`v:${v.van}:${v.naar}`, v.van, v.naar, 'verwijzing');
  for (const h of hooks) lijn(`h:${h.van}:${h.naar}`, h.van, h.naar, 'hook', h.label);

  return { nodes, edges, tellingen: { artikelen: Object.keys(posities).length, binding: edges.filter((e) => e.data.soort === 'binding').length, delegatie: edges.filter((e) => e.data.soort === 'delegatie').length, verwijzing: edges.filter((e) => e.data.soort === 'verwijzing').length, hook: edges.filter((e) => e.data.soort === 'hook').length } };
}

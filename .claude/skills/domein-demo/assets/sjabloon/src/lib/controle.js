/**
 * De controle bij de eerste keer openen: alles wat de regeling met iets anders
 * verbindt, als lijst om na te lopen. Niets is met de hand opgesomd; elke regel
 * komt uit de geladen regelwerken.
 *
 *  1. bronnen:      elk regelwerk, met versiedatum en de link naar de bron;
 *  2. verwijzingen: elke link in de tekst van een uitvoerbaar artikel, met het doel ernaast;
 *  3. bindingen:    elke invoer die een uitkomst van een ander artikel leest;
 *  4. open termen:  wat de wet openlaat, wie het invult en wie per geval beslist;
 *  5. hooks:        welke artikelen aanhaken op een besluit (zoals de Awb);
 *  6. scenario's:   de tests.
 *
 * Elk punt krijgt een `signaal` als de app zelf al iets ziet dat niet klopt
 * (het doel is niet geladen, een binding wijst naar niets). Het oordeel
 * (klopt, klopt niet, met notitie) geeft een mens; zie ControleView.vue.
 */
import { besluitSoorten, haaktOp } from './besluit.js';
import { bwbIndex, ontleedTekst, KORT } from './wet.js';

const naam = (wet, nr) => `${KORT[wet] ?? wet} ${/^\d/.test(String(nr)) ? 'artikel ' : ''}${nr}`;

/** De nieuwste versie per regelwerk. */
export function nieuwste(wetten) {
  const per = new Map();
  for (const w of wetten) {
    const oud = per.get(w.id);
    if (!oud || String(w.doc.valid_from) > String(oud.doc.valid_from)) per.set(w.id, w);
  }
  return [...per.values()];
}

/** De zin rond een stuk tekst: van de vorige punt of regelovergang tot de volgende. */
function zinRond(delen, i) {
  const voor = delen.slice(0, i).map((d) => d.tekst).join('');
  const na = delen.slice(i + 1).map((d) => d.tekst).join('');
  const start = Math.max(voor.lastIndexOf('\n'), voor.lastIndexOf('. ')) + 1;
  const eindes = [na.indexOf('\n'), na.indexOf('. ')].filter((x) => x >= 0);
  const eind = eindes.length ? Math.min(...eindes) + 1 : na.length;
  return { voor: voor.slice(start).trimStart(), link: delen[i].tekst, na: na.slice(0, eind).trimEnd() };
}

/**
 * Verwijzingen uit de lopende tekst, voor regelwerken waarvan de tekst geen
 * links heeft: "artikel 1, onder f, van de Zorgverzekeringswet", "artikel 24,
 * eerste lid, van die wet", "artikel 3". Dit is herkennen, geen zekerheid:
 * daarom staat bij elk punt dat het uit de tekst is herkend.
 */
const TELW = '(?:eerste|tweede|derde|vierde|vijfde|zesde|zevende|achtste|negende|tiende|elfde|twaalfde)';
const NR = '\\d+[a-z]{0,2}(?:[.:]\\d+[a-z]{0,2})*';
const VERW = new RegExp(`artikel(?:en)? (${NR})((?:(?:,| of| en| tot en met) ${NR}(?![\\wÀ-ÿ]))*)((?:,? ?(?:${TELW}(?: (?:of|en|tot en met) ${TELW})? lid|onder(?:deel)? [a-z]{1,2}(?![a-z])|lid \\d+))*)(,? ?van (?:de|het|die) )?`, 'gi');
const NAAM_ONBEKEND = /^([A-Z][^\s,;.:]*(?: (?:op|de|het|van|inzake|en|der|voor|bij)(?= )| [A-Z0-9][^\s,;.:]*)*)/;
const kaal = (n) => String(n ?? '').replace(/^(de|het) /i, '');
function uitTekst(tekst, w, wetten) {
  const plat = String(tekst ?? '').replace(/\s+/g, ' ');
  const namen = wetten.map((x) => ({ wet: x, naam: kaal(x.naam).toLowerCase() })).filter((n) => n.naam.length > 3).sort((a, b) => b.naam.length - a.naam.length);
  const uit = [];
  let laatste = null; // de laatst genoemde wet, voor "van die wet"
  for (const m of plat.matchAll(VERW)) {
    const na = plat.slice(m.index + m[0].length);
    let doel = { wet: w, onbekend: null };
    let lengte = m[0].length;
    const nummers = [m[1], ...(m[2].match(new RegExp(NR, 'g')) ?? [])];
    const van = m[4];
    if (van) {
      const bekend = namen.find((n) => na.toLowerCase().startsWith(n.naam));
      if (/die $/.test(van) && /^wet/.test(na)) { doel = laatste ?? doel; lengte += 3; }
      else if (bekend) { doel = { wet: bekend.wet, onbekend: null }; lengte += bekend.naam.length; laatste = doel; }
      else {
        // "Wet studiefinanciering 2000": een naam met kleine letters eindigt op een jaartal.
        const naam = /^([A-Z][^\s,;.:]*(?: [a-zà-ÿ-]+){1,5} \d{4})/.exec(na)?.[1] ?? /^([A-Z][^\s,;.:]*(?: [a-zà-ÿ-]+){1,4})(?=[,;.])/.exec(na)?.[1] ?? NAAM_ONBEKEND.exec(na)?.[1];
        if (naam && /wet|besluit|regeling|verordening|boek|reglement/i.test(naam)) { doel = { wet: null, onbekend: naam }; lengte += naam.length; laatste = doel; }
        else lengte -= van.length; // "artikel 3 van de aanvrager": geen wet, dus de eigen wet
      }
    }
    const voor = plat.slice(0, m.index);
    const start = Math.max(voor.lastIndexOf('. '), voor.lastIndexOf('; ')) + 1;
    const rest = plat.slice(m.index + lengte);
    const eindes = [rest.indexOf('. '), rest.indexOf('; ')].filter((x) => x >= 0);
    const eind = eindes.length ? Math.min(...eindes) + 1 : rest.length;
    const zin = { voor: voor.slice(start).trimStart(), link: plat.slice(m.index, m.index + lengte).trimEnd(), na: rest.slice(0, eind) };
    for (const artikel of nummers) uit.push({ artikel, wet: doel.wet, onbekend: doel.onbekend, zin });
  }
  return uit;
}

export function bouwControle(alleWetten, regelingId) {
  const wetten = nieuwste(alleWetten);
  const bwb = bwbIndex(wetten);
  const perWet = Object.fromEntries(wetten.map((w) => [w.id, w]));
  const art = (wet, nr) => perWet[wet]?.doc.articles.find((a) => String(a.number) === String(nr)) ?? null;
  const uitvoerbaar = wetten.flatMap((w) => w.doc.articles.filter((a) => a.machine_readable).map((a) => ({ w, a })));
  // De regeling zelf eerst, daarna de rest in de volgorde van laden.
  uitvoerbaar.sort((x, y) => (y.w.id === regelingId) - (x.w.id === regelingId));

  // Wie levert welke uitkomst.
  const levert = {};
  for (const { w, a } of uitvoerbaar) for (const o of a.machine_readable.execution?.output ?? []) levert[`${w.id}#${o.name}`] = { wet: w.id, nr: String(a.number), uitvoer: o };

  const bronnen = wetten.map((w) => {
    const arts = w.doc.articles ?? [];
    const url = w.doc.url ?? (w.doc.bwb_id ? `https://wetten.overheid.nl/${w.doc.bwb_id}/${w.doc.valid_from}` : null);
    return {
      id: `bron:${w.id}`, wet: w.id, titel: w.naam ?? w.id, kort: KORT[w.id] ?? w.id,
      laag: w.beleid ? 'uitvoeringsbeleid' : String(w.doc.regulatory_layer ?? '').toLowerCase(),
      versie: String(w.doc.valid_from ?? ''), bwb: w.doc.bwb_id ?? null, url,
      artikelen: arts.length, uitvoerbaar: arts.filter((a) => a.machine_readable).length,
      signaal: !url ? 'Geen link naar de bron in het regelwerk: zoek de bron op en controleer de tekst met de hand.' : null,
    };
  });

  const verwijzingen = [];
  for (const { w, a } of uitvoerbaar) {
    const { delen } = ontleedTekst(a.text, bwb);
    const invoer = a.machine_readable.execution?.input ?? [];
    delen.forEach((d, i) => {
      if (!d.ref) return;
      const doelWet = d.wet ?? (d.bwb === w.doc.bwb_id ? w.id : null);
      const doel = doelWet && d.artikel ? art(doelWet, d.artikel) : null;
      if (doelWet === w.id && String(d.artikel) === String(a.number)) return; // verwijst naar zichzelf
      // Leest het model iets uit het artikel waarnaar de tekst verwijst?
      const leest = invoer.filter((x) => {
        if (!x.source?.output) return false;
        const l = levert[`${x.source.regulation ?? w.id}#${x.source.output}`];
        return l && l.wet === doelWet && l.nr === String(d.artikel);
      }).map((x) => x.name);
      const signaal = !d.bwb ? null
        : !doelWet ? 'Dit regelwerk is niet geladen: hoort het bij het stelsel?'
        : d.artikel && !doel ? 'Het regelwerk is geladen, maar dit artikel staat er niet in.'
        : null;
      verwijzingen.push({
        herkend: false,
        id: `verw:${w.id}#${a.number}:${d.ref}`, van: { wet: w.id, nr: String(a.number), naam: naam(w.id, a.number) },
        zin: zinRond(delen, i), url: d.url,
        doel: { wet: doelWet, nr: d.artikel ?? null, bwb: d.bwb, naam: doelWet ? (d.artikel ? naam(doelWet, d.artikel) : KORT[doelWet] ?? doelWet) : d.bwb ?? 'buiten de wettenbank', tekst: doel?.text ?? null, uitvoerbaar: !!doel?.machine_readable },
        leest, signaal,
        hint: !signaal && doel && !leest.length ? (doel.machine_readable ? 'De tekst verwijst hiernaar, maar het model leest er niets uit. Klopt dat?' : 'Het doel is alleen tekst: het model kan er niets uit lezen.') : null,
      });
    });
  }

  // Regelwerken zonder links in de tekst: de verwijzingen uit de lopende tekst herkennen.
  for (const { w, a } of uitvoerbaar) {
    if (verwijzingen.some((v) => v.van.wet === w.id && v.van.nr === String(a.number))) continue;
    const invoer = a.machine_readable.execution?.input ?? [];
    const gezien = new Set();
    for (const v of uitTekst(a.text, w, wetten)) {
      const doelWet = v.wet?.id ?? null;
      if (doelWet === w.id && v.artikel === String(a.number)) continue;
      const sleutel = `${doelWet ?? v.onbekend}#${v.artikel}`;
      if (gezien.has(sleutel)) continue;
      gezien.add(sleutel);
      const doel = doelWet ? art(doelWet, v.artikel) : null;
      const leest = invoer.filter((x) => {
        if (!x.source?.output) return false;
        const l = levert[`${x.source.regulation ?? w.id}#${x.source.output}`];
        return l && l.wet === doelWet && l.nr === v.artikel;
      }).map((x) => x.name);
      // Leest het model iets uit dat regelwerk, ook al is het een ander artikel?
      const uitWet = invoer.filter((x) => x.source?.output && (x.source.regulation ?? w.id) === doelWet).map((x) => x.name);
      const signaal = !doelWet ? `${v.onbekend} is niet geladen: hoort dit regelwerk bij het stelsel?` : !doel ? `${KORT[doelWet] ?? doelWet} is geladen, maar artikel ${v.artikel} staat er niet in.` : null;
      const bron = v.wet?.doc;
      verwijzingen.push({
        herkend: true,
        id: `verw:${w.id}#${a.number}:${sleutel}`, van: { wet: w.id, nr: String(a.number), naam: naam(w.id, a.number) },
        zin: v.zin, url: bron?.bwb_id ? `https://wetten.overheid.nl/${bron.bwb_id}/${bron.valid_from}#Artikel${v.artikel}` : null,
        doel: { wet: doelWet, nr: v.artikel, bwb: bron?.bwb_id ?? null, naam: doelWet ? naam(doelWet, v.artikel) : `${v.onbekend}, artikel ${v.artikel}`, tekst: doel?.text ?? null, uitvoerbaar: !!doel?.machine_readable },
        leest, signaal,
        hint: signaal || leest.length ? null
          : !doel.machine_readable ? (uitWet.length && doelWet !== w.id ? `Dit artikel is alleen tekst. Het model leest wel uit ${KORT[doelWet] ?? doelWet}: ${uitWet.join(', ').replaceAll('_', ' ')}. Is dat hetzelfde?` : 'Het doel is alleen tekst: het model kan er niets uit lezen.')
          : 'De tekst verwijst hiernaar, maar het model leest er niets uit. Klopt dat?',
      });
    }
  }

  const bindingen = [];
  for (const { w, a } of uitvoerbaar) {
    for (const x of a.machine_readable.execution?.input ?? []) {
      if (!x.source?.output) continue;
      const bronWet = x.source.regulation ?? w.id;
      const l = levert[`${bronWet}#${x.source.output}`];
      bindingen.push({
        id: `bind:${w.id}#${a.number}:${x.name}`, van: { wet: w.id, nr: String(a.number), naam: naam(w.id, a.number) },
        invoer: x.name, uitleg: x.description ?? null, overGrens: bronWet !== w.id,
        bron: { wet: bronWet, uitvoer: x.source.output, nr: l?.nr ?? null, naam: l ? naam(l.wet, l.nr) : KORT[bronWet] ?? bronWet, uitleg: l?.uitvoer.description ?? null, tekst: l ? art(l.wet, l.nr)?.text ?? null : null },
        signaal: !perWet[bronWet] ? 'Het regelwerk waaruit gelezen wordt, is niet geladen.' : !l ? `Geen artikel in ${KORT[bronWet] ?? bronWet} levert "${x.source.output}": de binding wijst naar niets.` : null,
      });
    }
  }

  const invullers = {};
  for (const { w, a } of uitvoerbaar) for (const m of a.machine_readable.implements ?? []) {
    (invullers[`${m.law}#${m.article}#${m.open_term}`] ??= []).push({ wet: w.id, nr: String(a.number), naam: naam(w.id, a.number), beleid: !!w.beleid, geletOp: m.gelet_op ?? null });
  }
  const openTermen = [];
  for (const { w, a } of uitvoerbaar) {
    for (const t of a.machine_readable.open_terms ?? []) {
      const wie = invullers[`${w.id}#${a.number}#${t.id}`] ?? [];
      openTermen.push({
        id: `open:${w.id}#${a.number}:${t.id}`, van: { wet: w.id, nr: String(a.number), naam: naam(w.id, a.number) },
        term: t.id, uitleg: t.description ?? null, perGeval: t.decided_per_case_by ?? null, gedelegeerd: t.delegated_to ?? null, grondslag: t.legal_basis ?? null,
        invullers: wie,
        signaal: !wie.length && !t.decided_per_case_by ? 'Niemand vult deze term in en niemand beslist per geval: de engine kan hier niet verder.' : null,
      });
    }
  }
  // Een invulling die naar een term wijst die niet bestaat.
  for (const [sleutel, wie] of Object.entries(invullers)) {
    const [wet, nr, term] = sleutel.split('#');
    if (openTermen.some((t) => t.van.wet === wet && t.van.nr === nr && t.term === term)) continue;
    for (const x of wie) openTermen.push({
      id: `open:${wet}#${nr}:${term}:${x.wet}#${x.nr}`, van: { wet, nr, naam: naam(wet, nr) }, term, uitleg: null, perGeval: null, gedelegeerd: null, grondslag: null, invullers: [x],
      signaal: perWet[wet] ? `${x.naam} vult "${term}" in, maar ${naam(wet, nr)} kent die open term niet.` : `${x.naam} vult een term in van een regelwerk dat niet geladen is.`,
    });
  }

  const hooks = [];
  const haken = uitvoerbaar.flatMap(({ w, a }) => (a.machine_readable.hooks ?? []).map((h) => ({ w, a, h })));
  for (const { w, a } of uitvoerbaar) for (const soort of besluitSoorten(a.machine_readable.execution?.produces)) {
    const bij = haken.filter((x) => haaktOp(x.h.applies_to) === soort);
    hooks.push({
      id: `hook:${w.id}#${a.number}:${soort}`, van: { wet: w.id, nr: String(a.number), naam: naam(w.id, a.number) }, soort,
      haken: bij.map((x) => ({ wet: x.w.id, nr: String(x.a.number), naam: naam(x.w.id, x.a.number), moment: x.h.applies_to?.stage ?? null, punt: x.h.hook_point ?? null, levert: (x.a.machine_readable.execution?.output ?? []).map((o) => o.name) })),
      signaal: !bij.length ? `Dit artikel neemt een besluit (${soort}), maar er haakt niets op aan. Is de Algemene wet bestuursrecht geladen?` : null,
    });
  }

  return { bronnen, verwijzingen, bindingen, openTermen, hooks };
}

export const STAPPEN = [
  { id: 'bronnen', titel: 'Bronnen', vraag: 'Zijn dit de goede regelwerken, in de versie die geldt?', uitleg: 'Open de bron en vergelijk de versiedatum. Mist er een regelwerk dat bij het stelsel hoort, zet dat in een notitie.' },
  { id: 'verwijzingen', titel: 'Verwijzingen in de tekst', vraag: 'Wijst elke verwijzing naar het goede artikel, en doet het model er iets mee?', uitleg: 'Links de zin uit de wet, rechts het artikel waarnaar die verwijst. Een verwijzing naar een regelwerk dat niet geladen is, is een keuze: hoort het erbij of niet?' },
  { id: 'bindingen', titel: 'Bindingen in het model', vraag: 'Leest elk artikel de goede uitkomst van het goede artikel?', uitleg: 'Een binding is een verwijzing die het model uitvoert: het ene artikel leest wat het andere bepaalt.' },
  { id: 'openTermen', titel: 'Open termen', vraag: 'Laat de wet dit echt open, en vult de goede partij het in?', uitleg: 'Wat de wet aan een lagere regeling, aan beleid of aan de behandelaar laat.' },
  { id: 'hooks', titel: 'Besluiten en wat erop aanhaakt', vraag: 'Is dit een besluit, en haken de goede artikelen aan?', uitleg: 'Algemene regels, zoals die van de Algemene wet bestuursrecht, gelden zonder dat de regeling ze noemt.' },
  { id: 'scenarios', titel: "Scenario's", vraag: "Slagen de tests, en zijn dit de gevallen waar het om gaat?", uitleg: "Draai de scenario's. Een scenario dat mislukt, is een bevinding." },
];

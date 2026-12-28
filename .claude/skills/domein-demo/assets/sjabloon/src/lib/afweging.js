/**
 * De trace van de engine als afweging in gewone taal, voor de brief bij een
 * besluit. Per stap van de keten: de vraag, het antwoord, en daaronder wat er
 * is nagegaan, met het artikel en wie het bepaalde (de wet, het beleid, de
 * organisatie
 * zelf of de opgave). De zinnen komen uit de beschrijvingen in de regelwerken
 * ("Of …"), niet uit de technische namen.
 */

// Volle naam per regelwerk, voor in een brief; useWetten vult ze uit laws/index.json.
export const VOLLE_NAAM = {};
const LID = ['eerste', 'tweede', 'derde', 'vierde', 'vijfde', 'zesde', 'zevende', 'achtste'];

const EENHEID = {};
/** Een getal zoals het in een brief staat: eurocent als euro, de rest zoals het is. */
export function bedrag(waarde, eenheid) {
  if (typeof waarde !== 'number') return null;
  if (eenheid === 'eurocent') return (waarde / 100).toLocaleString('nl-NL', { style: 'currency', currency: 'EUR' });
  if (eenheid === 'euro') return waarde.toLocaleString('nl-NL', { style: 'currency', currency: 'EUR' });
  if (eenheid === 'ratio') return `${(waarde * 100).toLocaleString('nl-NL', { maximumFractionDigits: 2 })}%`;
  return eenheid ? `${waarde.toLocaleString('nl-NL')} ${eenheid}` : String(waarde);
}
export const eenheidVan = (wetId, naam) => EENHEID[`${wetId}#${naam}`] ?? null;
/**
 * De eenheden van alle uitkomsten en invoer, één keer bij het laden. Een
 * bedrag (type amount) zonder eenheid is in RegelRecht in eurocent.
 */
export function leesEenheden(wetten) {
  for (const w of wetten) for (const a of w.doc?.articles ?? []) {
    const ex = a.machine_readable?.execution ?? {};
    for (const x of [...(ex.output ?? []), ...(ex.parameters ?? []), ...(ex.input ?? [])]) {
      const e = x.type_spec?.unit ?? (x.type === 'amount' ? 'eurocent' : null);
      if (e) EENHEID[`${w.id}#${x.name}`] ??= e;
    }
  }
}

/** Alle beschrijvingen uit de geladen regelwerken: per wet en naam. */
function beschrijvingen(wetten) {
  const uit = {};
  for (const w of wetten) {
    for (const a of w.doc?.articles ?? []) {
      const mr = a.machine_readable ?? {};
      const ex = mr.execution ?? {};
      for (const x of [...(ex.output ?? []), ...(ex.parameters ?? []), ...(ex.input ?? [])]) {
        if (x.description) uit[`${w.id}#${x.name}`] ??= x.description;
        if (x.type_spec?.unit) EENHEID[`${w.id}#${x.name}`] ??= x.type_spec.unit;
      }
      for (const t of mr.open_terms ?? []) if (t.description) uit[`${w.id}#${t.id}`] ??= t.description;
    }
  }
  return uit;
}

// "Of sprake is van een onderneming (artikel 2), en daarmee …" wordt
// "sprake is van een onderneming". Verwijzingen tussen haakjes gaan eruit:
// het artikel staat er al los bij.
function zin(beschrijving, naam) {
  let t = String(beschrijving ?? '').replace(/\s+/g, ' ').trim();
  if (!t) { const n = naam.replaceAll('_', ' '); return n.charAt(0).toUpperCase() + n.slice(1); }
  t = t.replace(/\s*\([^)]*\)/g, '').replace(/, (en daarmee|in de woorden van) .*$/, '').replace(/[.;:]\s*$/, '');
  t = t.replace(/;.*$/, '').replace(/\.\s+[A-Z].*$/, ''); // alleen de eerste zin
  return t.charAt(0).toUpperCase() + t.slice(1);
}

function artikelVan(node) {
  const a = node.anchor;
  if (!a) return '';
  const lid = node.legal_basis?.paragraph;
  const nr = Number(lid);
  const lidTekst = lid ? `, ${LID[nr - 1] ? `${LID[nr - 1]} lid` : `lid ${lid}`}` : '';
  // De beleidsregel heeft geen artikelnummers maar onderdelen met een naam.
  const soort = /^\d/.test(String(a.article)) ? 'artikel' : 'onderdeel';
  return `${soort} ${a.article}${lidTekst}${lid ? ',' : ''} van ${VOLLE_NAAM[a.law_id] ?? a.law_id}`;
}

const antwoord = (v) => (v === true ? 'ja' : v === false ? 'nee' : v == null ? 'onbekend' : String(v));

/**
 * Loopt de trace van één stap af. Geeft regels `{ tekst, antwoord, artikel, door }`.
 * `door` zegt wie de uitkomst bepaalde: 'wet' (de regel rekent het uit),
 * 'beleid' (een beleidsregel vult de open norm in), 'oordeel' (een oordeel van
 * de behandelaar) of 'opgave' (wat de aanvrager opgaf).
 */
function regelsVan(root, tekstVan, beleidIds, opgave, gezien, oordeelIds) {
  const regels = [];
  const voeg = (sleutel, r) => { if (!gezien.has(sleutel)) { gezien.add(sleutel); regels.push(r); } };
  // Na de kinderen de knoop zelf: eerst de onderbouwing, dan de conclusie.
  // De Awb-haken staan apart in de brief (motivering, bezwaar) en blijven hier weg.
  const loop = (k, wetId) => {
    const law = k.anchor?.law_id ?? wetId;
    if (k.node_type === 'hook_resolution') return;
    for (const c of k.children ?? []) loop(c, law);
    if (k.node_type === 'action' && ['boolean', 'number'].includes(typeof k.result)) {
      const sleutel = `${law}#${k.name}`;
      voeg(sleutel, {
        tekst: zin(tekstVan[sleutel], k.name), antwoord: bedrag(k.result, EENHEID[sleutel]) ?? antwoord(k.result), artikel: artikelVan(k),
        door: beleidIds.has(law) ? 'beleid' : 'wet',
      });
    } else if (k.node_type === 'open_term_resolution') {
      const via = /implemented by (\w+) article ([\w:.]+)/.exec(k.message ?? '');
      if (!via) {
        const sleutel = `${law}#${k.name}`;
        voeg(sleutel, { tekst: zin(tekstVan[sleutel], k.name), antwoord: antwoord(k.result), artikel: artikelVan(k), door: !oordeelIds || oordeelIds.has(k.name) ? 'oordeel' : 'opgave' });
      }
    } else if (k.node_type === 'resolve' && opgave.has(k.name) && typeof k.result === 'boolean') {
      const sleutel = `${law}#${k.name}`;
      if (tekstVan[sleutel]) voeg(sleutel, { tekst: zin(tekstVan[sleutel], k.name), antwoord: antwoord(k.result), artikel: artikelVan(k), door: 'opgave' });
    }
  };
  loop(root);
  return regels;
}

/**
 * De afweging voor de brief, uit de trace van één uitvoering. `oordelen` zijn
 * de oordelen van de behandelaar (de andere open termen komen uit de aanvraag
 * of een register), `parameters` wat de aanvraag meegaf.
 */
export function afwegingUitTrace(root, wetten, { oordelen = {}, parameters = {} } = {}) {
  if (!root) return [];
  const tekstVan = beschrijvingen(wetten);
  const beleidIds = new Set(wetten.filter((w) => w.beleid).map((w) => w.id));
  return regelsVan(root, tekstVan, beleidIds, new Set(Object.keys(parameters)), new Set(), new Set(Object.keys(oordelen)));
}

/** Wie een uitkomst bepaalde, in de woorden van een brief van `org` (bijv. "de Belastingdienst"). */
export const doorTekst = (org) => ({
  wet: 'volgt uit de regel',
  beleid: `volgt uit het beleid van ${org}`,
  oordeel: `oordeel van ${org}`,
  opgave: 'uit uw aanvraag of een register',
});

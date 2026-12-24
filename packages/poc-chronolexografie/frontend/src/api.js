/**
 * Het spel van packages/poc-chronolexografie, als WASM in deze browser. Er is
 * geen server: de cel, de engine en de kroniek draaien hier, één spel per
 * tabblad, op de bestanden die de pagina meekrijgt (public/bundel.json, zie
 * scripts/copy-assets.js). Eerst kies je een casus (`kies`); elke andere stap
 * werkt op de gekozen casus. Elk antwoord is JSON, zoals de HTTP-API het gaf
 * toen de app nog een server had, en een weigering van de cel is een fout met
 * de melding van de cel.
 *
 * Naast de bundel krijgt de cel de bronnen die de pagina bij het laden
 * ophaalt (src/bronnen.js): een casus uit een bron draait alleen op die
 * bron. Een bron die er niet is, houdt de app niet tegen.
 *
 * Elk pad gaat langs `b()`: achter het poc-portaal staat de app onder
 * /chronolexografie/. De JS-lijm van wasm-bindgen komt via een blob-URL
 * binnen, omdat Vite geen imports uit public/ toestaat (zoals useEngine.js in
 * frontend-poc-terugbetaalregimes).
 */
import { haalBron, haalBronnen, leesBronLijst } from './bronnen.js';

const b = (pad) => import.meta.env.BASE_URL + String(pad).replace(/^\//, '');

async function tekst(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ${res.status} ${res.statusText}`);
  return res.text();
}

/**
 * De bestanden van de bundel, per pad in de repository: de uitlegpagina leest
 * er de YAML van haar panelen uit. De cel haalt dezelfde bundel op; de tweede
 * keer komt hij uit de cache van de browser.
 */
export const bestanden = async () => JSON.parse(await tekst(b('/bundel.json')));

let lijst = null;
let bronnen = null;

/**
 * The sources the build names, `{ naam, verborgen, engine }`, read once per tab: the
 * choice screen leaves out the cases of a hidden one (verborgen.js).
 */
export function bronLijst() {
  lijst ??= leesBronLijst(b('/bronnen.json'));
  return lijst;
}

const bronPad = (naam) => b(`/bron/${encodeURIComponent(naam)}`);

/** Fetch one source, such as one that runs on an engine release (release.js). */
export const haalEenBron = (naam) => haalBron(naam, bronPad(naam));

/**
 * The sources this app runs, so without those on an engine release
 * (release.js), fetched once per tab: the cell gets them when it loads, and
 * the sheet of an article reads its text from them for a case from a source.
 */
export function opgehaaldeBronnen() {
  bronnen ??= bronLijst().then((l) => haalBronnen(l.filter((x) => !x.engine), bronPad));
  return bronnen;
}

let laden = null;

/** Het spel van dit tabblad; de eerste keer laadt het de cel. */
function poc() {
  laden ??= (async () => {
    try {
      const lijm = await tekst(b('/wasm/pkg/regelrecht_poc_chronolexografie.js'));
      const url = URL.createObjectURL(new Blob([lijm], { type: 'application/javascript' }));
      const wasm = await import(/* @vite-ignore */ url);
      URL.revokeObjectURL(url);
      await wasm.default({ module_or_path: b('/wasm/pkg/regelrecht_poc_chronolexografie_bg.wasm') });
      const [bundel, opgehaald] = await Promise.all([
        tekst(b('/bundel.json')),
        opgehaaldeBronnen(),
      ]);
      return new wasm.Poc(bundel, JSON.stringify(opgehaald));
    } catch (e) {
      // A next step tries again, the sources included.
      laden = null;
      lijst = null;
      bronnen = null;
      throw new Error(`the cell did not load: ${e?.message ?? e}`);
    }
  })();
  return laden;
}

/**
 * Een stap van het spel; het antwoord is JSON. Een panic in de cel breekt de
 * WASM-instantie af (een `WebAssembly.RuntimeError`), en daarna weigert elke
 * stap: dat zegt de melding, en een herlaad gaat verder bij de laatste stap
 * die wel lukte (state.js bewaart het spel na elke stap).
 */
let gestopt = null;
async function roep(stap) {
  const p = await poc();
  if (gestopt) throw new Error(gestopt);
  try {
    return JSON.parse(stap(p));
  } catch (e) {
    if (e instanceof WebAssembly.RuntimeError) {
      gestopt = `the cell stopped: ${e.message}`;
      throw new Error(gestopt);
    }
    throw e;
  }
}

const json = (v) => JSON.stringify(v ?? {});

export const api = {
  casussen: () => roep((p) => p.casussen()),
  casus: () => roep((p) => p.casus()),
  kies: (casus) => roep((p) => p.kies(casus)),
  vormen: (datum) => roep((p) => p.vormen(datum)),
  kroniek: () => roep((p) => p.kroniek()),
  // What the sources give per field of the application before anything is
  // submitted (voorinvulling.js): `bronnen` per field
  // `<regelwerk>#<article>#<output>`. Nothing is recorded.
  voorinvullen: (bronnen, velden, datum) =>
    roep((p) => p.voorinvullen(json(bronnen), json(velden), datum)),
  // The generic step: the game names no step of a procedure. It submits an
  // application, takes a decision or records a fact; which, follows from the
  // article `reference` points to (`<regelwerk>#<article>`, or
  // `<regelwerk>#<article>#<fact>` for a fact). Without a reference it takes
  // the decision the record `refersTo` asks for. `fields` are the fields or
  // the findings. `cell` is the cell that records a fact (the case's own when
  // null); `refersTo` the record it is about (for a fact its id or its
  // kenmerk in the begin of the cell); `after` a later record after which the
  // decision is taken once more, such as the receipt of a judgment. awb.js
  // plays the steps of the Awb with it as the page shows them.
  record: (reference, fields, date, { cell = null, refersTo = null, after = null } = {}) =>
    roep((p) => p.record(reference ?? undefined, json(fields), date, json({ cell, refers_to: refersTo, after }))),
  // Wat beslissen op `op` zou geven met wat het bestuursorgaan over het
  // beslissende artikel zelf oordeelt (`oordeel`) en zonder nieuwe
  // bevindingen, en wat het opnieuw kan vinden.
  voorBeslissen: (op, oordeel, datum, na = null) =>
    roep((p) => p.voorBeslissen(op, json(oordeel), datum, na ?? undefined)),
  // Wat het besluit zou worden, op een kopie van de cel: er wordt niets
  // vastgelegd. Een weigering van de cel komt terug als `{ geweigerd }`.
  voorvertoning: (op, bevindingen, datum, na = null) =>
    roep((p) => p.voorvertoning(op, json(bevindingen), datum, na ?? undefined)),
  // De cel die besluit `besluit` nam, zendt er een afschrift van naar de cel
  // over wier besluit het gaat.
  toezenden: (besluit, datum) => roep((p) => p.toezenden(besluit, datum)),
  // Wat cel `cel` (of de eigen cel, bij null) op `datum` antwoordt voor
  // `bron` (`<regelwerk>#<artikel>#<uitvoer>`), met de parameters `invoer`,
  // zoals een formulier wordt voorgevuld: `{ bron, waarde, herkomst }`. Er
  // wordt niets vastgelegd.
  antwoord: (cel, bron, invoer, datum) => roep((p) => p.antwoord(cel ?? undefined, bron, json(invoer), datum)),
  // Log in through the login step of the case (inlogstap.js): the assertion
  // (`uitkomst: 'ingelogd'`) or why the service refused (`'geweigerd'`).
  // The page keeps who is logged in; the cell does not (sessie.js).
  inloggen: (gebruikersnaam, wachtwoord, datum, dienst = null) =>
    roep((p) => p.inloggen(gebruikersnaam, wachtwoord, datum, dienst ?? undefined)),
  // What follows from the submission `id`: the outputs of the article that
  // established it and of the hooks on it, such as the last day to decide.
  watVolgt: (id) => roep((p) => p.watVolgt(id)),
  logboek: () => roep((p) => p.logboek()),
  reset: () => roep((p) => p.reset()),
  // Het spel tot nu toe (de casus en de kroniek van elke cel), om een
  // herlaad te overleven, en terug.
  bewaren: () => roep((p) => p.bewaren()),
  herstellen: (bewaard) => roep((p) => p.herstellen(JSON.stringify(bewaard))),
};

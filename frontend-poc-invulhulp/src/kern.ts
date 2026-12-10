// The kern of the chronolexografie poc as WASM in this browser
// (packages/poc-chronolexografie/src/wasm.rs), on the one source the build
// gives the page with every case in it (public/bron.json,
// scripts/copy-assets.js). There is no server and nothing leaves the tab: the
// engine runs here, and an invulhulp records nothing.
//
// Every path goes through `b()`: behind the poc portal the app stands under
// /invulhulp/. The JS glue of wasm-bindgen comes in through a blob URL,
// because Vite allows no imports from public/ (as src/api.js of the
// chronolexografie poc does).
import type { Invulhulp, Uitkomst } from './invulhulp';
import type { Vormen } from 'regelrecht-frontend-regelhet/src/gedeeld/types';
import { metWetswaarden } from 'regelrecht-frontend-regelhet/src/gedeeld/vorm';

const b = (pad: string) => import.meta.env.BASE_URL + pad.replace(/^\//, '');

async function tekst(url: string): Promise<string> {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ${res.status} ${res.statusText}`);
  return res.text();
}

/** One invulhulp the user can choose: the case it belongs to, the forms of that case, and the invulhulp. */
export interface Keuze {
  casus: string;
  vormen: Vormen;
  hulp: Invulhulp;
}

/** What the screens ask the kern: every invulhulp of the source, and executing an article of a screen. */
export interface Kern {
  /** Every invulhulp of every case of the source, in the order of the cases and of their UI spec. */
  keuzes: Keuze[];
  /** What the article `artikel` gives with `velden` in the case `casus`, on its play date, per output. */
  invullen(casus: string, artikel: string, velden: Record<string, unknown>): Record<string, Uitkomst>;
}

/** The game of the WASM build, as far as this app calls it. */
interface Poc {
  casussen(): string;
  kies(casus: string): string;
  vormen(datum: string): string;
  invullen(artikel: string, velden: string, datum: string): string;
}

/**
 * Load the kern and gather the invulhulpen of every case of the source. The
 * kern plays one case at a time, so each case is chosen in turn, and again
 * before an article of it is executed; each answers on its own play date.
 */
export async function laadKern(): Promise<Kern> {
  const lijm = await tekst(b('/wasm/pkg/regelrecht_poc_chronolexografie.js'));
  const url = URL.createObjectURL(new Blob([lijm], { type: 'application/javascript' }));
  const wasm = await import(/* @vite-ignore */ url);
  URL.revokeObjectURL(url);
  await wasm.default({ module_or_path: b('/wasm/pkg/regelrecht_poc_chronolexografie_bg.wasm') });
  const poc: Poc = new wasm.Poc('{}', await tekst(b('/bron.json')));
  const lijst: { casussen: { id: string }[]; bronnen: { fout?: string; fouten?: string[] }[] } = JSON.parse(poc.casussen());
  if (!lijst.casussen.length) {
    const bron = lijst.bronnen[0];
    throw new Error(bron?.fout || bron?.fouten?.join('; ') || 'the source holds no case');
  }
  const datums: Record<string, string> = {};
  let gekozen = '';
  const kies = (id: string) => {
    if (gekozen === id) return;
    const casus = JSON.parse(poc.kies(id));
    datums[id] = casus.speeldatum ?? new Date().toISOString().slice(0, 10);
    gekozen = id;
  };
  const keuzes: Keuze[] = lijst.casussen.flatMap(({ id }) => {
    kies(id);
    const gelezen: Vormen & { invulhulpen: Invulhulp[] } = JSON.parse(poc.vormen(datums[id] ?? ''));
    // A text that names a value of a regelwerk shows that value (vorm.ts).
    const vormen = metWetswaarden(gelezen, gelezen.wetswaarden);
    return vormen.invulhulpen.map((hulp) => ({ casus: id, vormen, hulp }));
  });
  return {
    keuzes,
    invullen: (casus, artikel, velden) => {
      kies(casus);
      return JSON.parse(poc.invullen(artikel, JSON.stringify(velden), datums[casus] ?? ''));
    },
  };
}

// The kern of the chronolexografie poc as WASM in this browser
// (packages/poc-chronolexografie/src/wasm.rs), on the one source the build
// gives the page (public/bron.json, scripts/copy-assets.js). There is no
// server and nothing leaves the tab: the engine runs here, and an invulhulp
// records nothing.
//
// Every path goes through `b()`: behind the poc portal the app stands under
// /invulhulp/. The JS glue of wasm-bindgen comes in through a blob URL,
// because Vite allows no imports from public/ (as src/api.js of the
// chronolexografie poc does).
import type { Invulhulp, Uitkomst } from './invulhulp';
import type { Vormen } from 'regelrecht-frontend-regelhet/src/gedeeld/types';

const b = (pad: string) => import.meta.env.BASE_URL + pad.replace(/^\//, '');

async function tekst(url: string): Promise<string> {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ${res.status} ${res.statusText}`);
  return res.text();
}

/** What the screens ask the kern: the forms of the case, and executing an article of a screen. */
export interface Kern {
  /** The case's forms on its play date, with its invulhulpen (`invulhulpen`). */
  vormen(): Vormen & { invulhulpen: Invulhulp[] };
  /** What the article `artikel` gives with `velden`, per output. */
  invullen(artikel: string, velden: Record<string, unknown>): Record<string, Uitkomst>;
}

/** The game of the WASM build, as far as this app calls it. */
interface Poc {
  casussen(): string;
  kies(casus: string): string;
  vormen(datum: string): string;
  invullen(artikel: string, velden: string, datum: string): string;
}

/** Load the kern, choose the one case of the source, and answer on its play date. */
export async function laadKern(): Promise<Kern> {
  const lijm = await tekst(b('/wasm/pkg/regelrecht_poc_chronolexografie.js'));
  const url = URL.createObjectURL(new Blob([lijm], { type: 'application/javascript' }));
  const wasm = await import(/* @vite-ignore */ url);
  URL.revokeObjectURL(url);
  await wasm.default({ module_or_path: b('/wasm/pkg/regelrecht_poc_chronolexografie_bg.wasm') });
  const poc: Poc = new wasm.Poc('{}', await tekst(b('/bron.json')));
  const lijst: { casussen: { id: string }[]; bronnen: { fout?: string; fouten?: string[] }[] } = JSON.parse(poc.casussen());
  const id = lijst.casussen[0]?.id;
  if (!id) {
    const bron = lijst.bronnen[0];
    throw new Error(bron?.fout || bron?.fouten?.join('; ') || 'the source holds no case');
  }
  const casus = JSON.parse(poc.kies(id));
  const datum: string = casus.speeldatum ?? new Date().toISOString().slice(0, 10);
  return {
    vormen: () => JSON.parse(poc.vormen(datum)),
    invullen: (artikel, velden) => JSON.parse(poc.invullen(artikel, JSON.stringify(velden), datum)),
  };
}

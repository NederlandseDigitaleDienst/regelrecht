// Where an editor shows an article, as the UI spec says per regelwerk
// (`law_links`, `ui_spec::Wetlink` in the PoC): an address with `{law}` and
// `{article}`, and the surfaces that link. A screen loads the forms of the
// process (`GET /api/formulier`), which carry them, and says which side it is
// on (`zetWetlinks`, from useBackoffice.ts and useBurger.ts); from then on
// `keten.ts` `artikelLink` gives the address of an article on that side. A
// regelwerk the UI spec does not name gets no link, nor does one without an
// article; nor does any article before a screen has loaded the forms.
import { shallowRef } from 'vue';
import type { Wetlink } from './types';

/** A side of the process, as the server names its surfaces (`REGELHET_SURFACE`). */
export type Oppervlak = 'backoffice' | 'burger';

const stand = shallowRef<{ links: Wetlink[]; oppervlak?: Oppervlak }>({ links: [] });

/** The links of the UI spec (`Vormen.wetlinks`), for the screens of side `oppervlak`. */
export function zetWetlinks(links: Wetlink[] | null | undefined, oppervlak: Oppervlak): void {
  stand.value = { links: links ?? [], oppervlak };
}

/**
 * `s` as one part of a path, as an editor's router writes a parameter
 * (vue-router `encodeParam`): a colon and a letter stay (`4:13`, `5h`), a
 * space, `#`, `?` and `/` are encoded (`A 1` → `A%201`), so the router reads
 * back the same article.
 */
export function padDeel(s: string): string {
  return encodeURI(s)
    .replace(/%7C/g, '|')
    .replace(/%5B/g, '[')
    .replace(/%5D/g, ']')
    .replace(/#/g, '%23')
    .replace(/\?/g, '%3F')
    .replace(/\//g, '%2F');
}

/** The address `sjabloon` with the regelwerk `wet` and the article `artikel` in it, each as one part of a path. */
export const adresVan = (sjabloon: string, wet: string, artikel: string): string =>
  sjabloon.replace(/\{law\}/g, padDeel(wet)).replace(/\{article\}/g, padDeel(artikel));

/**
 * Where an editor shows article `artikel` of `wet` for the side the screen is
 * on, or undefined: a regelwerk without a link, a link that does not show on
 * this side (without `surfaces` only the back office), or no article.
 */
export function wetlink(wet: string, artikel: string | undefined): string | undefined {
  const { links, oppervlak } = stand.value;
  if (!artikel || !oppervlak) return undefined;
  const link = links.find((l) => l.law === wet && (l.surfaces ?? ['backoffice']).includes(oppervlak));
  return link ? adresVan(link.url, wet, artikel) : undefined;
}

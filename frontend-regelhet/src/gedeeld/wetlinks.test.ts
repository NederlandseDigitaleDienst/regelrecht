// Where an editor shows an article (`law_links` of the UI spec): the address
// as the UI spec gives it, with the regelwerk and the article in it as the
// editor's router writes and reads a parameter, on the sides it names.
import { createMemoryHistory, createRouter } from 'vue-router';
import { afterEach, describe, expect, it } from 'vitest';
import { defineComponent } from 'vue';
import { artikelLink, artikelNaam, heeftVerwijzing, verwijzingen } from './keten';
import { adresVan, padDeel, wetlink, zetWetlinks } from './wetlinks';

const EDITOR = 'https://editor.example';

afterEach(() => zetWetlinks([], 'backoffice'));

describe('padDeel', () => {
  it('keeps a colon and a letter, and encodes what would break a path', () => {
    expect(padDeel('4:13')).toBe('4:13');
    expect(padDeel('5h')).toBe('5h');
    expect(padDeel('A 1')).toBe('A%201');
    expect(padDeel('1/2')).toBe('1%2F2');
    expect(padDeel('1#2?3')).toBe('1%232%3F3');
    expect(padDeel('100%')).toBe('100%25');
  });
});

describe('the address of an article', () => {
  // The editor's own routes for a law and an article (frontend/src/router.ts):
  // the public corpus and a law within a traject.
  const leeg = defineComponent({ render: () => null });
  const editor = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/corpus-juris/:lawId/:articleNumber?', name: 'corpus-juris', component: leeg },
      { path: '/trajecten/:trajectRef([a-z0-9-]+-[0-9a-f]{8})/corpus/:lawId/:articleNumber?', name: 'library-traject', component: leeg },
    ],
  });
  const pad = (url: string) => url.slice(EDITOR.length);

  it.each(['4:13', '5h', 'A 1', '12'])('reads back article %s as the editor itself links it', (artikel) => {
    const juris = adresVan(`${EDITOR}/corpus-juris/{law}/{article}`, 'wet_x', artikel);
    const eigen = editor.resolve({ name: 'corpus-juris', params: { lawId: 'wet_x', articleNumber: artikel } });
    expect(pad(juris)).toBe(eigen.path);
    expect(editor.resolve(pad(juris)).params).toEqual({ lawId: 'wet_x', articleNumber: artikel });

    const traject = adresVan(`${EDITOR}/trajecten/voorbeeld-0123abcd/corpus/{law}/{article}`, 'wet_x', artikel);
    const gelezen = editor.resolve(pad(traject));
    expect(gelezen.name).toBe('library-traject');
    expect(gelezen.params).toEqual({ trajectRef: 'voorbeeld-0123abcd', lawId: 'wet_x', articleNumber: artikel });
  });
});

describe('wetlink', () => {
  const links = [
    { law: 'wet_x', url: `${EDITOR}/wetten/{law}/{article}` },
    { law: 'wet_y', url: `${EDITOR}/y/{article}`, surfaces: ['burger' as const] },
  ];

  it('links an article of a regelwerk the UI spec names, on the back office without more', () => {
    zetWetlinks(links, 'backoffice');
    expect(wetlink('wet_x', '4:13')).toBe(`${EDITOR}/wetten/wet_x/4:13`);
    expect(artikelLink('wet_x#5h')).toBe(`${EDITOR}/wetten/wet_x/5h`);
    // A rule or a fact of the article links to the article.
    expect(artikelLink('wet_x#7#uitkomst')).toBe(`${EDITOR}/wetten/wet_x/7`);
  });

  it('gives no link to a regelwerk without one, to a regelwerk alone, or before the forms are loaded', () => {
    expect(artikelLink('wet_x#1')).toBeUndefined();
    zetWetlinks(links, 'backoffice');
    expect(artikelLink('wet_z#1')).toBeUndefined();
    expect(artikelLink('wet_x')).toBeUndefined();
  });

  it('links on the side of the applicant only where the UI spec says so', () => {
    zetWetlinks(links, 'burger');
    expect(artikelLink('wet_x#1')).toBeUndefined();
    expect(artikelLink('wet_y#1')).toBe(`${EDITOR}/y/1`);
    zetWetlinks(links, 'backoffice');
    expect(artikelLink('wet_y#1')).toBeUndefined();
  });
});

describe('verwijzingen', () => {
  it('makes each named article with a link a piece of its own, and leaves the words around it', () => {
    zetWetlinks([{ law: 'wet_x', url: `${EDITOR}/{law}/{article}` }], 'backoffice');
    const kort = artikelNaam('wet_x#4:1');
    const lang = artikelNaam('wet_x#4:13');
    const ander = artikelNaam('wet_z#2');
    expect(verwijzingen(`ingevuld door ${lang}, met ${kort}; zie ${ander}`)).toEqual([
      'ingevuld door ',
      { naam: lang, link: `${EDITOR}/wet_x/4:13` },
      ', met ',
      { naam: kort, link: `${EDITOR}/wet_x/4:1` },
      `; zie ${ander}`,
    ]);
    expect(heeftVerwijzing(`Volgens ${lang}.`)).toBe(true);
    expect(heeftVerwijzing(`Volgens ${ander}.`)).toBe(false);
  });

  it('finds a name only as a whole', () => {
    zetWetlinks([{ law: 'wet_x', url: `${EDITOR}/{law}/{article}` }], 'backoffice');
    const naam = artikelNaam('wet_x#5');
    expect(verwijzingen(`${naam}h`)).toEqual([`${naam}h`]);
    expect(verwijzingen(`${naam}0`)).toEqual([`${naam}0`]);
    expect(verwijzingen(`(${naam})`)).toEqual(['(', { naam, link: `${EDITOR}/wet_x/5` }, ')']);
  });

  it('leaves a text whole without links', () => {
    const naam = artikelNaam('wet_x#9');
    expect(verwijzingen(`Volgens ${naam}.`)).toEqual([`Volgens ${naam}.`]);
  });
});

describe('web addresses in a text', () => {
  it('makes an https address a link of its own, shown in full, without the mark that ends the sentence', () => {
    zetWetlinks([], 'backoffice');
    const adres = 'https://www.verkiezingsuitslagen.nl/verkiezingen/detail/GR20260318/746355';
    expect(verwijzingen(`KvK-nummer bewezen (bron: ${adres}).`, true)).toEqual([
      'KvK-nummer bewezen (bron: ',
      { naam: adres, link: adres },
      ').',
    ]);
    expect(verwijzingen(`zie ${adres}.`, true)).toEqual(['zie ', { naam: adres, link: adres }, '.']);
    expect(heeftVerwijzing(`zie ${adres}`, true)).toBe(true);
    // Without `webadressen`, as for what an applicant typed: text.
    expect(verwijzingen(`zie ${adres}.`)).toEqual([`zie ${adres}.`]);
    expect(heeftVerwijzing(`zie ${adres}`)).toBe(false);
  });

  it('leaves an address that is not https, and a text without one, as text', () => {
    zetWetlinks([], 'backoffice');
    expect(verwijzingen('zie http://voorbeeld.nl of javascript:alert(1)', true)).toEqual(['zie http://voorbeeld.nl of javascript:alert(1)']);
    expect(heeftVerwijzing('zonder adres')).toBe(false);
    expect(verwijzingen('')).toEqual(['']);
  });

  it('still finds a named article beside an address', () => {
    zetWetlinks([{ law: 'wet_x', url: `${EDITOR}/{law}/{article}` }], 'backoffice');
    const naam = artikelNaam('wet_x#7');
    expect(verwijzingen(`${naam}, bron https://voorbeeld.nl/a`, true)).toEqual([
      { naam, link: `${EDITOR}/wet_x/7` },
      ', bron ',
      { naam: 'https://voorbeeld.nl/a', link: 'https://voorbeeld.nl/a' },
    ]);
  });
});

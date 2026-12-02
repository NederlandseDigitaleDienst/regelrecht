// A table from the chronicle, on a case of its own: a municipality counts the
// parking places per district that an applicant asks about, and a survey
// office recorded the counts. The nldd-* elements are not defined in this
// test, so it reads the attributes Vue sets on them.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import { alsRijen, gezochteRijen, kolombreedtes, kolommen, kolomTeksten } from './tabel';
import TabelUitKroniek from './TabelUitKroniek.vue';
import type { Tabel, Tabelrij } from './types';

const tabel: Tabel = {
  naam: 'T1',
  element: 'plaatsen_per_wijk',
  rol: 'behandelaar',
  veld: 'plaatsen',
  kolommen: [
    { name: 'wijk', label: 'Wijk' },
    { name: 'aantal', label: 'Aantal' },
  ],
  herkomst: [{ fact: 'telling#3#telling_ontvangen', match: ['wijk'] }],
  label: 'Plaatsen per wijk',
};

const rijen: Tabelrij[] = [
  {
    waarden: { wijk: 'Noord', aantal: 3 },
    herkomst: [
      { cel: 'gemeente', wat: 'regeling#2', stuk: 'a1', op: '2026-03-06' },
      { cel: 'bureau', wat: 'telling#3#telling_ontvangen', stuk: 't2', op: '2026-02-02' },
    ],
  },
  { waarden: { wijk: 'Zuid', aantal: 2 }, herkomst: [{ cel: 'gemeente', wat: 'regeling#2', stuk: 'a1', op: '2026-03-06' }], zonder_herkomst: ['telling#3#telling_ontvangen'] },
];

const namen: Record<string, string> = { gemeente: 'Gemeente Wilgendaal', bureau: 'Telbureau' };

function teken(props: Record<string, unknown> = {}) {
  return mount(TabelUitKroniek, { props: { tabel, rijen, celNaam: (c: string) => namen[c] ?? c, ...props } });
}

describe('TabelUitKroniek', () => {
  it('shows a column per key the UI spec names, with its label, and a column for where a row comes from', () => {
    const w = teken();
    const kop = w.find('nldd-table-row[slot="header"]').findAll('nldd-text-cell').map((c) => c.attributes('text'));
    expect(kop).toEqual(['Wijk', 'Aantal', 'Herkomst']);
    expect(w.find('nldd-title').attributes('text')).toBe('Plaatsen per wijk');
  });

  it('puts per row the values and a tag per record it comes from: the cell, what it records and the day', () => {
    const w = teken();
    const [, noord, zuid] = w.findAll('nldd-table-row');
    expect(noord!.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Noord', '3']);
    const tags = noord!.findAll('nldd-tag').map((t) => t.attributes('text'));
    expect(tags).toEqual(['Gemeente Wilgendaal', 'Telbureau']);
    expect(noord!.findAll('nldd-tag')[1]!.attributes('accessible-label')).toBe('Telbureau · telling ontvangen · 2 februari 2026');
    // A row that no record of the named fact matched says so, rather than leaving the source out.
    expect(zuid!.findAll('nldd-tag').map((t) => t.attributes('text'))).toEqual(['Gemeente Wilgendaal', 'Geen telling ontvangen']);
  });

  it('says in a quiet line that a table has no rows, without the technical reason', () => {
    const w = teken({ rijen: [], leeg: 'de indiening houdt niets onder plaatsen' });
    expect(w.find('nldd-table').exists()).toBe(false);
    expect(w.find('nldd-inline-dialog').exists()).toBe(false);
    expect(w.text()).toContain('Nog niets vastgelegd.');
    expect(w.text()).not.toContain('plaatsen');
  });

  it('shows a list of records in a cell a line per record, not as JSON', () => {
    const r = alsRijen([{ wijk: 'Oost', regels: [{ omschrijving: 'A', aantal: 2 }, { omschrijving: 'B', aantal: 1, opmerking: null }] }])!;
    const w = teken({ tabel: { naam: 'x', kolommen: [] }, rijen: r });
    const [, rij] = w.findAll('nldd-table-row');
    // Without labels the values alone: never a key by its name in the law.
    expect(rij!.findAll('nldd-text').map((t) => t.text())).toEqual(['A · 2', 'B · 1']);
    expect(w.text()).not.toContain('{');
    expect(w.text()).not.toContain('omschrijving');
    // With the labels the column gives the keys of an item, in their order.
    const metLabels = teken({
      tabel: { naam: 'x', kolommen: [{ name: 'wijk' }, { name: 'regels', label: 'Regels', columns: [{ name: 'aantal', label: 'Aantal' }, { name: 'omschrijving', label: 'Regel' }] }] },
      rijen: r,
    });
    expect(metLabels.findAll('nldd-table-row')[1]!.findAll('nldd-text').map((t) => t.text())).toEqual(['Aantal: 2 · Regel: A', 'Aantal: 1 · Regel: B']);
  });

  it('shows a row per item where the server made them (each), the record in its first row', () => {
    const tabel = { naam: 'T', feit: 'register_x#3#uitslag_vastgesteld', elk: 'lijsten', kolommen: [{ name: 'orgaan', label: 'Orgaan' }, { name: 'aanduiding', label: 'Lijst' }, { name: 'aantal', label: 'Aantal' }] };
    const bron = { cel: 'bureau', wat: 'register_x#3#uitslag_vastgesteld', stuk: 'u1', op: '2026-01-02' };
    const w = teken({
      tabel,
      rijen: [
        { waarden: { orgaan: 'Raad', aanduiding: 'Noord', aantal: 2 }, herkomst: [bron] },
        { waarden: { orgaan: null, aanduiding: 'Zuid', aantal: 3 }, herkomst: [], vervolg: true },
      ],
    });
    const rijen = w.findAll('nldd-table-row');
    expect(rijen[0]!.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Orgaan', 'Lijst', 'Aantal', 'Herkomst']);
    expect(rijen[2]!.attributes('data-vervolg')).toBe('true');
    expect(rijen[2]!.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['', 'Zuid', '3']);
    expect(rijen[2]!.findAll('nldd-tag')).toHaveLength(0);
  });

  it('never gets wider than its place: columns that do not break a word, and room for where a row comes from', () => {
    // Every column of values has `min-content` as the minimum of its track: its longest word, whatever
    // the cell's own `min-width` is. Not `fit-content()`, whose minimum is `auto` and follows the
    // `min-width: 0` of a cell of the design system, so a narrow table broke every word letter by letter.
    const kort = ['Wijk', 'Oost'];
    const lang = ['Geregistreerde aanduiding', 'Een aanduiding die langer is dan een regel van een kolom breed mag zijn'];
    expect(kolombreedtes([kort, lang], true)).toBe('minmax(min-content, 8ch) minmax(min-content, 36ch) minmax(16rem, 1fr)');
    expect(kolombreedtes([['Statutaire naam', 'Voorbeeld']], false)).toBe('minmax(min-content, 17ch)');
    // Spread over the width, a column still never gets narrower than its longest word.
    expect(kolombreedtes([kort, lang], false, true)).toBe('minmax(min-content, 1fr) minmax(min-content, 1fr)');
    for (const sporen of [kolombreedtes([kort, lang], true), kolombreedtes([kort], false), kolombreedtes([kort, lang], false, true)]) {
      expect(sporen).not.toMatch(/fit-content|minmax\(0|auto/);
      for (const spoor of sporen.split(/ (?=minmax)/)) expect(spoor).toMatch(/^minmax\((min-content|16rem), /);
    }
    // The heading counts as what a column says, and so does every line of a cell.
    expect(kolomTeksten([{ name: 'wijk', label: 'Wijk van de stad' }], [{ waarden: { wijk: 'Oost' } }])).toEqual([['Wijk van de stad', 'Oost']]);
    const w = teken({ tabel: { naam: 'x', kolommen: [] }, rijen: alsRijen([{ wijk: 'Oost' }])! });
    expect(w.find('nldd-table').attributes('style')).toContain('max-width: 100%');
  });

  it('titles a table without a label after the fact its rows come from, or its element in words', () => {
    expect(teken({ tabel: { naam: 'E1.f', element: 'tabel_van_tellingen', feit: 'telling#3#telling_ontvangen', kolommen: [] } }).find('nldd-title').attributes('text')).toBe('Telling ontvangen');
    expect(teken({ tabel: { naam: 'E1', element: 'tabel_van_tellingen', kolommen: [] } }).find('nldd-title').attributes('text')).toBe('Tabel van tellingen');
  });

  it('shows a list of rows a form holds read-only, without sources, with every key as a column', () => {
    const r = alsRijen([{ wijk: 'Oost', aantal: 4 }])!;
    expect(alsRijen('tekst')).toBeUndefined();
    expect(alsRijen([])).toBeUndefined();
    expect(kolommen({ naam: 'x', kolommen: [] }, r).map((k) => k.name)).toEqual(['wijk', 'aantal']);
    const w = teken({ tabel: { naam: 'x', kolommen: [], label: 'Plaatsen' }, rijen: r });
    expect(w.find('nldd-table-row[slot="header"]').findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Wijk', 'Aantal']);
    expect(w.findAll('nldd-tag')).toHaveLength(0);
  });

  it('shows under a looked-up value the cell, the fact and the day of the record it comes from, with a link where the screen gives one', () => {
    const lookup = { fact: 'register#2#persoon_geregistreerd', match: { nummer: 'persoon' }, value: 'naam' };
    const t: Tabel = { naam: 'T2', feit: 'regeling#4#koppeling_vastgelegd', kolommen: [{ name: 'persoon', label: 'Persoon' }, { name: 'naam', label: 'Naam', lookup }] };
    const bron = { cel: 'bureau', wat: lookup.fact, stuk: 'p1', op: '2026-02-02' };
    const r: Tabelrij[] = [
      { waarden: { persoon: 'P-1', naam: 'Anna Voorbeeld' }, herkomst: [], opgezocht: { naam: bron } },
      { waarden: { persoon: 'P-9', naam: null }, herkomst: [] },
    ];
    const w = teken({ tabel: t, rijen: r });
    const [, eerste, tweede] = w.findAll('nldd-table-row');
    // The column itself is plain; the looked-up one names its record.
    expect(eerste!.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['P-1']);
    const cel = eerste!.find('[data-opgezocht]');
    expect(cel.text()).toContain('Anna Voorbeeld');
    expect(cel.text()).toContain('Uit Telbureau, persoon geregistreerd, 2 februari 2026');
    expect(cel.attributes('data-stuk')).toBe('p1');
    expect(cel.find('a').exists()).toBe(false);
    // Where it comes from is one line, cut off where the cell ends and in full on hover, in a cell of the table.
    expect(cel.element.parentElement!.tagName.toLowerCase()).toBe('nldd-cell');
    expect(cel.find('.opgezocht-herkomst').attributes('title')).toBe('Uit Telbureau, persoon geregistreerd, 2 februari 2026');
    expect(cel.findAll('.opgezocht-herkomst p')).toHaveLength(1);
    // No record matched: the cell is empty and names none.
    expect(tweede!.find('[data-opgezocht]').text().trim()).toBe('');
    // A screen that can open the record links the line to it.
    const metLink = teken({ tabel: t, rijen: r, stukLink: (b: { stuk: string }) => `/kroniek?stuk=${b.stuk}` });
    expect(metLink.find('[data-opgezocht] a').attributes('href')).toBe('/kroniek?stuk=p1');
    expect(metLink.find('[data-opgezocht] a').text()).toBe('Uit Telbureau, persoon geregistreerd, 2 februari 2026');
  });

  it('searches the rows on every word, in what the cells say, without case or accents', () => {
    const kols = [{ name: 'wijk' }, { name: 'lijsten', columns: [{ name: 'aanduiding', label: 'Lijst' }] }];
    const r = [
      { waarden: { wijk: 'Noord', lijsten: [{ aanduiding: 'Één' }] } },
      { waarden: { wijk: 'Zuid', lijsten: [{ aanduiding: 'Twee' }] } },
    ];
    expect(gezochteRijen(r, kols, '')).toHaveLength(2);
    expect(gezochteRijen(r, kols, 'een NOORD')).toEqual([r[0]]);
    expect(gezochteRijen(r, kols, 'noord twee')).toEqual([]);
    // What a screen shows beside the cells counts too.
    expect(gezochteRijen(r, kols, 'maart', (x) => (x === r[1] ? ['2 maart 2026'] : []))).toEqual([r[1]]);
  });
});

describe('a column that links its value', () => {
  const t: Tabel = {
    naam: 'T3',
    feit: 'regeling#4#koppeling_voorgesteld',
    kolommen: [{ name: 'lijst', label: 'Lijst', link: { url: 'bron_url', title: 'bron_omschrijving' } }, { name: 'bron', link: true }],
  };
  it('shows the value as a link to the address of the row, in a new tab, and as text without one', () => {
    const naar = { url: 'https://voorbeeld.example/besluit-1', title: 'Besluit van 1 maart' };
    const w = teken({
      tabel: t,
      rijen: [
        { waarden: { lijst: 'Lijst A', bron: 'https://voorbeeld.example/bron' }, herkomst: [], links: { lijst: naar } },
        { waarden: { lijst: 'Lijst B', bron: 'geen adres' }, herkomst: [] },
        { waarden: { lijst: 'Lijst C', bron: '' }, herkomst: [], links: { lijst: { url: 'ftp://voorbeeld.example/x' } } },
      ],
    });
    const links = w.findAll('a[data-kolomlink]');
    expect(links).toHaveLength(1);
    expect(links[0]!.text()).toBe('Lijst A');
    expect(links[0]!.attributes()).toMatchObject({ href: naar.url, target: '_blank', rel: 'noopener noreferrer', title: 'Besluit van 1 maart' });
    // Without a web address for the row the value is text, as before.
    const [, , tweede, derde] = w.findAll('nldd-table-row');
    expect(tweede!.find('nldd-text-cell').attributes('text')).toBe('Lijst B');
    expect(derde!.find('nldd-text-cell').attributes('text')).toBe('Lijst C');
    // `link: true` still links a web address the column itself holds, with the address as its text.
    expect(w.find('a[href="https://voorbeeld.example/bron"]').text()).toContain('voorbeeld.example/bron');
  });
});

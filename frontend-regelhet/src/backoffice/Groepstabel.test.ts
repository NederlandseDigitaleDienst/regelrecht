// The table of the executor's data per group of rows: one table whose rows
// all have the same cells, the columns of the group filled once per group,
// the fixed order of groups and rows, and "Toon meer" above a number of
// groups. A test cannot measure a layout, so it holds the table to the
// structure that makes its columns line up: one `<table>`, no cell that spans
// rows or columns, every cell bounded by its own wrapper. The names are made up.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import celBron from '../gedeeld/OpgezochtCel.vue?raw';
import type { Gegevensrij, Gegevenstabel, Tabelgroep } from '../gedeeld/types';
import { groepeer, groepKolommen } from './groepen';
import Groepstabel from './Groepstabel.vue';
import bron from './Groepstabel.vue?raw';
import statusBron from './RijStatus.vue?raw';

const VOORSTEL = 'regeling_x#4#koppeling_voorgesteld';
const KOPPELING = 'regeling_x#4#koppeling_vastgelegd';
const REGISTER = 'register_x#2#lid_ingeschreven';
const LANG = 'Vereniging-voor-de-bevordering-van-uitzonderlijk-lange-samengestelde-woorden-zonder-spaties';
const kolommen = [
  { name: 'lid', label: 'Lidnummer' },
  { name: 'naam', label: 'Naam', lookup: { fact: REGISTER, match: { lidnummer: 'lid' }, value: 'naam' } },
  { name: 'lijst', label: 'Lijst' },
  { name: 'gebied', label: 'Gebied' },
  { name: 'grond', label: 'Grond' },
];
/** A row; `open` makes it a proposal nobody confirmed. */
const rij = (lid: string, lijst: string, open: boolean, extra: Partial<Gegevensrij> = {}): Gegevensrij => ({
  waarden: { lid, naam: lid === 'L-3' ? null : `Naam van ${lid}`, lijst, gebied: 'Noord', grond: 'Besluit van 1 maart' },
  velden: open ? {} : { lid, lijst, gebied: 'Noord' },
  stuk: `v-${lid}-${lijst}`,
  op: '2026-03-01',
  eerder: 0,
  bevestigd: open ? null : { stuk: `k-${lid}-${lijst}`, op: '2026-03-02', door: 'gb-1' },
  ...(open ? { te_bevestigen: { velden: { lid, lijst, gebied: 'Noord' } } } : {}),
  ...(lid === 'L-3' ? {} : { opgezocht: { naam: { cel: 'registerhouder', wat: REGISTER, stuk: `p-${lid}`, op: '2026-02-01' } } }),
  ...extra,
});
const groep: Tabelgroep = { by: ['lid'], columns: ['lid', 'naam'], first: { lid: 'L-4' } };
const tabel = (rijen: Gegevensrij[], beheer: Partial<Gegevenstabel['beheer']> = {}): Gegevenstabel => ({
  beheer: {
    tabel: 'KOPPELINGEN',
    feit: KOPPELING,
    sleutels: ['lijst', 'gebied'],
    toevoegen: false,
    wijzigen: false,
    grondslag: [],
    bevestigen: { voorstel: VOORSTEL, velden: { lid: 'lid', lijst: 'lijst', gebied: 'gebied' }, knop: 'Match' },
    ...beheer,
  },
  tabel: { naam: 'KOPPELINGEN', feit: VOORSTEL, label: 'Koppelingen', kolommen, groep },
  rijen,
});
// In the order of the server: L-1 is confirmed, L-2 has a row to confirm
// after a confirmed one, L-3 has no name in the register, L-4 comes first.
const RIJEN = [
  rij('L-1', 'A', false),
  rij('L-2', 'A', false),
  rij('L-2', 'B', true, { waarden: { lid: 'L-2', naam: 'Naam van L-2', lijst: 'B', gebied: 'Noord', grond: LANG } }),
  rij('L-3', 'C', true, { waarden: { lid: 'L-3', naam: null, lijst: 'C', gebied: null, grond: '' } }),
  rij('L-4', 'D', false),
  rij('L-1', 'E', false),
];
function toon(rijen = RIJEN, g: Tabelgroep = groep, beheer: Partial<Gegevenstabel['beheer']> = {}) {
  const t = tabel(rijen, beheer);
  return mount(Groepstabel, {
    props: {
      tabel: t,
      groep: g,
      kolommen,
      rijen,
      titel: 'Koppelingen',
      celNaam: (c: string) => (c === 'registerhouder' ? 'Registerhouder Voorbeeld' : c),
      stukLink: () => undefined,
      eigenLink: (stuk: string) => `/backoffice/kroniek/vereniging?stuk=${stuk}`,
    },
  });
}
type W = ReturnType<typeof toon>;
const cellen = (rij: ReturnType<W['find']>) => rij.findAll('th, td');
const lijsten = (w: W) => w.findAll('tbody tr').map((r) => cellen(r)[2]!.text());

describe('the order of groups and rows', () => {
  it('puts the first group on top, then the groups with something to confirm, then the rest, each in the order of the server', () => {
    const groepen = groepeer(RIJEN, groep);
    expect(groepen.map((g) => JSON.parse(g.sleutel)[0])).toEqual(['L-4', 'L-2', 'L-3', 'L-1']);
    // Within a group: what is to confirm first, then what is kept, in the order of the server.
    expect(groepen[1]!.rijen.map((r) => r.waarden.lijst)).toEqual(['B', 'A']);
    expect(groepen[3]!.rijen.map((r) => r.waarden.lijst)).toEqual(['A', 'E']);
    // Without a first group and without proposals the order is the server's.
    const kaal = RIJEN.map((r) => ({ ...r, te_bevestigen: undefined }));
    expect(groepeer(kaal, { by: ['lid'] }).map((g) => JSON.parse(g.sleutel)[0])).toEqual(['L-1', 'L-2', 'L-3', 'L-4']);
  });

  it('splits the columns in those of the group and those of a row, and groups on its fields without more', () => {
    expect(groepKolommen(kolommen, groep).groep.map((k) => k.name)).toEqual(['lid', 'naam']);
    expect(groepKolommen(kolommen, groep).regel.map((k) => k.name)).toEqual(['lijst', 'gebied', 'grond']);
    expect(groepKolommen(kolommen, { by: ['lid'] }).groep.map((k) => k.name)).toEqual(['lid']);
  });
});

describe('the table per group', () => {
  it('is one table in which the heading and every row have the same cells, and no cell spans rows or columns', () => {
    const w = toon();
    expect(w.findAll('table')).toHaveLength(1);
    const kop = w.findAll('thead tr');
    expect(kop).toHaveLength(1);
    const koppen = cellen(kop[0]!).map((c) => c.text());
    // The columns of the group first, then those of a row, and one column for how the row stands and its button.
    expect(koppen).toEqual(['Lidnummer', 'Naam', 'Lijst', 'Gebied', 'Grond', 'Stand']);
    const rijen = w.findAll('tbody tr');
    expect(rijen).toHaveLength(RIJEN.length);
    for (const r of rijen) expect(cellen(r)).toHaveLength(koppen.length);
    // A long name, an empty cell, a looked-up cell and the button all stay one cell of their column.
    expect(w.findAll('[colspan], [rowspan]')).toHaveLength(0);
    expect(w.find('nldd-table').exists()).toBe(false);
    // The same column holds the same thing on every row: the third is the list.
    expect(lijsten(w)).toEqual(['D', 'B', 'A', 'C', 'A', 'E']);
  });

  it('shows the columns of a group once, on the first row of the group, and leaves them empty under it', () => {
    const w = toon();
    const groepen = w.findAll('tbody[data-groep]');
    expect(groepen).toHaveLength(4);
    const l2 = groepen[1]!.findAll('tr');
    expect(l2).toHaveLength(2);
    const eerste = cellen(l2[0]!);
    expect(eerste[0]!.element.tagName).toBe('TH');
    expect(eerste[0]!.attributes('scope')).toBe('rowgroup');
    expect(eerste[0]!.text()).toBe('L-2');
    expect(eerste[1]!.text()).toContain('Naam van L-2');
    const tweede = cellen(l2[1]!);
    expect(tweede[0]!.text()).toBe('');
    expect(tweede[1]!.text()).toBe('');
    expect(tweede[0]!.classes()).toContain('vervolg');
    // The cells of a row are filled on every row.
    expect(tweede[2]!.text()).toBe('A');
    // The whole table names each group once.
    expect(w.findAll('th[scope="rowgroup"]').filter((c) => c.text() === 'L-2')).toHaveLength(1);
  });

  it('bounds every value in its own cell: long text wraps there, and where a value comes from is one line', () => {
    const w = toon();
    // Every value stands in the wrapper that sets its measure, also an empty one.
    for (const r of w.findAll('tbody tr')) {
      for (const c of cellen(r).slice(0, 5)) {
        if (!c.classes().includes('vervolg')) expect(c.find('.cel').exists()).toBe(true);
      }
    }
    const lang = w.findAll('tbody tr')[1]!;
    expect(cellen(lang)[4]!.find('.cel').text()).toBe(LANG);
    // The rules that keep a column from being pushed about, as the component writes them.
    const stijl = bron.slice(bron.indexOf('<style'));
    expect(stijl).toMatch(/\.groepstabel\s*\{[^}]*overflow-x:\s*auto/);
    expect(stijl).toMatch(/\.cel\s*\{[^}]*max-width:\s*20rem[^}]*overflow-wrap:\s*break-word/);
    // Nothing that breaks a word letter by letter, and no layout per row.
    expect(stijl).not.toMatch(/break-all|overflow-wrap:\s*anywhere|display:\s*(grid|flex)/);
    // A looked-up value: where it comes from on one line, in full on hover; none without a record.
    const opgezocht = w.findAll('[data-opgezocht]');
    expect(opgezocht).toHaveLength(4);
    const regel = opgezocht[0]!.find('.opgezocht-herkomst');
    expect(regel.attributes('title')).toBe('Uit Registerhouder Voorbeeld, lid ingeschreven, 1 februari 2026');
    expect(regel.text()).toBe('Uit Registerhouder Voorbeeld, lid ingeschreven, 1 februari 2026');
    const zonder = w.findAll('tbody[data-groep]')[2]!.find('[data-opgezocht]');
    expect(zonder.find('.opgezocht-herkomst').exists()).toBe(false);
    expect(celBron.slice(celBron.indexOf('<style'))).toMatch(/\.opgezocht-herkomst\s*\{[^}]*width:\s*0;[^}]*min-width:\s*100%/);
  });

  it('gives a row exactly the one thing to do the UI spec turns on, and says how it stands', async () => {
    const w = toon();
    const rijen = w.findAll('tbody tr');
    // A proposal: the button of the UI spec.
    expect(rijen[1]!.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Match']);
    await rijen[1]!.find('nldd-button').trigger('click');
    expect(w.emitted('bevestig')![0]).toEqual([RIJEN[2]]);
    // A confirmed row: who and when, linked to the record; nothing to do without `change`.
    expect(rijen[0]!.findAll('nldd-button')).toHaveLength(0);
    expect(rijen[0]!.find('[data-status]').findAll('p').map((p) => p.text())).toEqual(['Bevestigd op 2 maart 2026', 'door gb-1']);
    expect(rijen[0]!.find('[data-status] a').attributes('href')).toBe('/backoffice/kroniek/vereniging?stuk=k-L-4-D');
    // Neither a field to type in nor a button to add or remove a line.
    expect(w.findAll('input, select, textarea, nldd-text-field, nldd-dropdown')).toHaveLength(0);

    const metWijzigen = toon(RIJEN, groep, { wijzigen: true });
    const eerste = metWijzigen.findAll('tbody tr')[0]!;
    expect(eerste.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Wijzigen']);
    await eerste.find('nldd-button').trigger('click');
    expect(metWijzigen.emitted('wijzig')![0]).toEqual([RIJEN[4]]);
  });

  it('keeps the column with the button in view while the rest scrolls under it', () => {
    const w = toon();
    // One last column holds the button of a proposal, or how a confirmed row stands.
    const rijen = w.findAll('tbody tr');
    for (const r of [w.find('thead tr'), ...rijen]) expect(cellen(r).at(-1)!.classes()).toContain('vast');
    expect(rijen[1]!.find('td.vast nldd-button').attributes('text')).toBe('Match');
    expect(rijen[1]!.find('td.vast [data-status]').exists()).toBe(false);
    expect(rijen[0]!.find('td.vast [data-status]').exists()).toBe(true);
    // Sticky at the right edge, opaque and set apart, in the heading as in the rows.
    const stijl = bron.slice(bron.indexOf('<style'));
    expect(stijl).toMatch(/\.vast\s*\{[^}]*position:\s*sticky;[^}]*right:\s*0;[^}]*background:[^}]*border-inline-start:/);
    expect(stijl).toMatch(/border-collapse:\s*separate/);
  });

  it('gives the column of the status a width of its own, so its words never break letter by letter', () => {
    // The earlier tests held only the columns of values to their wrapper (`.cel`); this column took its width
    // from what it holds (`max-content`), which is nothing for the words of the design system in it.
    const w = toon();
    const stijl = bron.slice(bron.indexOf('<style'));
    const regel = /\.stand\s*\{([^}]*)\}/.exec(stijl)?.[1] ?? '';
    const rem = (eigenschap: string) => Number(new RegExp(`(?:^|[\\s;])${eigenschap}:\\s*([\\d.]+)rem`).exec(regel)?.[1] ?? 0);
    // Wide enough for "Bevestigd op 31 december 2028" on one line.
    expect(rem('min-width')).toBeGreaterThanOrEqual(11);
    expect(rem('width')).toBe(rem('min-width'));
    expect(regel).not.toMatch(/max-content|min-content|fit-content|1%/);
    // Nothing in the table breaks a word between letters.
    for (const css of [stijl, statusBron.slice(statusBron.indexOf('<style'))]) {
      expect(css).not.toMatch(/overflow-wrap:\s*anywhere|word-break:\s*break|line-break:\s*anywhere/);
    }
    // Every row holds its status or its button in that block, in the last cell.
    for (const r of w.findAll('tbody tr')) expect(cellen(r).at(-1)!.find('.stand').exists()).toBe(true);
    // Who confirmed stands on a line of its own, cut off where the column ends and in full on hover.
    const door = w.findAll('tbody tr')[0]!.find('[data-status] p.onder');
    expect(door.text()).toBe('door gb-1');
    expect(door.attributes('title')).toBe('door gb-1');
    expect(statusBron).toMatch(/\.onder\s*\{[^}]*overflow:\s*hidden;[^}]*text-overflow:\s*ellipsis;[^}]*white-space:\s*nowrap/);
  });

  it('links the value of a column to the address another field of the row holds, also in the group and for a looked-up value', () => {
    // The list links to its document, and so does the looked-up name in the group; the address is no column.
    const naar = { url: 'https://voorbeeld.example/besluit-1', title: 'Besluit van 1 maart' };
    const kols = kolommen.map((k) => (k.name === 'lijst' || k.name === 'naam' ? { ...k, link: { url: 'bron_url', title: 'bron_omschrijving' } } : k));
    const rijen = [
      rij('L-1', 'A', false, { links: { lijst: naar, naam: naar } }),
      rij('L-2', 'B', true, { links: { lijst: { url: 'javascript:alert(1)' } } }),
      rij('L-2', 'C', true),
    ];
    const w = mount(Groepstabel, {
      props: { tabel: tabel(rijen), groep, kolommen: kols, rijen, titel: 'Koppelingen', celNaam: (c: string) => c, stukLink: () => undefined, eigenLink: () => undefined },
    });
    const links = w.findAll('a[data-kolomlink]');
    expect(links.map((a) => a.text())).toEqual(['Naam van L-1', 'A']);
    for (const a of links) {
      expect(a.attributes('href')).toBe(naar.url);
      expect(a.attributes('target')).toBe('_blank');
      expect(a.attributes('rel')).toBe('noopener noreferrer');
      expect(a.attributes('title')).toBe('Besluit van 1 maart');
    }
    // No address for the row, or one that is no web address: plain text, as any value.
    const tekst = w.findAll('tbody tr').map((r) => cellen(r)[2]!);
    expect(tekst.map((c) => c.text())).toEqual(['B', 'C', 'A']);
    expect(tekst[0]!.find('a').exists()).toBe(false);
    expect(tekst[1]!.find('a').exists()).toBe(false);
    expect(w.html()).not.toContain('javascript:');
    // A column without the key links nothing, whatever the row carries.
    expect(toon([rij('L-1', 'A', false, { links: { lijst: naar } })]).find('a[data-kolomlink]').exists()).toBe(false);
  });

  it('shows a number of groups and as many more on request', async () => {
    const w = toon(RIJEN, { ...groep, page: 2 });
    const groepen = () => w.findAll('tbody[data-groep]');
    expect(groepen()).toHaveLength(2);
    expect(w.find('[data-groepen-getoond]').text()).toBe('2 van 4 groepen');
    const meer = () => w.find('nldd-button[text^="Toon"]');
    expect(meer().attributes('text')).toBe('Toon 2 meer');
    await meer().trigger('click');
    expect(groepen()).toHaveLength(4);
    expect(meer().exists()).toBe(false);
    // A group is never cut in two: all its rows come with it.
    expect(w.findAll('tbody tr')).toHaveLength(RIJEN.length);
    // Other rows, such as after a search, start at the first page again.
    await w.setProps({ rijen: RIJEN.slice(0, 5) });
    expect(groepen()).toHaveLength(2);
    // Without `page` fifty groups show, so a short table has no button.
    expect(toon().find('[data-groepen-getoond]').exists()).toBe(false);
  });
});

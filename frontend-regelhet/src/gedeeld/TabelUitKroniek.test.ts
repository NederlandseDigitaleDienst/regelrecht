// A table from the chronicle, on a case of its own: a municipality counts the
// parking places per district that an applicant asks about, and a survey
// office recorded the counts. The nldd-* elements are not defined in this
// test, so it reads the attributes Vue sets on them.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import { alsRijen, kolombreedtes, kolommen } from './tabel';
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
    expect(kolombreedtes(2, true)).toBe('fit-content(20rem) fit-content(20rem) minmax(16rem, 1fr)');
    expect(kolombreedtes(1, false)).toBe('fit-content(20rem)');
    expect(kolombreedtes(1, false, true)).toBe('minmax(min-content, 1fr)');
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
});

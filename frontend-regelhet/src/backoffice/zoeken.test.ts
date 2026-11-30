import { describe, expect, it } from 'vitest';
import { filterQuery, filterVan, filtert, gefilterd, gefilterdeStukken, GEEN_FILTER, GEEN_KRONIEKFILTER, kroniekFilterVan, namenVan, statussenVan, stukKeuzes } from './zoeken';
import type { Vindbaar } from './zoeken';

const rijen: (Vindbaar & { sleutel: string })[] = [
  { sleutel: 'a', tekst: 'Vergunning · Vereniging Noord', regel: 'Ontvangen 13 oktober 2026', naam: 'Vereniging Noord', status: 'open' },
  { sleutel: 'b', tekst: 'Vergunning · Stichting Fryslân', regel: 'Ontvangen 14 oktober 2026 · Besloten 20 oktober 2026', naam: 'Stichting Fryslân', status: 'besloten' },
  { sleutel: 'c', tekst: 'Vergunning', regel: 'Ontvangen 15 oktober 2026 · Wacht op Adviseur Voorbeeld', status: 'wacht' },
  { sleutel: 'd', tekst: 'Vergunning · Vereniging Noord', regel: 'Ontvangen 16 oktober 2026', naam: 'Vereniging Noord', status: 'opnieuw' },
];
const sleutels = (rs: { sleutel: string }[]) => rs.map((r) => r.sleutel);

describe('the search and the filters of the work queue', () => {
  it('reads the filter from the address, and ignores a status it does not know', () => {
    expect(filterVan({})).toEqual(GEEN_FILTER);
    expect(filterVan({ zoek: 'noord', aanvrager: 'Vereniging Noord', status: 'besloten' })).toEqual({
      zoek: 'noord',
      aanvrager: 'Vereniging Noord',
      status: 'besloten',
    });
    expect(filterVan({ status: 'onbekend', zoek: ['twee', 'waarden'] })).toEqual({ ...GEEN_FILTER, zoek: 'twee' });
  });

  it('puts only what filters something in the address', () => {
    expect(filterQuery(GEEN_FILTER)).toEqual({});
    expect(filterQuery({ ...GEEN_FILTER, status: 'open' })).toEqual({ status: 'open' });
    expect(filtert(GEEN_FILTER)).toBe(false);
    expect(filtert({ ...GEEN_FILTER, zoek: 'x' })).toBe(true);
  });

  it('finds every word of the search in what a row says or its name, without regard to case or accents', () => {
    expect(sleutels(gefilterd(rijen, GEEN_FILTER))).toEqual(['a', 'b', 'c', 'd']);
    expect(sleutels(gefilterd(rijen, { ...GEEN_FILTER, zoek: 'fryslan' }))).toEqual(['b']);
    expect(sleutels(gefilterd(rijen, { ...GEEN_FILTER, zoek: 'noord  16' }))).toEqual(['d']);
    expect(sleutels(gefilterd(rijen, { ...GEEN_FILTER, zoek: 'adviseur' }))).toEqual(['c']);
  });

  it('filters on the applicant and on the status, together with the search', () => {
    expect(sleutels(gefilterd(rijen, { ...GEEN_FILTER, aanvrager: 'Vereniging Noord' }))).toEqual(['a', 'd']);
    expect(sleutels(gefilterd(rijen, { ...GEEN_FILTER, aanvrager: 'Vereniging Noord', status: 'opnieuw' }))).toEqual(['d']);
    expect(sleutels(gefilterd(rijen, { zoek: 'oktober', aanvrager: '', status: 'wacht' }))).toEqual(['c']);
  });

  it('offers each name once, alphabetically, and only the statuses the rows have', () => {
    expect(namenVan(rijen)).toEqual(['Stichting Fryslân', 'Vereniging Noord']);
    expect(statussenVan(rijen).map((s) => s.naam)).toEqual(['open', 'opnieuw', 'wacht', 'besloten']);
  });

  it('filters the records of a chronicle on their kind, their article and what they say and hold', () => {
    const stukken = [
      { id: 1, soort: 'Aanvraag', artikel: 'wet#1', teksten: ['wet artikel 1', '13 oktober 2026', 'Vereniging Noord'] },
      { id: 2, soort: 'Besluit op aanvraag', artikel: 'wet#1', teksten: ['wet artikel 1', '20 oktober 2026'] },
      { id: 3, soort: 'Ontvangen betaling', artikel: 'beleid#10', teksten: ['beleid artikel 10', '21 oktober 2026'] },
      { id: 4, soort: 'Ontvangen betaling', artikel: 'beleid#9', teksten: ['beleid artikel 9', '22 oktober 2026'] },
    ];
    const ids = (f: Partial<typeof GEEN_KRONIEKFILTER>) => gefilterdeStukken(stukken, { ...GEEN_KRONIEKFILTER, ...f }).map((s) => s.id);
    expect(kroniekFilterVan({ artikel: 'wet#1', soort: ['Aanvraag'] })).toEqual({ zoek: '', soort: 'Aanvraag', artikel: 'wet#1' });
    expect(ids({})).toEqual([1, 2, 3, 4]);
    expect(ids({ artikel: 'wet#1' })).toEqual([1, 2]);
    expect(ids({ soort: 'Ontvangen betaling', zoek: 'artikel 9' })).toEqual([4]);
    expect(ids({ zoek: 'noord' })).toEqual([1]);
    expect(ids({ zoek: 'besluit' })).toEqual([2]);
    const keuzes = stukKeuzes(stukken, (a) => a.replace('#', ' artikel '));
    expect(keuzes.soorten).toEqual(['Aanvraag', 'Besluit op aanvraag', 'Ontvangen betaling']);
    // Article 9 before 10, as a reader counts.
    expect(keuzes.artikelen.map((a) => a.waarde)).toEqual(['beleid#9', 'beleid#10', 'wet#1']);
    expect(filterQuery({ ...GEEN_KRONIEKFILTER, artikel: 'wet#1' })).toEqual({ artikel: 'wet#1' });
  });
});

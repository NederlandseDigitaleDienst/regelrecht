import { describe, expect, it } from 'vitest';
import { filterQuery, filterVan, filtert, gefilterd, GEEN_FILTER, namenVan, statussenVan } from './zoeken';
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
});

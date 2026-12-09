// What the confirmation after a submission says, from what the cell gives:
// who received what, the reference, and the rows of what happens now.
import { beforeEach, describe, expect, it } from 'vitest';
import { state } from './state.js';
import { ontvangenKop, ontvangenStappen, ontvangenTekst } from './ontvangen.js';

const casus = {
  cel: 'uitvoerder',
  cel_naam: 'Voorbeeldautoriteit',
  andere_cellen: [{ cel: 'rechtbank', cel_naam: 'Rechtbank Voorbeeld' }],
  indieningen: [
    { artikel: 'wet#1', cel_naam: 'Voorbeeldautoriteit' },
    { artikel: 'wet#9', cel_naam: 'Rechtbank Voorbeeld' },
  ],
};
const aanvraag = { id: '0000-1111-abcdef12', kind: 'AANVRAAG', basis: 'wet#1', recorded_on: '2026-01-10', recording_actor: 'uitvoerder' };

beforeEach(() => {
  state.casus = casus;
});

describe('the confirmation after a submission', () => {
  it('names who received what, with the reference and the day of submission', () => {
    expect(ontvangenKop(aanvraag)).toBe('Voorbeeldautoriteit heeft je aanvraag ontvangen');
    expect(ontvangenKop({ ...aanvraag, kind: 'BEROEP', recording_actor: 'rechtbank' })).toBe('Rechtbank Voorbeeld heeft je beroep ontvangen');
    expect(ontvangenTekst(aanvraag)).toBe('Je kenmerk is abcdef12. Je diende je aanvraag in op 10 januari 2026; dat is de dagtekening.');
  });

  it('lists the receipt, what others and the own cell still record for it, then the decision', () => {
    const vormen = {
      eigen: {
        waiting_for: [
          { fact: 'wet#5#advies_uitgebracht', record: aanvraag.id, authority: 'de adviesdienst', cell: null },
          { fact: 'wet#6#ander_feit', record: 'iets-anders', authority: 'x', cell: null },
        ],
        open_work: [{ feit: 'wet#7#onderzoek_gedaan', record: aanvraag.id }],
      },
    };
    expect(ontvangenStappen(aanvraag, casus, vormen, '2026-03-07')).toEqual([
      { tekst: 'Aanvraag ontvangen', toelichting: '10 januari 2026 · Voorbeeldautoriteit', gedaan: true },
      { tekst: 'Advies uitgebracht', toelichting: 'Aan zet: de adviesdienst', gedaan: false },
      { tekst: 'Onderzoek gedaan', toelichting: 'Aan zet: Voorbeeldautoriteit', gedaan: false },
      { tekst: 'Besluit op je aanvraag', toelichting: 'Aan zet: Voorbeeldautoriteit · Uiterlijk op 7 maart 2026', gedaan: false },
    ]);
  });

  it('names no last day for a value that is no date, and no decision for a submission nobody decides on', () => {
    expect(ontvangenStappen(aanvraag, casus, null, 42).at(-1).toelichting).toBe('Aan zet: Voorbeeldautoriteit');
    expect(ontvangenStappen({ ...aanvraag, basis: 'wet#onbekend' }, casus, null)).toHaveLength(1);
  });
});

import { describe, expect, it } from 'vitest';
import { ontbrekendeBevinding, weigeringInWoorden, weigeringUit } from './weigering';
import type { Weigering } from './weigering';

const woorden = { veld: (n: string) => n.replace(/_/g, ' '), rol: 'het college', artikel: (r: string) => `artikel ${r.split('#')[1]}` };
const w = (soort: Weigering['soort'], veld = 'laatste_verlofdag'): Weigering => ({ soort, veld, artikel: 'wet#13a', bericht: 'refused: …' });

describe('weigering', () => {
  it('says a refusal in words from its structure, naming the article of the law', () => {
    expect(weigeringInWoorden(w('ontbreekt_in_aanvraag'), woorden)).toBe(
      'De aanvraag mist "laatste verlofdag", en het besluit onder artikel 13a heeft dat nodig. Vul het aan in een nieuwe aanvraag.',
    );
    expect(weigeringInWoorden(w('niet_beoordeeld'), woorden)).toContain('Het college heeft "laatste verlofdag" nog niet beoordeeld');
  });

  it('reads the structure from a thrown error or an answer, and nothing from an English message alone', () => {
    const fout = new Error(`refused: the application lacks it\nweigering: ${JSON.stringify(w('past_niet'))}`);
    expect(weigeringUit(fout)?.soort).toBe('past_niet');
    expect(weigeringUit({ fout: 'refused', weigering: w('niet_gevraagd') })?.soort).toBe('niet_gevraagd');
    expect(weigeringUit("refused: the law does not ask 'x' in the AANVRAAG of wet#1")).toBeNull();
    expect(weigeringUit(JSON.stringify({ fout: 'refused', weigering: w('past_niet') }))?.soort).toBe('past_niet');
    expect(weigeringUit('{ not json')).toBeNull();
  });

  it('gives a general sentence for a kind it does not know yet', () => {
    expect(weigeringInWoorden({ ...w('past_niet'), soort: 'iets_nieuws' as Weigering['soort'] }, woorden)).toBe(
      'De cel weigert deze stap om "laatste verlofdag".',
    );
  });

  it('names the finding still to judge only for a term the authority has to judge', () => {
    expect(ontbrekendeBevinding(w('beleid_laat_over', 'loopbeperking'))).toBe('loopbeperking');
    expect(ontbrekendeBevinding(w('past_niet'))).toBeNull();
    expect(ontbrekendeBevinding(null)).toBeNull();
  });
});

describe('weigeringUit on a line that is no refusal', () => {
  it('reads nothing from JSON without a kind', () => {
    expect(weigeringUit(new Error('refused\nweigering: {}'))).toBeNull();
    expect(weigeringUit(new Error('refused\nweigering: 5'))).toBeNull();
  });
});

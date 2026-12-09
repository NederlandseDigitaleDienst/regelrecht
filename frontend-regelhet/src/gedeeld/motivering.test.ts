import { describe, expect, it } from 'vitest';
import { metMotivering, motivering, motiveringOntbreekt, uitkomsten } from './motivering';

const spec = {
  field: 'motivering',
  templates: { toekennen: 'Toegekend voor {jaar}.', afwijzen: 'Afgewezen.', buiten_behandeling: 'Niet behandeld: de aanvraag is niet aangevuld.' },
  required_on: ['afwijzen', 'buiten_behandeling'],
};

describe('uitkomsten', () => {
  it('names the outputs that are true before whether the decision grants, refuses or neither', () => {
    expect(uitkomsten({ verleend: true, bedrag: 3 }, true)).toEqual(['verleend', 'toekennen']);
    expect(uitkomsten({ buiten_behandeling: true, verleend: false }, false)).toEqual(['buiten_behandeling', 'afwijzen']);
    expect(uitkomsten(undefined, undefined)).toEqual(['besluit']);
  });
});

describe('motivering', () => {
  it('takes the text of the most specific outcome, filled with the values it names', () => {
    expect(motivering(spec, ['toekennen'], { jaar: 2028 })).toEqual({ veld: 'motivering', standaard: 'Toegekend voor 2028.', verplicht: false, label: 'Aanvullende motivering' });
    expect(motivering(spec, ['buiten_behandeling', 'afwijzen'], {})).toMatchObject({ standaard: 'Niet behandeld: de aanvraag is niet aangevuld.', verplicht: true });
  });

  it('leaves out a text whose value is unknown, and requires the decider where the UI spec says so, text or not', () => {
    expect(motivering(spec, ['toekennen'], {})).toMatchObject({ standaard: '', verplicht: false });
    expect(motivering({ field: 'motivering', required_on: ['afwijzen'] }, ['afwijzen'], {})).toMatchObject({ standaard: '', verplicht: true });
  });

  it('is nothing without a motivation in the UI spec', () => {
    expect(motivering(undefined, ['afwijzen'], {})).toBeNull();
    expect(motivering(null, ['afwijzen'], {})).toBeNull();
  });
});

describe('metMotivering', () => {
  const afwijzen = motivering(spec, ['afwijzen'], {});

  it('puts the standard text before what the decider adds', () => {
    expect(metMotivering({ motivering: 'De rekening is niet van de aanvrager.', x: true }, afwijzen)).toEqual({
      motivering: 'Afgewezen.\n\nDe rekening is niet van de aanvrager.',
      x: true,
    });
    expect(metMotivering({}, afwijzen)).toEqual({ motivering: 'Afgewezen.' });
  });

  it('leaves the findings as they are without a standard text', () => {
    const b = { motivering: 'Eigen woorden.' };
    expect(metMotivering(b, null)).toBe(b);
    expect(metMotivering(b, motivering({ field: 'motivering' }, ['afwijzen'], {}))).toBe(b);
  });

  it('says when the decider still owes a motivation the UI spec requires', () => {
    expect(motiveringOntbreekt({}, afwijzen)).toBe(true);
    expect(motiveringOntbreekt({ motivering: '  ' }, afwijzen)).toBe(true);
    expect(motiveringOntbreekt({ motivering: 'Omdat.' }, afwijzen)).toBe(false);
    expect(motiveringOntbreekt({}, motivering(spec, ['toekennen'], { jaar: 2028 }))).toBe(false);
    expect(motiveringOntbreekt({}, null)).toBe(false);
  });
});

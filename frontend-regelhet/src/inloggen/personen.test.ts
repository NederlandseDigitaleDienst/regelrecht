// How the login screen names an employee of the test login: a handler has a
// tag and a colour of its own, and its line says it does not decide.
import { describe, expect, it } from 'vitest';
import type { Persona } from './api';
import { personaKleur, personaRol, personaUitleg } from './personen';

const medewerker = (niveau: string): Persona =>
  ({ soort: 'medewerker', sub: `${niveau}-gemeente`, niveau, rollen: [`regelhet-${niveau}`], cel: 'gemeente', cel_naam: 'gemeente Voorbeeld' });

describe('an employee of the test login', () => {
  it('names a handler apart from a decider, in a colour of its own', () => {
    const behandelaar = medewerker('behandelaar');
    const beslisser = medewerker('beslisser');
    expect(personaRol(behandelaar)).toBe('Behandelaar');
    expect(personaKleur(behandelaar)).toBe('violet');
    expect(personaKleur(beslisser)).toBe('groen');
    expect(personaUitleg(behandelaar)).toContain('beslist niet');
    expect(personaUitleg(beslisser)).toContain('neemt de besluiten');
  });

  it('names a data manager in a colour of its own, as one who handles nothing', () => {
    const beheerder = medewerker('gegevensbeheerder');
    expect(personaRol(beheerder)).toBe('Gegevensbeheerder');
    expect(personaKleur(beheerder)).toBe('mintgroen');
    expect(personaUitleg(beheerder)).toContain('vaste gegevens');
    expect(personaUitleg(beheerder)).toContain('behandelt geen aanvragen');
  });
});

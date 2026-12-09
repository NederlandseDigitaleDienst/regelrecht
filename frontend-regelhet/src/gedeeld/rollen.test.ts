// The ladder of employees and the roles of a UI spec on it: a handler sees
// what handles an application, and only a decider what decides on it.
import { describe, expect, it } from 'vitest';
import { heeftNiveau, voorMedewerker } from './rollen';

describe('the ladder of employees', () => {
  it('holds the steps under each step, and nothing for an unknown one', () => {
    expect(heeftNiveau('behandelaar', 'lezer')).toBe(true);
    expect(heeftNiveau('behandelaar', 'behandelaar')).toBe(true);
    expect(heeftNiveau('behandelaar', 'beslisser')).toBe(false);
    expect(heeftNiveau('admin', 'beslisser')).toBe(true);
    expect(heeftNiveau('lezer', 'behandelaar')).toBe(false);
    expect(heeftNiveau(null, 'lezer')).toBe(false);
    expect(heeftNiveau('onbekend', 'lezer')).toBe(false);
  });

  it('shows a deciding element from the decider up and a handling one from the handler up', () => {
    expect(voorMedewerker('beslisser', 'behandelaar')).toBe(false);
    expect(voorMedewerker('beslisser', 'beslisser')).toBe(true);
    expect(voorMedewerker('behandelaar', 'lezer')).toBe(false);
    expect(voorMedewerker('behandelaar', 'behandelaar')).toBe(true);
    expect(voorMedewerker('behandelaar', 'admin')).toBe(true);
    // Any other role is for every employee, and a citizen's for none.
    expect(voorMedewerker('adviseur', 'lezer')).toBe(true);
    expect(voorMedewerker('aanvrager', 'admin')).toBe(false);
  });
});

// How a screen of the back office names a fact: the last part of
// `<regelwerk>#<article>#<fact>`, in words.
import { feitNaam, hoofdletter, leesbaar } from '@regelrecht/frontend-shared/chronolex/waarden';

export { feitNaam };

/**
 * The fact `feit` as a thing to record, the participle first: "Verzonden
 * bericht" for "Bericht verzonden". The name does not say whether a weak
 * participle takes an -e before its noun ("vastgestelde gegevens"), so it
 * stays as the name has it. An act of a kind (`GENEESKUNDIG_ONDERZOEK`) is a
 * thing already, and keeps its name.
 */
export function vastlegNaam(feit: string): string {
  const naam = feit.split('#').at(-1) ?? feit;
  if (naam === naam.toUpperCase()) return feitNaam(feit);
  const woorden = leesbaar(naam).split(' ');
  const deelwoord = woorden.pop();
  return woorden.length && deelwoord ? hoofdletter(`${deelwoord} ${woorden.join(' ')}`) : feitNaam(feit);
}

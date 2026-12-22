/**
 * What to call an entry of a regelwerk. Its `number` is the number of an
 * article (`2a`, `B2:9`) or the name of an annex (`Bijlage A`). The harvester
 * writes that name and has the same rule, `is_annex_number`.
 */
type EntryNumber = string | number | null | undefined;

/** Whether an entry is an annex: its number opens with the word `Bijlage`. */
export function isAnnexNumber(number: EntryNumber): boolean {
  return /^Bijlage(?!\p{L})/u.test(String(number ?? ''));
}

/** `Artikel 2a`, `Bijlage A` */
export function articleLabel(number: EntryNumber): string {
  return isAnnexNumber(number) ? String(number) : `Artikel ${number ?? ''}`;
}

/** Within a sentence: `artikel 2a`, `bijlage A` */
export function articleReference(number: EntryNumber): string {
  const label = articleLabel(number);
  return label.charAt(0).toLowerCase() + label.slice(1);
}

/** Where room is short: `Art. 2a`, `Bijlage A` */
export function articleShortLabel(number: EntryNumber): string {
  return isAnnexNumber(number) ? String(number) : `Art. ${number ?? ''}`;
}

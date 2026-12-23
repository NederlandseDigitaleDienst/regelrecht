/** A YYYY-MM-DD date in Dutch prose: "23 december 2026". */
export function longDate(date: string): string {
  return new Intl.DateTimeFormat('nl-NL', { dateStyle: 'long', timeZone: 'UTC' }).format(
    new Date(date),
  );
}

/** A law's calendar date (`YYYY-MM-DD`) as a reader sees it: "1 januari 2025". */
export function formatLawDate(value: unknown): string | null {
  if (!value || typeof value !== 'string' || value.startsWith('#')) return null;
  // Parse the calendar date by hand: new Date('YYYY-MM-DD') means UTC
  // midnight, and formatting that in a timezone behind UTC renders the day
  // before the legal date. Anchoring both the parse and the formatting to UTC
  // keeps the written date identical in every timezone.
  const match = /^([0-9]{4})-([0-9]{2})-([0-9]{2})$/.exec(value);
  if (!match) return value;
  const parsed = new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])));
  if (Number.isNaN(parsed.getTime())) return value;
  return parsed.toLocaleDateString('nl-NL', {
    day: 'numeric',
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  });
}

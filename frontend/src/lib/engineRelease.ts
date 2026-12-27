/**
 * Which engine runs a set of regelwerken: the one engines.txt lists for every
 * schema version in the set (RFC-063), as the poc portal chooses it.
 */

/** One line of engines.txt; `release` is null for the engine of this image. */
interface EngineRange {
  release: string | null;
  first: string;
  last: string;
}

const RANGES: readonly EngineRange[] = __ENGINES__.split('\n').flatMap((line) => {
  const [tag, first, last] = line.split(/\s+/);
  if (!tag || tag.startsWith('#') || !first || !last) return [];
  return [{ release: tag === 'image' ? null : tag, first, last }];
});

const MACHINE_READABLE = /^[ \t-]*machine_readable:(?![ \t]*(?:null|~)[ \t]*$)/m;
// Some files have the address on the next line, after `>-`.
const SCHEMA = /^(["']?\$schema["']?:\s*(?:>-\s+)?\S*\/)([^/\s]+)(?=\/schema\.json)/m;
const VERSION = /^v\d+\.\d+\.\d+$/;

/** Order of two versions, as a sort function. */
export function compareVersions(a: string, b: string): number {
  return a.localeCompare(b, 'en', { numeric: true });
}

/**
 * The schema versions of the executable regelwerken in `files`, oldest first.
 * A file with only text runs on any engine and does not count. Read by line: a
 * set is read again on every pause in typing.
 */
export function schemaVersionsOf(files: Iterable<string>): string[] {
  const versions = new Set<string>();
  for (const text of files) {
    if (MACHINE_READABLE.test(text)) versions.add(SCHEMA.exec(text)?.[2] ?? 'onbekend');
  }
  return [...versions].sort(compareVersions);
}

/**
 * The release that runs every version, or null for the engine of this image.
 *
 * A set that no engine in the list runs as a whole stays on the engine of the
 * image. That one still loads every older version, and corpus/regulation mixes
 * them until it is on v0.10.0. This ends when the engine refuses such a set.
 */
export function releaseFor(versions: readonly string[]): string | null {
  const runs = ({ first, last }: EngineRange) =>
    versions.every((v) => VERSION.test(v) && compareVersions(first, v) <= 0 && compareVersions(v, last) <= 0);
  return RANGES.find(runs)?.release ?? null;
}

/**
 * A file with only text, without its text: nothing an execution uses, but still
 * the version in force in its period. Null for an executable file.
 */
export function withoutText(lawId: string, text: string): string | null {
  if (MACHINE_READABLE.test(text)) return null;
  const dates = text.match(/^(valid_from|valid_to|publication_date):.*$/gm) ?? [];
  return [`$id: ${lawId}`, 'regulatory_layer: WET', ...dates, "url: ''", 'articles: []', ''].join('\n');
}

/** The day a version takes effect, or '' when the file names none. */
export function validFromOf(text: string): string {
  return /^valid_from:\s*["']?(\d{4}-\d{2}-\d{2})/m.exec(text)?.[1] ?? '';
}

/**
 * What a release is given to load. A release refuses every file on a schema
 * version it does not know, also one with only text, which the harvester writes
 * on the newest version. Such a file has nothing that version could change, so
 * the release reads it as the last version it knows.
 */
export function asReleaseReads(release: string, text: string): string {
  const last = RANGES.find((range) => range.release === release)?.last;
  if (!last || MACHINE_READABLE.test(text)) return text;
  return text.replace(SCHEMA, (_, before: string) => `${before}${last}`);
}

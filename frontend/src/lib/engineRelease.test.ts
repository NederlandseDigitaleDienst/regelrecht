import { describe, expect, it } from 'vitest';
import { asReleaseReads, releaseFor, schemaVersionsOf } from './engineRelease';

const RELEASE = 'engine-v0.3.0';

describe('releaseFor', () => {
  it.each([
    ['only versions the release runs', ['v0.2.0', 'v0.8.25'], RELEASE],
    ['only versions of the image', ['v0.10.0'], null],
    ['no executable regelwerk', [], null],
    // No engine in the list runs these; the image still loads them.
    ['a mix', ['v0.5.0', 'v0.10.0'], null],
    ['a version between the two engines', ['v0.5.0', 'v0.8.27'], null],
    ['an unknown version', ['onbekend'], null],
    ['a branch instead of a version', ['v0.5.0', 'latest'], null],
  ])('%s', (_, versions, release) => {
    expect(releaseFor(versions)).toBe(release);
  });
});

describe('schemaVersionsOf', () => {
  const file = (version: string, article: string) =>
    `$schema: https://example.test/schema/${version}/schema.json\n$id: wet_a\narticles:\n  - number: '1'\n${article}`;

  it('counts executable files only, oldest version first', () => {
    expect(schemaVersionsOf([
      file('v0.10.0', '    machine_readable:\n      execution: {}\n'),
      file('v0.9.0', '    text: machine_readable\n'),
      file('v0.7.0', '    machine_readable: null\n'),
      file('v0.8.2', '    machine_readable: {}\n'),
      'articles:\n  - machine_readable: {}\n',
    ])).toEqual(['onbekend', 'v0.8.2', 'v0.10.0']);
  });
});

it('reads and rewrites a $schema with the address on the next line', () => {
  const text = '$schema: >-\n  https://example.test/schema/v0.10.0/schema.json\n$id: wet_a\narticles:\n';
  expect(schemaVersionsOf([`${text}  - machine_readable: {}\n`])).toEqual(['v0.10.0']);
  expect(asReleaseReads(RELEASE, text)).toBe(text.replace('v0.10.0', 'v0.8.25'));
});

describe('asReleaseReads', () => {
  const text = '$schema: https://example.test/schema/v0.10.0/schema.json\narticles: []\n';

  it('gives a file with only text the last version of the release, and leaves an executable one', () => {
    expect(asReleaseReads(RELEASE, text)).toBe(text.replace('v0.10.0', 'v0.8.25'));
    const executable = `${text}  - machine_readable: {}\n`;
    expect(asReleaseReads(RELEASE, executable)).toBe(executable);
  });
});

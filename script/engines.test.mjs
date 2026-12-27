// The docs show the engine releases of engines.txt as a table. This test keeps
// the two equal. Node's built-in runner, no dependency.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

test('the docs table lists the engine releases of engines.txt', () => {
  const listed = [...read('engines.txt').matchAll(/^(engine-\S+)\s+(\S+)\s+(\S+)/gm)].map((m) => m.slice(1));
  const rows = [...read('docs/src/content/docs/operations/ci-cd.md').matchAll(/^\| `(engine-v[^`]+)` \| (\S+) \| (\S+) \|/gm)];
  assert.ok(listed.length > 0, 'engines.txt lists no release');
  assert.deepEqual(rows.map((m) => m.slice(1)), listed);
});

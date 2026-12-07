// The weekly Image Scan (.github/workflows/image-scan.yml) lists the images it
// scans by hand. That list fell behind deploy.yml once: the demo and the three
// poc images were built and deployed but never scanned, so a critical CVE in
// them raised no alert. This test holds the two lists together.
//
// Node's built-in runner, no dependency: it runs in the pre-commit lane, which
// has Node but no node_modules.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const root = fileURLToPath(new URL('../', import.meta.url));
const read = (path) => readFileSync(join(root, path), 'utf8');

/** Every image deploy.yml builds, from its `image-name:` lines. */
function deployedImages() {
  const names = [...read('.github/workflows/deploy.yml').matchAll(/^\s*image-name:\s*(\S+)\s*$/gm)]
    .map((match) => match[1]);
  assert.ok(names.length > 0, 'deploy.yml has no image-name lines; did the format change?');
  return new Set(names);
}

/** The images in the scan matrix: the list items under `image:`. */
function scannedImages() {
  const workflow = read('.github/workflows/image-scan.yml');
  const block = /^(\s*)image:\s*\n((?:\1\s+(?:-.*|#.*)?\n)+)/m.exec(workflow);
  assert.ok(block, 'image-scan.yml has no `image:` list in its matrix; did the format change?');
  return new Set(
    block[2]
      .split('\n')
      .map((line) => /^\s*-\s*(\S+)\s*$/.exec(line))
      .filter(Boolean)
      .map((match) => match[1]),
  );
}

test('the image scan covers every image deploy.yml builds', () => {
  const missing = [...deployedImages()].filter((name) => !scannedImages().has(name));
  assert.deepEqual(missing, [], `add these to the matrix in image-scan.yml: ${missing.join(', ')}`);
});

test('the image scan lists no image deploy.yml does not build', () => {
  const deployed = deployedImages();
  const extra = [...scannedImages()].filter((name) => !deployed.has(name));
  assert.deepEqual(extra, [], `not built by deploy.yml, so there is no :latest to scan: ${extra.join(', ')}`);
});

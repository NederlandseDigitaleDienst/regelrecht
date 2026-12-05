import { readdirSync, readFileSync, statSync } from 'fs';
import { join, relative } from 'path';
import { fileURLToPath } from 'url';
import * as yaml from 'js-yaml';

const repo = fileURLToPath(new URL('../../../../', import.meta.url));

/**
 * The files of the corpus of the poc, per path in the repository, as
 * scripts/copy-assets.js puts them in public/bundel.json: every file, except
 * what is under a directory `scenarios`.
 */
export function bundel() {
  const alle = {};
  const lees = (dir) => {
    for (const e of readdirSync(dir)) {
      const pad = join(dir, e);
      if (statSync(pad).isDirectory()) {
        if (e !== 'scenarios') lees(pad);
      } else {
        alle[relative(repo, pad).split('\\').join('/')] = readFileSync(pad, 'utf8');
      }
    }
  };
  // The directories the register lists, as scripts/copy-assets.js bundles
  // them: this crate's corpus and the laws and regulations of the State from the
  // regelrecht corpus (UIT_REGELRECHT).
  const register = yaml.load(readFileSync(join(repo, 'pocs/registry.yaml'), 'utf8'));
  for (const map of register.pocs.find((p) => p.slug === 'chronolexografie').corpus) {
    lees(join(repo, map));
  }
  return alle;
}

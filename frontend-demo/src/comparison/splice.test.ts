import { describe, expect, it } from 'vitest';
import { LAYER_CODE, LAYER_ORDER, LAYER_RUN } from '../../../docs/src/comparison/layer-sources';
import { splice } from './useComparisonRun';

// The slide of one language lets the presenter edit each passage it shows,
// and the run puts the edit back into the full files. A passage the splice
// cannot find runs the original code without a word, so every passage the
// slides show has to be found in a file its runtime gets.

const sources = {
  regelrecht: Object.values(LAYER_RUN.regelrecht.files),
  openfisca: Object.values(LAYER_RUN.openfisca.files),
  catala: LAYER_RUN.catala.steps.flatMap((p) => Object.values(p).filter((v): v is string => typeof v === 'string')),
};

describe('an edit on a comparison slide', () => {
  for (const step of LAYER_ORDER) {
    for (const lang of ['regelrecht', 'catala', 'openfisca'] as const) {
      for (const f of LAYER_CODE[step][lang].files) {
        it(`reaches the runtime: ${step}, ${lang}, ${f.file}`, () => {
          const edit = { from: f.code, to: `${f.code}\nEDITED` };
          const changed = sources[lang].filter((s) => splice(s, [edit]) !== s);
          expect(changed.length).toBeGreaterThan(0);
        });
      }
    }
  }
});

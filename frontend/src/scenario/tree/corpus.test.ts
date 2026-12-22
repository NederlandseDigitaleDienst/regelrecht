/**
 * The tree against the engine, on every scenario in the corpus: what a run
 * reads from the scenario has to be in the tree. Otherwise the view would say
 * that no provision asks for a value that was used.
 *
 * Needs the WASM engine (`just wasm-build`); without it the test is skipped.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import * as yaml from 'js-yaml';
import { expect, it } from 'vitest';
import type { EditorEngine } from '../../composables/useEngine';
import { parseFeature } from '../../gherkin/parser';
import { mapFeatureToForm } from '../../gherkin/formMapper';
import type { LawDocument } from '../../lib/lawFormat';
import type { TraceNode } from '../../lib/traceEdges';
import { engineInputs, initialValues } from '../inputs';
import { runScenario } from '../run';
import { factsOf, placeFacts, statedBy } from './facts';
import { buildProvisions, flatten } from './provisions';

const ROOT = path.resolve(import.meta.dirname, '../../../../corpus/regulation/nl');
const PKG = path.resolve(import.meta.dirname, '../../../public/wasm/pkg');
const files = readdirSync(ROOT, { recursive: true, encoding: 'utf8' }).map((f) => path.join(ROOT, f));
const read = (f: string) => readFileSync(f, 'utf8');

function usedNames(root: TraceNode | null | undefined): Set<string> {
  const used = new Set<string>();
  const walk = (n: TraceNode) => {
    if (n.node_type === 'resolve') used.add(`${n.resolve_type}|${n.name}`);
    (n.children ?? []).forEach(walk);
  };
  if (root) walk(root);
  return used;
}

it.skipIf(!existsSync(path.join(PKG, 'regelrecht_engine.js')))('holds every value a corpus scenario uses', async () => {
  const wasm = await import(/* @vite-ignore */ path.join(PKG, 'regelrecht_engine.js'));
  await wasm.default({ module_or_path: readFileSync(path.join(PKG, 'regelrecht_engine_bg.wasm')) });
  const engine = new wasm.WasmEngine() as EditorEngine;
  const laws = new Map<string, LawDocument[]>();
  for (const text of files.filter((f) => f.endsWith('.yaml')).map(read)) {
    const law = yaml.load(text) as LawDocument;
    if (!law.$id) continue;
    laws.set(law.$id, [...(laws.get(law.$id) ?? []), law]);
    engine.loadLaw(text);
  }

  const lost: string[] = [];
  let traced = 0;
  for (const f of files.filter((x) => x.endsWith('.feature'))) {
    const state = mapFeatureToForm(parseFeature(read(f)));
    initialValues(state).forEach((values, i) => {
      const inputs = engineInputs(state, i, null, path.basename(path.resolve(f, '../..')));
      if (!inputs?.outputName) return;
      const facts = factsOf(values);
      const { unasked } = placeFacts(flatten(buildProvisions(laws, {
        lawId: inputs.lawId, output: inputs.outputName, date: inputs.calculationDate,
        ...statedBy(facts),
      })), facts);
      const used = usedNames(runScenario(engine, inputs, []).result?.trace?.root);
      if (used.size > 0) traced += 1;
      for (const x of unasked) {
        if (used.has(`${x.source === null ? 'PARAMETER' : 'DATA_SOURCE'}|${x.field}`)) lost.push(`${path.basename(f)}, ${state.scenarios[i]?.name}: ${x.path}`);
      }
    });
  }
  expect(lost).toEqual([]);
  // The check says nothing when no run leaves a trace.
  expect(traced).toBeGreaterThan(100);
}, 60_000);

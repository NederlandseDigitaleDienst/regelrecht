/*
 * The sources of the layered comparison: one decision, built up from four
 * regulations, in four languages. The docs page (/concepts/other-languages)
 * and the slides in the demo (frontend-demo, tab "Vergelijking") both read
 * this module, so the code they show and the code they run is the same.
 *
 * Nothing here is a copy. The code is read from the files under layers/, the
 * same files the runtimes get, and the changes to an earlier file are computed
 * from the two versions of that file. An anchor that no longer matches throws,
 * so the build fails instead of showing a passage that drifted from its source.
 *
 * This module holds no prose. What a step means is said by whoever shows it:
 * ./layers.ts for the docs page, the demo's dictionaries for the slides.
 *
 * It is imported from outside docs/ (the demo), so it uses relative imports
 * only, no `~` alias, and nothing from Astro.
 */
import rrWet from './layers/regelrecht/wet_op_de_zorgtoeslag.yaml?raw';
import rrRegeling from './layers/regelrecht/regeling_standaardpremie.yaml?raw';
import rrAwb from './layers/regelrecht/algemene_wet_bestuursrecht.yaml?raw';
import rrVw from './layers/regelrecht/vreemdelingenwet_2000.yaml?raw';

import caWet from './layers/catala/wet_op_de_zorgtoeslag.catala_en?raw';
import caWetAwb from './layers/catala/wet_op_de_zorgtoeslag.with_awb.catala_en?raw';
import caRegeling from './layers/catala/regeling_standaardpremie.catala_en?raw';
import caAwb from './layers/catala/algemene_wet_bestuursrecht.catala_en?raw';
import caAwbVw from './layers/catala/algemene_wet_bestuursrecht.with_vreemdelingenwet.catala_en?raw';
import caVw from './layers/catala/vreemdelingenwet_2000.catala_en?raw';

import ofStelsel from './layers/openfisca/stelsel.py?raw';
import ofWet from './layers/openfisca/wet_op_de_zorgtoeslag.py?raw';
import ofRegeling from './layers/openfisca/regeling_standaardpremie.py?raw';
import ofAwb from './layers/openfisca/algemene_wet_bestuursrecht.py?raw';
import ofVw from './layers/openfisca/vreemdelingenwet_2000.py?raw';

import lrWet from './layers/legalruleml/wet_op_de_zorgtoeslag.lrml.xml?raw';
import lrRegeling from './layers/legalruleml/regeling_standaardpremie.lrml.xml?raw';
import lrAwb from './layers/legalruleml/algemene_wet_bestuursrecht.lrml.xml?raw';
import lrVw from './layers/legalruleml/vreemdelingenwet_2000.lrml.xml?raw';

/** The lines from the first that contains `from` to the first after it that contains `to`. */
function cut(source: string, from: string, to: string): string {
  const lines = source.split('\n');
  const a = lines.findIndex((l) => l.includes(from));
  const b = a < 0 ? -1 : lines.findIndex((l, i) => i >= a && l.includes(to));
  if (a < 0 || b < 0) throw new Error(`layers: no passage that starts at "${from}" and ends at "${to}"`);
  const passage = lines.slice(a, b + 1);
  const indent = Math.min(...passage.filter((l) => l.trim()).map((l) => l.length - l.trimStart().length));
  return passage.map((l) => l.slice(indent)).join('\n');
}

/**
 * The lines the later version of a file has and the earlier one lacks. The
 * later version only adds; anything else throws, because the page would then
 * show an edit as smaller than it is.
 */
function added(before: string, after: string): string[] {
  const old = before.split('\n');
  const out: string[] = [];
  let i = 0;
  for (const line of after.split('\n')) {
    if (i < old.length && line === old[i]) i += 1;
    else out.push(line);
  }
  if (i !== old.length) throw new Error('layers: the later version of a file does more than add lines');
  return out.filter((l) => l.trim());
}

const plus = (lines: string[]) => lines.map((l) => `+ ${l.trim()}`).join('\n');


/** A passage of a file: the lines that carry the relation the step is about. */
export type LayerFile = {
  file: string;
  grammar: string;
  code: string;
  /** The same passage with its middle left out, for a slide, where the whole does not fit. The page shows `code`. */
  brief?: string;
};

/** The languages that run. LegalRuleML is read, not executed. */
export type RunnableKey = 'regelrecht' | 'catala' | 'openfisca';

/** The three steps, each adding one regulation. */
export type LayerKey = 'open' | 'awb' | 'vw';
export const LAYER_ORDER: LayerKey[] = ['open', 'awb', 'vw'];

/** The code a step shows outside the files of the regulation it adds. */
export type OutsideCode = {
  /** Nothing, an edit to a file written in an earlier step, or a change in the code that calls the runtime. */
  kind: 'none' | 'edit' | 'caller';
  /** The lines that changed, or for `none` the lines written earlier that make a change unnecessary. */
  code?: string;
  grammar?: string;
  /** Lines of law code added to earlier files. */
  lines: number;
};

export type LayerCode = Record<RunnableKey, { files: LayerFile[]; outside: OutsideCode }> & {
  legalruleml: { files: LayerFile[] };
};

const yaml = (file: string, code: string): LayerFile => ({ file, grammar: 'yaml', code });
const catala = (file: string, code: string): LayerFile => ({ file, grammar: '', code });
const python = (file: string, code: string): LayerFile => ({ file, grammar: 'python', code });
const xml = (file: string, code: string): LayerFile => ({ file, grammar: 'xml', code });

/** The source from the first line that contains `anchor`, for a passage that only starts after it. */
function from(source: string, anchor: string): string {
  const at = source.indexOf(anchor);
  if (at < 0) throw new Error(`layers: nothing in the source contains "${anchor}"`);
  return source.slice(at);
}

/** Passages of one file with a marker where lines were left out. */
const elided = (marker: string, ...parts: string[]) => parts.join(`\n${marker}\n`);

const none: OutsideCode = { kind: 'none', lines: 0 };

const catalaWetEdit = added(caWet, caWetAwb);
const catalaAwbEdit = added(caAwb, caAwbVw);

/** Per step and language: the passages of the new regulation, and what changed outside its file. */
export const LAYER_CODE: Record<LayerKey, LayerCode> = {
  open: {
    regelrecht: {
      files: [
        yaml('wet_op_de_zorgtoeslag.yaml', cut(rrWet, 'open_terms:', 'legal_basis:')),
        {
          ...yaml('regeling_standaardpremie.yaml', cut(rrRegeling, 'implements:', 'value: 211200')),
          brief: elided('# …', cut(rrRegeling, 'implements:', 'open_term: standaardpremie'), cut(rrRegeling, 'actions:', 'value: 211200')),
        },
      ],
      outside: none,
    },
    catala: {
      files: [
        catala('wet_op_de_zorgtoeslag.catala_en', cut(caWet, 'declaration scope Zorgtoeslag', 'output hoogte_zorgtoeslag')),
        catala('regeling_standaardpremie.catala_en', cut(caRegeling, 'scope Zorgtoeslag:', 'equals $2,112')),
      ],
      outside: none,
    },
    openfisca: {
      files: [
        python('wet_op_de_zorgtoeslag.py', cut(ofWet, 'return (p.standaardpremie', 'return (p.standaardpremie')),
        python('regeling_standaardpremie.py', ofRegeling.slice(ofRegeling.indexOf('PARAMETERS')).trimEnd()),
      ],
      outside: none,
    },
    legalruleml: {
      files: [
        xml('wet_op_de_zorgtoeslag.lrml.xml', cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-art2">', '</lrml:ConstitutiveStatement>')),
        xml('regeling_standaardpremie.lrml.xml', cut(lrRegeling, '<lrml:FactualStatement', '</lrml:FactualStatement>')),
      ],
    },
  },
  awb: {
    regelrecht: {
      files: [yaml('algemene_wet_bestuursrecht.yaml', cut(rrAwb, 'hooks:', 'value: 6'))],
      outside: { kind: 'none', code: cut(rrWet, 'produces:', 'decision_type'), grammar: 'yaml', lines: 0 },
    },
    catala: {
      files: [catala('algemene_wet_bestuursrecht.catala_en', cut(caAwb, 'declaration enumeration', 'equals 6'))],
      outside: { kind: 'edit', code: plus(catalaWetEdit), grammar: '', lines: catalaWetEdit.length },
    },
    openfisca: {
      files: [python('algemene_wet_bestuursrecht.py', cut(ofAwb, 'class bezwaartermijn_weken', 'return full'))],
      outside: {
        kind: 'caller',
        code: '- ask = ["hoogte_zorgtoeslag"]\n+ ask = ["hoogte_zorgtoeslag", "bezwaartermijn_weken"]',
        grammar: 'python',
        lines: 0,
      },
    },
    legalruleml: {
      files: [
        xml('algemene_wet_bestuursrecht.lrml.xml', cut(lrAwb, '<lrml:ConstitutiveStatement', '</lrml:ConstitutiveStatement>')),
        xml('wet_op_de_zorgtoeslag.lrml.xml', cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-besluit">', '</lrml:ConstitutiveStatement>')),
      ],
    },
  },
  vw: {
    regelrecht: {
      files: [
        {
          ...yaml('vreemdelingenwet_2000.yaml', cut(rrVw, 'overrides:', 'value: 4')),
          brief: elided('# …', cut(rrVw, 'overrides:', 'output: termijn_weken'), cut(from(rrVw, 'overrides:'), 'actions:', 'value: 4')),
        },
      ],
      outside: none,
    },
    catala: {
      files: [catala('vreemdelingenwet_2000.catala_en', cut(caVw, 'scope Bezwaartermijn:', 'consequence equals 4'))],
      outside: { kind: 'edit', code: plus(catalaAwbEdit), grammar: '', lines: catalaAwbEdit.length },
    },
    openfisca: {
      files: [
        {
          ...python('vreemdelingenwet_2000.py', cut(ofVw, 'class bezwaartermijn_weken', 'self.update_variable')),
          brief: [
            cut(ofVw, 'class bezwaartermijn_weken', 'return where').replace(/^ +label = .*\n\n/m, '    # …\n'),
            cut(ofVw, 'class artikel_69', 'self.update_variable'),
          ].join('\n\n'),
        },
      ],
      outside: { kind: 'caller', code: '+ inputs = {"besluit_onder_vreemdelingenwet": True}', grammar: 'python', lines: 0 },
    },
    legalruleml: {
      files: [xml('vreemdelingenwet_2000.lrml.xml', cut(lrVw, '<lrml:ConstitutiveStatement key="vw-69">', '</lrml:OverrideStatement>'))],
    },
  },
};

/** Which of the four runs belong to a step. The first step shows two: the act alone, and with the regulation. */
export const LAYER_RUNS: Record<LayerKey, { index: number; label?: 'without' | 'with' }[]> = {
  open: [
    { index: 0, label: 'without' },
    { index: 1, label: 'with' },
  ],
  awb: [{ index: 2 }],
  vw: [{ index: 3 }],
};

/** Per language, what the three steps come to outside the files they add. */
export const LAYER_TOTALS = Object.fromEntries(
  (['regelrecht', 'catala', 'openfisca'] as RunnableKey[]).map((lang) => [
    lang,
    {
      lines: LAYER_ORDER.reduce((n, key) => n + LAYER_CODE[key][lang].outside.lines, 0),
      edits: LAYER_ORDER.filter((key) => LAYER_CODE[key][lang].outside.kind === 'edit').length,
      caller: LAYER_ORDER.filter((key) => LAYER_CODE[key][lang].outside.kind === 'caller').length,
    },
  ]),
) as Record<RunnableKey, { lines: number; edits: number; caller: number }>;

// ------------------------------------------------------------ what the page runs

const W = 'wet_op_de_zorgtoeslag';
const R = 'regeling_standaardpremie';
const A = 'algemene_wet_bestuursrecht';
const V = 'vreemdelingenwet_2000';

/*
 * Catala interprets one scope. The decision is a scope that calls the act's
 * scope for one person, the page's counterpart of the engine's execute() and
 * of OpenFisca's simulation; it is not counted as a regulation.
 */
const catalaCase = (scope: string, input: string) => `
\`\`\`catala
declaration scope Case:
  output besluit content ${scope}

scope Case:
  definition besluit equals output of ${scope}${input}
\`\`\`
`;
const ZORGTOESLAG = catalaCase('Zorgtoeslag', ' with { -- toetsingsinkomen: $32,000 }');
const VERBLIJF = catalaCase('Verblijfsvergunning', '');

export type Decision = 'zorgtoeslag' | 'verblijfsvergunning';

/** Everything the script needs to run the four steps in the three runtimes. */
export const LAYER_RUN = {
  /** Toetsingsinkomen of the person, in euro. */
  income: 32_000,
  /** Per step on the page, which of the four runs it shows, with the label that tells two runs apart. */
  display: LAYER_ORDER.map((key) => LAYER_RUNS[key]),
  regelrecht: {
    files: { [W]: rrWet, [R]: rrRegeling, [A]: rrAwb, [V]: rrVw },
    steps: [[W], [W, R], [W, R, A], [W, R, A, V]],
  },
  catala: {
    steps: [
      { zorgtoeslag: caWet + ZORGTOESLAG },
      { zorgtoeslag: caWet + caRegeling + ZORGTOESLAG },
      { zorgtoeslag: caAwb + caWetAwb + caRegeling + ZORGTOESLAG },
      {
        zorgtoeslag: caAwbVw + caWetAwb + caRegeling + caVw + ZORGTOESLAG,
        verblijfsvergunning: caAwbVw + caWetAwb + caRegeling + caVw + VERBLIJF,
      },
    ] as { zorgtoeslag: string; verblijfsvergunning?: string }[],
  },
  openfisca: {
    files: { stelsel: ofStelsel, [W]: ofWet, [R]: ofRegeling, [A]: ofAwb, [V]: ofVw },
    steps: [[W], [W, R], [W, R, A], [W, R, A, V]],
  },
};

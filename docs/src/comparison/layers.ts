/*
 * The layered comparison on /concepts/other-languages: one decision, built up
 * from four regulations, in four languages.
 *
 * Each step adds one regulation. Per language the page shows the lines that
 * regulation becomes, what had to change outside its file (an earlier file, or
 * the code that calls the runtime), and what the runtimes then answer. The
 * page runs four times: the act alone, and once more after each regulation.
 *
 * Nothing here is a copy. The code is read from the files under layers/, the
 * same files the page runs, and the changes to an earlier file are computed
 * from the two versions of that file. An anchor that no longer matches throws,
 * so the build fails instead of showing a passage that drifted from its source.
 *
 * Putting a file next to the others, or naming it in the list of files to
 * load, is not counted as a change in any language.
 */
import type { LanguageKey } from '~/comparison/rosetta';

import rrWet from '~/comparison/layers/regelrecht/wet_op_de_zorgtoeslag.yaml?raw';
import rrRegeling from '~/comparison/layers/regelrecht/regeling_standaardpremie.yaml?raw';
import rrAwb from '~/comparison/layers/regelrecht/algemene_wet_bestuursrecht.yaml?raw';
import rrVw from '~/comparison/layers/regelrecht/vreemdelingenwet_2000.yaml?raw';

import caWet from '~/comparison/layers/catala/wet_op_de_zorgtoeslag.catala_en?raw';
import caWetAwb from '~/comparison/layers/catala/wet_op_de_zorgtoeslag.with_awb.catala_en?raw';
import caRegeling from '~/comparison/layers/catala/regeling_standaardpremie.catala_en?raw';
import caAwb from '~/comparison/layers/catala/algemene_wet_bestuursrecht.catala_en?raw';
import caAwbVw from '~/comparison/layers/catala/algemene_wet_bestuursrecht.with_vreemdelingenwet.catala_en?raw';
import caVw from '~/comparison/layers/catala/vreemdelingenwet_2000.catala_en?raw';

import ofStelsel from '~/comparison/layers/openfisca/stelsel.py?raw';
import ofWet from '~/comparison/layers/openfisca/wet_op_de_zorgtoeslag.py?raw';
import ofRegeling from '~/comparison/layers/openfisca/regeling_standaardpremie.py?raw';
import ofAwb from '~/comparison/layers/openfisca/algemene_wet_bestuursrecht.py?raw';
import ofVw from '~/comparison/layers/openfisca/vreemdelingenwet_2000.py?raw';

import lrWet from '~/comparison/layers/legalruleml/wet_op_de_zorgtoeslag.lrml.xml?raw';
import lrRegeling from '~/comparison/layers/legalruleml/regeling_standaardpremie.lrml.xml?raw';
import lrAwb from '~/comparison/layers/legalruleml/algemene_wet_bestuursrecht.lrml.xml?raw';
import lrVw from '~/comparison/layers/legalruleml/vreemdelingenwet_2000.lrml.xml?raw';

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

/** What a step asks outside the files of the regulation it adds. */
export type Outside = {
  /** Nothing, an edit to a file written in an earlier step, or a change in the code that calls the runtime. */
  kind: 'none' | 'edit' | 'caller';
  /** The tag on the cell, and the same words in the summary table. */
  tag: string;
  says: string;
  /** The lines that changed, or for `none` the lines written earlier that make a change unnecessary. */
  code?: string;
  grammar?: string;
  /** Lines of law code added to earlier files. */
  lines: number;
};

/** A passage of a file: the lines that carry the relation the step is about. */
export type LayerFile = { file: string; grammar: string; code: string };

export type RunnableKey = Exclude<LanguageKey, 'legalruleml'>;

export type LayerCell = { lang: RunnableKey; files: LayerFile[]; outside: Outside };

export type LayerStep = {
  key: string;
  title: string;
  /** In the summary table: the regulation the step adds. */
  adds: string;
  intro: string;
  /** The statute's words, in our English translation; only the Dutch text is law. */
  quotes: { cite: string; url: string; law: string; english: string }[];
  cells: LayerCell[];
  /** LegalRuleML is not executed, so it stands under the step and not in a column. */
  legalruleml: { says: string; files: LayerFile[] };
  /** Which of the page's four runs belong to this step, with the words that tell two runs apart. */
  runs: { index: number; label?: string }[];
};

const none = (says: string, code?: string, grammar?: string): Outside => ({
  kind: 'none',
  tag: 'Nothing else changes',
  says,
  code,
  grammar,
  lines: 0,
});

const yaml = (file: string, code: string): LayerFile => ({ file, grammar: 'yaml', code });
const catala = (file: string, code: string): LayerFile => ({ file, grammar: '', code });
const python = (file: string, code: string): LayerFile => ({ file, grammar: 'python', code });
const xml = (file: string, code: string): LayerFile => ({ file, grammar: 'xml', code });

const catalaWetEdit = added(caWet, caWetAwb);
const catalaAwbEdit = added(caAwb, caAwbVw);

export const LAYER_STEPS: LayerStep[] = [
  {
    key: 'open',
    title: 'The act leaves an amount open, and the minister fills it in',
    adds: 'A ministerial regulation',
    intro:
      'The act computes the allowance from the standaardpremie, the standard premium, and tells the minister to set that amount each year. A separate regulation does. Without it there is nothing to compute with, and none of the three runtimes guesses. All three take the regulation as a new file and leave the act alone.',
    quotes: [
      {
        cite: 'Wet op de zorgtoeslag (Healthcare Allowance Act), article 4',
        url: 'https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel4',
        law: 'Onze Minister stelt uiterlijk 22 dagen voorafgaande aan het berekeningsjaar bij regeling de standaardpremie voor het berekeningsjaar vast […].',
        english:
          'No later than 22 days before the calculation year, Our Minister sets the standaardpremie for that year by regulation […].',
      },
      {
        cite: 'Regeling vaststelling standaardpremie 2025, article 1',
        url: 'https://wetten.overheid.nl/BWBR0050536/2025-01-01#Artikel1',
        law: 'De standaardpremie, bedoeld in artikel 4 van de Wet op de zorgtoeslag, bedraagt voor het berekeningsjaar 2025: € 2.112,–.',
        english:
          'The standaardpremie referred to in article 4 of the Wet op de zorgtoeslag is, for the calculation year 2025: € 2,112.',
      },
    ],
    cells: [
      {
        lang: 'regelrecht',
        files: [
          yaml('wet_op_de_zorgtoeslag.yaml', cut(rrWet, 'open_terms:', 'legal_basis:')),
          yaml('regeling_standaardpremie.yaml', cut(rrRegeling, 'implements:', 'value: 211200')),
        ],
        outside: none(
          'The act declares an open term. The regulation says which term of which article it implements, as its own text does, and the engine finds it when the act asks.',
        ),
      },
      {
        lang: 'catala',
        files: [
          catala('wet_op_de_zorgtoeslag.catala_en', cut(caWet, 'declaration scope Zorgtoeslag', 'output hoogte_zorgtoeslag')),
          catala('regeling_standaardpremie.catala_en', cut(caRegeling, 'scope Zorgtoeslag:', 'equals $2,112')),
        ],
        outside: none(
          'The scope declares the amount and gives it no definition. A scope can get definitions from another file, and the regulation adds the missing one.',
        ),
      },
      {
        lang: 'openfisca',
        files: [
          python('wet_op_de_zorgtoeslag.py', cut(ofWet, 'return (p.standaardpremie', 'return (p.standaardpremie')),
          python('regeling_standaardpremie.py', ofRegeling.slice(ofRegeling.indexOf('PARAMETERS')).trimEnd()),
        ],
        outside: none(
          'The formula reads a parameter the module of the act does not hold. Parameters live apart from formulas and carry their own dates, which is what OpenFisca is built around.',
        ),
      },
    ],
    legalruleml: {
      says: 'A rule may use a relation that no statement gives a value for, and a statement in another document can supply it. Nothing checks whether one does.',
      files: [
        xml('wet_op_de_zorgtoeslag.lrml.xml', cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-art2">', '</lrml:ConstitutiveStatement>')),
        xml('regeling_standaardpremie.lrml.xml', cut(lrRegeling, '<lrml:FactualStatement', '</lrml:FactualStatement>')),
      ],
    },
    runs: [
      { index: 0, label: 'Without the regulation' },
      { index: 1, label: 'With it' },
    ],
  },
  {
    key: 'awb',
    title: 'A general act applies to every decision',
    adds: 'A general act',
    intro:
      'The decision on the allowance is a beschikking, an administrative decision addressed to one person, and the Algemene wet bestuursrecht (General Administrative Law Act, Awb) gives everyone six weeks to object to one. The Wet op de zorgtoeslag does not mention this, and neither does any of the hundreds of other acts the Awb applies to. Here the three go different ways.',
    quotes: [
      {
        cite: 'Algemene wet bestuursrecht, article 6:7',
        url: 'https://wetten.overheid.nl/BWBR0005537/2025-01-01',
        law: 'De termijn voor het indienen van een bezwaar- of beroepschrift bedraagt zes weken.',
        english: 'The period for lodging an objection or an appeal is six weeks.',
      },
    ],
    cells: [
      {
        lang: 'regelrecht',
        files: [yaml('algemene_wet_bestuursrecht.yaml', cut(rrAwb, 'hooks:', 'value: 6'))],
        outside: none(
          'The Awb article hooks onto every beschikking. The act said from the start what it produces, and that is all it has to say:',
          cut(rrWet, 'produces:', 'decision_type'),
          'yaml',
        ),
      },
      {
        lang: 'catala',
        files: [catala('algemene_wet_bestuursrecht.catala_en', cut(caAwb, 'declaration enumeration', 'equals 6'))],
        outside: {
          kind: 'edit',
          tag: `${catalaWetEdit.length} lines added to the act`,
          says: 'A scope runs what it names. The scope of the act has to call the Awb scope and pass on its answer:',
          code: plus(catalaWetEdit),
          grammar: '',
          lines: catalaWetEdit.length,
        },
      },
      {
        lang: 'openfisca',
        files: [python('algemene_wet_bestuursrecht.py', cut(ofAwb, 'class bezwaartermijn_weken', 'return full'))],
        outside: {
          kind: 'caller',
          tag: 'The caller asks for one more variable',
          says: 'OpenFisca computes variables for a person and has no notion of a decision. Whoever calls it has to know that the period belongs with the allowance:',
          code: '- ask = ["hoogte_zorgtoeslag"]\n+ ask = ["hoogte_zorgtoeslag", "bezwaartermijn_weken"]',
          grammar: 'python',
          lines: 0,
        },
      },
    ],
    legalruleml: {
      says: 'Rules are global. One about every beschikking reaches the allowance because the act calls its decision a beschikking, and no earlier document changes.',
      files: [
        xml('algemene_wet_bestuursrecht.lrml.xml', cut(lrAwb, '<lrml:ConstitutiveStatement', '</lrml:ConstitutiveStatement>')),
        xml('wet_op_de_zorgtoeslag.lrml.xml', cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-besluit">', '</lrml:ConstitutiveStatement>')),
      ],
    },
    runs: [{ index: 2 }],
  },
  {
    key: 'vw',
    title: 'A special act deviates from the general one',
    adds: 'A special act',
    intro:
      'For decisions under the Vreemdelingenwet 2000 (Aliens Act) the period is four weeks. The decision on the allowance keeps its six. Each runtime now answers for two decisions: the allowance, and a residence permit.',
    quotes: [
      {
        cite: 'Vreemdelingenwet 2000, article 69',
        url: 'https://wetten.overheid.nl/BWBR0011823/2025-01-01#Artikel69',
        law: 'In afwijking van artikel 6:7 van de Algemene wet bestuursrecht bedraagt de termijn voor het indienen van een bezwaar- of beroepschrift vier weken.',
        english:
          'In deviation from article 6:7 of the Algemene wet bestuursrecht, the period for lodging an objection or an appeal is four weeks.',
      },
    ],
    cells: [
      {
        lang: 'regelrecht',
        files: [yaml('vreemdelingenwet_2000.yaml', cut(rrVw, 'overrides:', 'value: 4'))],
        outside: none(
          'Article 69 names the article and the output it overrides. The Awb regelwerk does not know the Vreemdelingenwet exists.',
        ),
      },
      {
        lang: 'catala',
        files: [catala('vreemdelingenwet_2000.catala_en', cut(caVw, 'scope Bezwaartermijn:', 'consequence equals 4'))],
        outside: {
          kind: 'edit',
          tag: `${catalaAwbEdit.length} line added to the Awb`,
          says: 'The exception names the rule it deviates from, as the statute does. Its condition needs the Awb to tell the acts apart, so the Awb file gains a case:',
          code: plus(catalaAwbEdit),
          grammar: '',
          lines: catalaAwbEdit.length,
        },
      },
      {
        lang: 'openfisca',
        files: [python('vreemdelingenwet_2000.py', cut(ofVw, 'class bezwaartermijn_weken', 'self.update_variable'))],
        outside: {
          kind: 'caller',
          tag: 'The caller sets one more input',
          says: 'A reform replaces the Awb formula without touching its file, and calls the original for everyone else. The person carries a flag that says which act the decision falls under:',
          code: '+ inputs = {"besluit_onder_vreemdelingenwet": True}',
          grammar: 'python',
          lines: 0,
        },
      },
    ],
    legalruleml: {
      says: 'Defeasibility is part of the standard: an Override statement says which of two rules wins, and the Awb document is not touched.',
      files: [xml('vreemdelingenwet_2000.lrml.xml', cut(lrVw, '<lrml:ConstitutiveStatement key="vw-69">', '</lrml:OverrideStatement>'))],
    },
    runs: [{ index: 3 }],
  },
];

/** Per language, what the steps come to and what the language gives in return. */
export const LAYER_TALLY: Record<RunnableKey, { tag: string; clean: boolean; says: string }> = (() => {
  const cell = (s: LayerStep, lang: RunnableKey) => s.cells.find((c) => c.lang === lang);
  const lines = (lang: RunnableKey) => LAYER_STEPS.reduce((n, s) => n + (cell(s, lang)?.outside.lines ?? 0), 0);
  const count = (lang: RunnableKey, kind: Outside['kind']) =>
    LAYER_STEPS.filter((s) => cell(s, lang)?.outside.kind === kind).length;
  return {
    regelrecht: {
      tag: `${lines('regelrecht')} lines changed`,
      clean: true,
      says: 'Each regulation says in its own file what it relates to. The price: the act alone no longer shows what applies to its decision. You ask the engine, which records every regulation it pulled in.',
    },
    catala: {
      tag: `${lines('catala')} lines in ${count('catala', 'edit')} earlier files`,
      clean: false,
      says: 'A scope runs only what it names, so earlier files change. In return the exception reads like the statute, and the whole composition is type-checked before anything runs.',
    },
    openfisca: {
      tag: `${lines('openfisca')} lines, ${count('openfisca', 'caller')} changes for the caller`,
      clean: false,
      says: 'No file was edited: dated parameters and reforms are what OpenFisca is made for. It computes variables for a population, not decisions, so what belongs to a decision is for the caller to know.',
    },
  };
})();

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
  /** Per step on the page, which of the four runs it shows. */
  display: LAYER_STEPS.map((s) => s.runs),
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
    ] as Partial<Record<Decision, string>>[],
  },
  openfisca: {
    files: { stelsel: ofStelsel, [W]: ofWet, [R]: ofRegeling, [A]: ofAwb, [V]: ofVw },
    steps: [[W], [W, R], [W, R, A], [W, R, A, V]],
  },
};

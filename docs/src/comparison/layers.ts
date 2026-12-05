/*
 * The layered comparison on /concepts/other-languages: one decision, built up
 * from four regulations, in four languages.
 *
 * Each step adds one regulation. Per language the page shows the file that
 * regulation becomes, what had to change outside that file (an earlier file,
 * or the code that calls the runtime), and what the runtime then answers.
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
  if (a < 0 || b < 0) throw new Error(`layers: no passage from "${from}" to "${to}"`);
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

/** What a step asks outside the file of the regulation it adds. */
export type Outside = {
  /** Nothing, an edit to a file written in an earlier step, or a change in the code that calls the runtime. */
  kind: 'none' | 'edit' | 'caller';
  /** The tag on the cell. */
  tag: string;
  says: string;
  /** The lines that changed, or for `none` the lines written earlier that make it unnecessary. */
  code?: string;
  grammar?: string;
  /** Lines of law code added to earlier files. */
  lines: number;
};

export type LayerCell = { lang: LanguageKey; file: string; grammar: string; code: string; excerpt: boolean; outside: Outside };

export type LayerStep = {
  key: string;
  title: string;
  cite: string;
  url: string;
  intro: string;
  law: string;
  /** The same sentence in English. Our translation: only the Dutch text is law. */
  english: string;
  cells: LayerCell[];
};

const none = (says: string, code?: string, grammar?: string): Outside => ({
  kind: 'none',
  tag: 'No earlier file changes',
  says,
  code,
  grammar,
  lines: 0,
});

const catalaWetEdit = added(caWet, caWetAwb);
const catalaAwbEdit = added(caAwb, caAwbVw);

export const LAYER_STEPS: LayerStep[] = [
  {
    key: 'wet',
    title: 'The act leaves an amount open',
    cite: 'Wet op de zorgtoeslag (Healthcare Allowance Act), article 4',
    url: 'https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel4',
    intro:
      'Article 2 computes the allowance from the standaardpremie, the standard premium, and article 4 tells the minister to set that amount each year. With only the act there is nothing to compute with. All three runtimes refuse, each in its own words, and none of them guesses.',
    law: 'Onze Minister stelt uiterlijk 22 dagen voorafgaande aan het berekeningsjaar bij regeling de standaardpremie voor het berekeningsjaar vast […].',
    english:
      'No later than 22 days before the calculation year, Our Minister sets the standaardpremie (standard premium) for that year by regulation […].',
    cells: [
      {
        lang: 'regelrecht',
        file: 'wet_op_de_zorgtoeslag.yaml',
        grammar: 'yaml',
        code: cut(rrWet, 'open_terms:', 'legal_basis:'),
        excerpt: true,
        outside: none('Article 4 is an open term: required, delegated to the minister, without a default.'),
      },
      {
        lang: 'catala',
        file: 'wet_op_de_zorgtoeslag.catala_en',
        grammar: '',
        code: cut(caWet, 'declaration scope Zorgtoeslag', 'output hoogte_zorgtoeslag'),
        excerpt: true,
        outside: none('The scope declares standaardpremie and gives it no definition.'),
      },
      {
        lang: 'openfisca',
        file: 'wet_op_de_zorgtoeslag.py',
        grammar: 'python',
        code: cut(ofWet, 'class hoogte_zorgtoeslag', 'p.standaardpremie'),
        excerpt: true,
        outside: none('The formula reads a parameter that this module does not hold.'),
      },
      {
        lang: 'legalruleml',
        file: 'wet_op_de_zorgtoeslag.lrml.xml',
        grammar: 'xml',
        code: cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-art2">', '</lrml:ConstitutiveStatement>'),
        excerpt: true,
        outside: none('The rule uses a relation that no statement gives a value for. Nothing checks that.'),
      },
    ],
  },
  {
    key: 'regeling',
    title: 'The minister fills it in',
    cite: 'Regeling vaststelling standaardpremie 2025 (ministerial regulation), article 1',
    url: 'https://wetten.overheid.nl/BWBR0050536/2025-01-01#Artikel1',
    intro:
      'A ministerial regulation sets the amount for 2025. All four languages take it as a new file and leave the act alone. They differ in who knows about whom: the regulation names the article it rests on, as its own text does.',
    law: 'De standaardpremie, bedoeld in artikel 4 van de Wet op de zorgtoeslag, bedraagt voor het berekeningsjaar 2025: € 2.112,–.',
    english:
      'The standaardpremie referred to in article 4 of the Wet op de zorgtoeslag is, for the calculation year 2025: € 2,112.',
    cells: [
      {
        lang: 'regelrecht',
        file: 'regeling_standaardpremie.yaml',
        grammar: 'yaml',
        code: cut(rrRegeling, 'implements:', 'value: 211200'),
        excerpt: true,
        outside: none('The regulation says which open term it implements. The engine finds it when the act asks.'),
      },
      {
        lang: 'catala',
        file: 'regeling_standaardpremie.catala_en',
        grammar: '',
        code: caRegeling.trimEnd(),
        excerpt: false,
        outside: none('A scope can get definitions from another file. This one adds the missing definition to the scope of the act.'),
      },
      {
        lang: 'openfisca',
        file: 'regeling_standaardpremie.py',
        grammar: 'python',
        code: ofRegeling.slice(ofRegeling.indexOf('PARAMETERS')).trimEnd(),
        excerpt: true,
        outside: none('Parameters live apart from formulas and carry their own dates. This is what OpenFisca is built around.'),
      },
      {
        lang: 'legalruleml',
        file: 'regeling_standaardpremie.lrml.xml',
        grammar: 'xml',
        code: cut(lrRegeling, '<lrml:FactualStatement', '</lrml:FactualStatement>'),
        excerpt: true,
        outside: none('A statement in another document gives the relation its value.'),
      },
    ],
  },
  {
    key: 'awb',
    title: 'A general act applies to every decision',
    cite: 'Algemene wet bestuursrecht (General Administrative Law Act, Awb), article 6:7',
    url: 'https://wetten.overheid.nl/BWBR0005537/2025-01-01',
    intro:
      'The decision on the allowance is a beschikking, an administrative decision addressed to one person, and the Awb gives everyone six weeks to object to one. The Wet op de zorgtoeslag does not mention this, and neither does any of the hundreds of other acts it applies to. Here the four go different ways.',
    law: 'De termijn voor het indienen van een bezwaar- of beroepschrift bedraagt zes weken.',
    english: 'The period for lodging an objection or an appeal is six weeks.',
    cells: [
      {
        lang: 'regelrecht',
        file: 'algemene_wet_bestuursrecht.yaml',
        grammar: 'yaml',
        code: cut(rrAwb, 'hooks:', 'value: 6'),
        excerpt: true,
        outside: none(
          'The Awb article hooks onto every beschikking. The act said from the start what it produces, and that is all it needs to say:',
          cut(rrWet, 'produces:', 'decision_type'),
          'yaml',
        ),
      },
      {
        lang: 'catala',
        file: 'algemene_wet_bestuursrecht.catala_en',
        grammar: '',
        code: cut(caAwb, 'declaration enumeration', 'equals 6'),
        excerpt: true,
        outside: {
          kind: 'edit',
          tag: `Edit the act: ${catalaWetEdit.length} lines`,
          says: 'A scope runs what it names. The scope of the act has to call the Awb scope and pass on its answer:',
          code: plus(catalaWetEdit),
          grammar: '',
          lines: catalaWetEdit.length,
        },
      },
      {
        lang: 'openfisca',
        file: 'algemene_wet_bestuursrecht.py',
        grammar: 'python',
        code: cut(ofAwb, 'class bezwaartermijn_weken', 'return full'),
        excerpt: true,
        outside: {
          kind: 'caller',
          tag: 'The caller asks for one more variable',
          says: 'OpenFisca computes variables for a person and has no notion of a decision. Whoever calls it has to know the period belongs with the allowance:',
          code: '- ask = ["hoogte_zorgtoeslag"]\n+ ask = ["hoogte_zorgtoeslag", "bezwaartermijn_weken"]',
          grammar: 'python',
          lines: 0,
        },
      },
      {
        lang: 'legalruleml',
        file: 'algemene_wet_bestuursrecht.lrml.xml',
        grammar: 'xml',
        code: cut(lrAwb, '<lrml:ConstitutiveStatement', '</lrml:ConstitutiveStatement>'),
        excerpt: true,
        outside: none(
          'Rules are global: one about every beschikking reaches the allowance because the act calls its decision one.',
          cut(lrWet, '<lrml:ConstitutiveStatement key="wzt-besluit">', '</lrml:ConstitutiveStatement>'),
          'xml',
        ),
      },
    ],
  },
  {
    key: 'vw',
    title: 'A special act deviates from the general one',
    cite: 'Vreemdelingenwet 2000 (Aliens Act), article 69',
    url: 'https://wetten.overheid.nl/BWBR0011823/2025-01-01#Artikel69',
    intro:
      'For decisions under the Vreemdelingenwet the period is four weeks. The decision on the allowance keeps its six. Each runtime now answers for two decisions: the allowance, and a residence permit.',
    law: 'In afwijking van artikel 6:7 van de Algemene wet bestuursrecht bedraagt de termijn voor het indienen van een bezwaar- of beroepschrift vier weken.',
    english:
      'In deviation from article 6:7 of the Algemene wet bestuursrecht, the period for lodging an objection or an appeal is four weeks.',
    cells: [
      {
        lang: 'regelrecht',
        file: 'vreemdelingenwet_2000.yaml',
        grammar: 'yaml',
        code: cut(rrVw, 'overrides:', 'value: 4'),
        excerpt: true,
        outside: none('Article 69 names the article and the output it overrides. The Awb regelwerk does not know the Vreemdelingenwet exists.'),
      },
      {
        lang: 'catala',
        file: 'vreemdelingenwet_2000.catala_en',
        grammar: '',
        code: cut(caVw, 'scope Bezwaartermijn:', 'consequence equals 4'),
        excerpt: true,
        outside: {
          kind: 'edit',
          tag: `Edit the Awb: ${catalaAwbEdit.length} line`,
          says: 'The exception names the rule it deviates from, as the statute does. Its condition needs the Awb to tell the acts apart, so the Awb file gains a case:',
          code: plus(catalaAwbEdit),
          grammar: '',
          lines: catalaAwbEdit.length,
        },
      },
      {
        lang: 'openfisca',
        file: 'vreemdelingenwet_2000.py',
        grammar: 'python',
        code: cut(ofVw, 'class bezwaartermijn_weken', 'self.update_variable'),
        excerpt: true,
        outside: {
          kind: 'caller',
          tag: 'The caller sets one more input',
          says: 'A reform replaces the Awb formula without touching its file, and calls the original for everyone else. The person carries a flag that says which act the decision falls under:',
          code: '+ inputs = {"besluit_onder_vreemdelingenwet": True}',
          grammar: 'python',
          lines: 0,
        },
      },
      {
        lang: 'legalruleml',
        file: 'vreemdelingenwet_2000.lrml.xml',
        grammar: 'xml',
        code: cut(lrVw, '<lrml:ConstitutiveStatement key="vw-69">', '</lrml:OverrideStatement>'),
        excerpt: true,
        outside: none('Defeasibility is part of the standard: an Override statement says which of two rules wins.'),
      },
    ],
  },
];

/** Per language: what the four steps asked outside the new files, and what the language is good at here. */
export const LAYER_TALLY: Record<LanguageKey, { tag: string; clean: boolean; says: string }> = (() => {
  const lines = (lang: LanguageKey) =>
    LAYER_STEPS.reduce((n, s) => n + (s.cells.find((c) => c.lang === lang)?.outside.lines ?? 0), 0);
  const count = (lang: LanguageKey, kind: Outside['kind']) =>
    LAYER_STEPS.filter((s) => s.cells.find((c) => c.lang === lang)?.outside.kind === kind).length;
  return {
    regelrecht: {
      tag: `${lines('regelrecht')} lines changed in earlier files`,
      clean: true,
      says: 'Each regulation says in its own file what it relates to: it implements an open term, hooks onto every beschikking, or overrides an article. The price is that the act alone no longer shows what applies to its decision. You have to ask the engine, which records every regulation it pulled in.',
    },
    catala: {
      tag: `${lines('catala')} lines changed in ${count('catala', 'edit')} earlier files`,
      clean: false,
      says: 'The open amount and the exception are native, and the exception reads like the statute: it names the rule it deviates from. A scope only runs what it names, so the act calls the Awb and the Awb lists the acts it tells apart. In return the whole composition is type-checked before anything runs.',
    },
    openfisca: {
      tag: `${lines('openfisca')} lines changed, ${count('openfisca', 'caller')} changes for the caller`,
      clean: false,
      says: 'Dated parameters and reforms are what OpenFisca is made for, and no file was edited. It computes variables for a population, not decisions, so the knowledge that an objection period comes with an allowance, and under which act a decision falls, sits with whoever calls it.',
    },
    legalruleml: {
      tag: `${lines('legalruleml')} lines changed, and nothing runs`,
      clean: true,
      says: 'Global rules and an Override statement express all three relations without touching another document, in a vocabulary made for exactly this. It is an interchange format: no interpreter executes it, and the arithmetic of article 2 is ours to invent.',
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

/*
 * The layered comparison on /concepts/other-languages: one decision, built up
 * from four regulations, in four languages.
 *
 * Each step adds one regulation. Per language the page shows the lines that
 * regulation becomes, what had to change outside its file (an earlier file, or
 * the code that calls the runtime), and what the runtimes then answer. The
 * page runs four times: the act alone, and once more after each regulation.
 *
 * The code, the passages and the run payload come from ./layer-sources, which
 * the slides in the demo read too. This module adds the page's prose.
 *
 * Putting a file next to the others, or naming it in the list of files to
 * load, is not counted as a change in any language.
 */

import {
  LAYER_CODE,
  LAYER_RUN as SHARED_RUN,
  LAYER_RUNS,
  LAYER_TOTALS,
  type LayerFile,
  type LayerKey,
  type OutsideCode,
  type RunnableKey,
} from './layer-sources';

export type { LayerFile, RunnableKey };

/** What a step asks outside the files of the regulation it adds: the shared code, and the words for it. */
export type Outside = OutsideCode & {
  /** The tag on the cell, and the same words in the summary table. */
  tag: string;
  says: string;
};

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

const cell = (key: LayerKey, lang: RunnableKey, prose: { tag?: string; says: string }): LayerCell => ({
  lang,
  files: LAYER_CODE[key][lang].files,
  outside: { ...LAYER_CODE[key][lang].outside, tag: prose.tag ?? 'No other changes required', says: prose.says },
});

/** The words that tell the two runs of the first step apart. */
const RUN_LABELS = { without: 'Without the regulation', with: 'With it' };
const runs = (key: LayerKey) => LAYER_RUNS[key].map((r) => ({ index: r.index, label: r.label && RUN_LABELS[r.label] }));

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
      cell('open', 'regelrecht', {
        says: 'The act declares an open term. The regulation says which term of which article it implements, as its own text does, and the engine finds it when the act asks.',
      }),
      cell('open', 'catala', {
        says: 'The scope declares the amount and gives it no definition. A scope can get definitions from another file, and the regulation adds the missing one.',
      }),
      cell('open', 'openfisca', {
        says: 'The formula reads a parameter the module of the act does not hold. Parameters live apart from formulas and carry their own dates, which is what OpenFisca is built around.',
      }),
    ],
    legalruleml: {
      says: 'A rule may use a relation that no statement gives a value for, and a statement in another document can supply it. Nothing checks whether one does.',
      files: LAYER_CODE.open.legalruleml.files,
    },
    runs: runs('open'),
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
      cell('awb', 'regelrecht', {
        says: 'The Awb article hooks onto every beschikking. The act said from the start what it produces, and that is all it has to say:',
      }),
      cell('awb', 'catala', {
        tag: `${LAYER_CODE.awb.catala.outside.lines} lines added to the act`,
        says: 'A scope runs what it names. The scope of the act has to call the Awb scope and pass on its answer:',
      }),
      cell('awb', 'openfisca', {
        tag: 'The caller asks for one more variable',
        says: 'OpenFisca computes variables for a person and has no notion of a decision. Whoever calls it has to know that the period belongs with the allowance:',
      }),
    ],
    legalruleml: {
      says: 'Rules are global. One about every beschikking reaches the allowance because the act calls its decision a beschikking, and no earlier document changes.',
      files: LAYER_CODE.awb.legalruleml.files,
    },
    runs: runs('awb'),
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
      cell('vw', 'regelrecht', {
        says: 'Article 69 names the article and the output it overrides. The Awb regelwerk does not know the Vreemdelingenwet exists.',
      }),
      cell('vw', 'catala', {
        tag: `${LAYER_CODE.vw.catala.outside.lines} line added to the Awb`,
        says: 'The exception names the rule it deviates from, as the statute does. Its condition needs the Awb to tell the acts apart, so the Awb file gains a case:',
      }),
      cell('vw', 'openfisca', {
        tag: 'The caller sets one more input',
        says: 'A reform replaces the Awb formula without touching its file, and calls the original for everyone else. The person carries a flag that says which act the decision falls under:',
      }),
    ],
    legalruleml: {
      says: 'Defeasibility is part of the standard: an Override statement says which of two rules wins, and the Awb document is not touched.',
      files: LAYER_CODE.vw.legalruleml.files,
    },
    runs: runs('vw'),
  },
];

/** Per language, what the steps come to and what the language gives in return. */
export const LAYER_TALLY: Record<RunnableKey, { tag: string; clean: boolean; says: string }> = (() => {
  const lines = (lang: RunnableKey) => LAYER_TOTALS[lang].lines;
  const count = (lang: RunnableKey, kind: 'edit' | 'caller') => LAYER_TOTALS[lang][kind === 'edit' ? 'edits' : 'caller'];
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

/** Everything the page's script needs to run the four steps, with this page's words for the two runs of the first step. */
export const LAYER_RUN = { ...SHARED_RUN, display: LAYER_STEPS.map((s) => s.runs) };

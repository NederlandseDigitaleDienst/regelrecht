/*
 * The slides of the language comparison (tab "Vergelijking"): why RegelRecht
 * has a language of its own and how it grows, and then one decision built up
 * from four regulations, in RegelRecht, Catala and OpenFisca, with LegalRuleML
 * beside them.
 *
 * The deck (presentation/PresentationDeck.vue) plays them as a detour. The
 * plain kinds (statement, section) are the deck's own; a slide of kind
 * `comparison` carries a `comparison` field that ComparisonSlide.vue renders.
 *
 * The code on the slides and the code the runtimes get come from the docs
 * site's module (docs/src/comparison/layer-sources.ts), the same one the page
 * /concepts/other-languages reads. This file holds no code of the regulations
 * and no prose: every sentence is a dictionary key under `vgl.`.
 */
import type { SlideConfig } from '../data/loadCorpus';
import { LAYER_ORDER, type LayerKey, type RunnableKey } from '../../../docs/src/comparison/layer-sources';
import healthcareAllowanceAct from '../../../docs/src/comparison/layers/regelrecht/healthcare_allowance_act.yaml?raw';

/** The languages by their own names, as the columns head them. */
export const NAMES: Record<RunnableKey, string> = { regelrecht: 'RegelRecht', catala: 'Catala', openfisca: 'OpenFisca' };

export type ComparisonContent =
  /** One article as harvested (text only) and as enriched (with its machine-readable part). */
  | { type: 'enrich' }
  /** How a rulework is made: the stages a language model works through, each with its gate. */
  | { type: 'method' }
  /** A gap the language marked, and the construct that closed it. */
  | { type: 'growth' }
  /** Constructs that came in because a law needed them, and the ones still open. */
  | { type: 'features' }
  /** The four regulations of the decision. */
  | { type: 'case' }
  /** What the statute says in this step. */
  | { type: 'law'; step: LayerKey }
  /**
   * The step in three languages, what changed outside its file, and what the
   * runtimes answer. With `only`: one language on its own, large enough to
   * read along, without the run.
   */
  | { type: 'code'; step: LayerKey; only?: RunnableKey }
  /** What the three steps came to, per language. */
  | { type: 'tally' }
  /** Where to read on and correct us. */
  | { type: 'invite' };

type Translate = (key: string, vars?: Record<string, unknown>) => string;

/**
 * The corpus as a 3D graph, at article level: a screen recording of the
 * experiment in pull request #1132 (corpusgraaf), cropped to the graph. It is
 * committed under public/film/ and not fetched, because it is one small file
 * that does not get re-recorded.
 */
export const FILM = '/film/gaswolk.mp4';

/**
 * The languages in the order they came into the world: OpenFisca (2011),
 * Catala (2019), RegelRecht. The columns, the tally and the slides that take
 * one language at a time all follow it.
 */
export const LANGUAGES: RunnableKey[] = ['openfisca', 'catala', 'regelrecht'];

/** Steps whose law slide has no lead: the two quotes of the first step already say that the act leaves the amount open and the regulation fills it in. */
export const LAW_WITHOUT_LEAD: LayerKey[] = ['open'];

/** The step whose code is first shown one language per slide, so the audience learns to read each before they stand side by side. */
export const INTRODUCED: LayerKey = 'open';

/** The page on the docs site the slides follow; the comparison tab links to it. */
export const COMPARISON_PAGE = 'https://docs.regelrecht.rijks.app/concepts/other-languages';

/** Where the QR code on the slide after the tally points: the project's front door, not one docs page. */
export const SITE = 'https://regelrecht.rijks.app';

/**
 * The statute's words per step. They are law and stay Dutch in every language
 * (see "Wetteksten worden niet vertaald" in AGENTS.md); what they say in the
 * reader's language is the dictionary key `vgl.law.<step>.<n>.gloss`.
 */
export const STATUTE: Record<LayerKey, { cite: string; url: string; text: string }[]> = {
  open: [
    {
      cite: 'Wet op de zorgtoeslag, artikel 4',
      url: 'https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel4',
      text: 'Onze Minister stelt uiterlijk 22 dagen voorafgaande aan het berekeningsjaar bij regeling de standaardpremie voor het berekeningsjaar vast […].',
    },
    {
      cite: 'Regeling vaststelling standaardpremie 2025, artikel 1',
      url: 'https://wetten.overheid.nl/BWBR0050536/2025-01-01#Artikel1',
      text: 'De standaardpremie, bedoeld in artikel 4 van de Wet op de zorgtoeslag, bedraagt voor het berekeningsjaar 2025: € 2.112,–.',
    },
  ],
  awb: [
    {
      cite: 'Algemene wet bestuursrecht, artikel 6:7',
      url: 'https://wetten.overheid.nl/BWBR0005537/2025-01-01',
      text: 'De termijn voor het indienen van een bezwaar- of beroepschrift bedraagt zes weken.',
    },
  ],
  vw: [
    {
      cite: 'Vreemdelingenwet 2000, artikel 69',
      url: 'https://wetten.overheid.nl/BWBR0011823/2025-01-01#Artikel69',
      text: 'In afwijking van artikel 6:7 van de Algemene wet bestuursrecht bedraagt de termijn voor het indienen van een bezwaar- of beroepschrift vier weken.',
    },
  ],
};

/**
 * A gap as the language recorded it, and what closed it. The marking is the
 * entry RFC-016 quotes from the corpus as it stood; the FOREACH is the example
 * from the docs page on collections (AWIR article 7 lid 5). The corpus names
 * are Dutch; the dictionary gives them in the reader's language
 * (`vgl.growth.construct`, `vgl.growth.id.*`).
 */
export function growth(t: Translate): { before: string; after: string } {
  const id = (k: string) => t(`vgl.growth.id.${k}`);
  return {
    before: `untranslatables:
  - construct: ${t('vgl.growth.construct')}
    reason: Aggregation over variable-length
      collections is not supported
    suggestion: Add SUM/FOREACH operation to engine
    accepted: true`,
    after: `operation: FOREACH
collection: $${id('collection')}
as: ${id('item')}
body:
  operation: MAX
  values:
    - 0
    - operation: SUBTRACT
      values:
        - $${id('item')}.${id('income')}
        - $${id('exemption')}
combine: ADD`,
  };
}

/**
 * Article 4 of the healthcare allowance act as the comparison has it, twice:
 * as harvested, and as enriched. Cut from the rulework the steps below run, so
 * the slide cannot show an article the runtimes never see. Article 4 is the
 * file's last, so the block runs to the end.
 */
export function enrichment(): { harvested: string; enriched: string } {
  const start = healthcareAllowanceAct.indexOf("  - number: '4'");
  if (start < 0) throw new Error('article 4 not found in healthcare_allowance_act.yaml');
  const enriched = healthcareAllowanceAct
    .slice(start)
    .trimEnd()
    .split('\n')
    .map((line) => line.slice(2))
    .join('\n');
  const cut = enriched.indexOf('  machine_readable:');
  // The open term is what the article adds; its execution block only passes
  // the value on and would push the slide past its height.
  const execution = enriched.indexOf('    execution:');
  if (cut < 0 || execution < 0) throw new Error('article 4 lost its machine_readable or execution block');
  return { harvested: enriched.slice(0, cut).trimEnd(), enriched: `${enriched.slice(0, execution)}    execution: …` };
}

/**
 * The stages in which a rulework is made, as the docs page on the method has
 * them (docs/src/content/docs/concepts/methodology.md): the skills
 * law-mvt-research, law-generate and law-reverse-validate, and the
 * classification of what they find. The dictionary says what each does and
 * which gate it ends at (`vgl.method.<stage>.*`).
 */
export const STAGES = ['research', 'generate', 'trace', 'classify'] as const;

/** Constructs a law made us add, each with the RFC that records it; the dictionary says which law. */
export const ADDED: { key: string; construct: string; rfc: string }[] = [
  { key: 'open_terms', construct: 'open_terms · implements', rfc: 'RFC-003' },
  { key: 'hooks', construct: 'hooks · overrides', rfc: 'RFC-007' },
  { key: 'foreach', construct: 'FOREACH', rfc: 'RFC-016' },
  { key: 'dates', construct: 'DATE_DIFF', rfc: 'RFC-021' },
  { key: 'round', construct: 'ROUND', rfc: 'RFC-024' },
  { key: 'absent', construct: 'absent · unknown', rfc: 'RFC-036' },
];

/** What we think the language still needs: an RFC exists, the construct does not yet. */
export const OPEN: { key: string; rfc: string }[] = [
  { key: 'types', rfc: 'RFC-055' },
  { key: 'sources', rfc: 'RFC-017' },
  { key: 'authority', rfc: 'RFC-042' },
  { key: 'organizations', rfc: 'RFC-009' },
];

/** The four regulations of the decision, by their own names; the dictionary says what each does (`vgl.case.<n>.does`). */
/** The four regulations of the case, by their Dutch titles; the dictionary names them per language (`vgl.case.<n>.name`). */
export const REGULATIONS = ['Wet op de zorgtoeslag', 'Regeling vaststelling standaardpremie 2025', 'Algemene wet bestuursrecht', 'Vreemdelingenwet 2000'];

const comparison = (t: Translate, key: string, content: ComparisonContent, overline = t(`vgl.${key}.overline`), lead = true): SlideConfig => ({
  kind: 'comparison',
  overline,
  title: t(`vgl.${key}.title`),
  lead: lead ? t(`vgl.${key}.lead`) : undefined,
  comparison: content,
});

/** The slides, in the language `t` speaks. */
export function comparisonSlides(t: Translate): SlideConfig[] {
  const steps = LAYER_ORDER.flatMap((step, n) => {
    const vars = { n: n + 1, total: LAYER_ORDER.length, concept: t(`vgl.concept.${step}`) };
    const singles =
      step === INTRODUCED
        ? LANGUAGES.map(
            (only): SlideConfig => ({
              kind: 'comparison',
              overline: t('vgl.step.code', vars),
              title: NAMES[only],
              lead: t(`vgl.code.${step}.${only}`),
              comparison: { type: 'code', step, only },
            }),
          )
        : [];
    return [
      comparison(t, `law.${step}`, { type: 'law', step }, t('vgl.step.law', vars), !LAW_WITHOUT_LEAD.includes(step)),
      ...singles,
      // No lead: the three columns say it, and the slide needs the height for code.
      comparison(t, `code.${step}`, { type: 'code', step }, t('vgl.step.code', vars), false),
    ];
  });
  return [
    // The deck is one argument, in this order.
    // 1. What this part does, and that it ends in a discussion.
    {
      kind: 'section',
      overline: t('vgl.plan.overline'),
      title: t('vgl.plan.title'),
      lines: [t('vgl.plan.line.0'), t('vgl.plan.line.1')],
    },
    // 2. The question: can code mirror the structure of the law, between acts
    //    as well as within one. Isomorphism is the name the field gave it.
    {
      kind: 'statement',
      overline: t('vgl.question.overline'),
      lines: [t('vgl.question.line.0'), t('vgl.question.line.1')],
    },
    {
      kind: 'statement',
      overline: t('vgl.isomorphism.overline'),
      lines: [t('vgl.isomorphism.line.0'), t('vgl.isomorphism.line.1')],
    },
    // 3. What that asks of a language: it takes its constructs from the law,
    //    a method notices what is missing, and the gap is closed. The last of
    //    these slides lists the constructs the three steps below use.
    {
      kind: 'statement',
      overline: t('vgl.why.overline'),
      lines: [t('vgl.why.line.0'), t('vgl.why.line.1')],
    },
    // The articles go in verbatim before the LLM writes anything, which is
    // how the rulework keeps the structure slide 3 asks for.
    comparison(t, 'enrich', { type: 'enrich' }),
    // No lead: the title says it, and the stages say the rest.
    comparison(t, 'method', { type: 'method' }, undefined, false),
    comparison(t, 'growth', { type: 'growth' }),
    // No lead: the slide before says why each construct is there.
    comparison(t, 'features', { type: 'features' }, undefined, false),
    // 4. The test: one decision from four regulations, in three languages.
    comparison(t, 'case', { type: 'case' }),
    ...steps,
    comparison(t, 'tally', { type: 'tally' }),
    // 5. From four regulations to all of them (the corpus as a graph, every
    //    article a dot), and what we stake on that.
    { kind: 'film', title: t('vgl.film.title'), film: { src: FILM } },
    {
      kind: 'statement',
      overline: t('vgl.bet.overline'),
      lines: [t('vgl.bet.line.0'), t('vgl.bet.line.1')],
    },
    // 6. Into the discussion: we wrote the other languages' versions
    //    ourselves, so correct us; then the question once more, as a choice
    //    between two positions, which stays up while the room talks.
    comparison(t, 'invite', { type: 'invite' }, undefined, false),
    {
      kind: 'statement',
      overline: t('vgl.again.overline'),
      lines: [t('vgl.again.line.0')],
      bullets: [t('vgl.again.choice.0'), t('vgl.again.choice.1')],
    },
  ];
}

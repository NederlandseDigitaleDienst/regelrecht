/*
 * The Rosetta table on /concepts/other-languages-line-by-line: per part of the law, the
 * sentence from the statute and the lines in each language that carry it out.
 *
 * Nothing here is a copy. The law's words are cut out of the regelwerk in the
 * corpus, the code out of the four sources the page runs, each between two
 * anchors. An anchor that no longer matches throws, so the build fails instead
 * of showing a passage that drifted away from its source.
 *
 * Every line of code that no part claims is what the language needs on top of
 * the law (declarations, entities, XML structure). The page shows those too,
 * and counts them, because that difference is the point of the comparison.
 */
import { read } from '~/lib/corpus';
import catala from '~/comparison/zorgtoeslag/zorgtoeslag.catala_en?raw';
import openfisca from '~/comparison/zorgtoeslag/zorgtoeslag_openfisca.py?raw';
import legalruleml from '~/comparison/zorgtoeslag/zorgtoeslag.lrml.xml?raw';
import regelwerk from '~/comparison/zorgtoeslag/zorgtoeslag.yaml?raw';

export const LAW_FILE = 'corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml';

export type LanguageKey = 'regelrecht' | 'catala' | 'openfisca' | 'legalruleml';

export const LANGUAGES: { key: LanguageKey; name: string; grammar: string; source: string; file: string }[] = [
  { key: 'regelrecht', name: 'RegelRecht', grammar: 'yaml', source: regelwerk, file: 'zorgtoeslag.yaml' },
  { key: 'catala', name: 'Catala', grammar: '', source: catala, file: 'zorgtoeslag.catala_en' },
  { key: 'openfisca', name: 'OpenFisca', grammar: 'python', source: openfisca, file: 'zorgtoeslag_openfisca.py' },
  { key: 'legalruleml', name: 'LegalRuleML', grammar: 'xml', source: legalruleml, file: 'zorgtoeslag.lrml.xml' },
];

/**
 * A run of lines, from the first that contains `from` to the first after it
 * that contains `to`; with `past`, the first `to` after the line containing
 * `past`, for an ending that also occurs earlier in the range.
 */
type Range = { from: string; to: string; past?: string };

type Part = {
  key: string;
  title: string;
  /** Where in the statute, as a reader would cite it. */
  cite: string;
  /**
   * The statute's words, each between two anchors in the article text. `then`
   * continues the same paragraph further on, with what lies between left out
   * and marked […].
   */
  law: { article: string; from: string; to: string; then?: { from: string; to: string } }[];
  /** The same words in English. Our translation: only the Dutch text is law. */
  english: string;
  /** Per language the ranges that carry this part out; none means the language leaves it out. */
  code: Partial<Record<LanguageKey, Range[]>>;
  /** Said under the row when a language has no lines for it. */
  absent?: Partial<Record<LanguageKey, string>>;
};

const PARTS: Part[] = [
  {
    key: 'drempelinkomen',
    title: 'Drempelinkomen',
    cite: 'Article 1(f)',
    law: [{ article: '1', from: 'f. drempelinkomen:', to: 'bedrag per maand;' }],
    english:
      'f. drempelinkomen (threshold income): 108% of twelve times the monthly amount referred to in article 8(1)(b) of the Minimum Wage and Minimum Holiday Allowance Act, as it applies in January of the calculation year;',
    code: {
      regelrecht: [{ from: 'drempelinkomen:', to: 'unit: eurocent' }],
      catala: [{ from: 'definition drempelinkomen equals', to: 'definition drempelinkomen equals' }],
      openfisca: [{ from: '"drempelinkomen": {', to: '"values": {"2025-01-01": 28200.96}' }],
      legalruleml: [{ from: '<lrml:FactualStatement key="drempelinkomen">', to: '</lrml:FactualStatement>' }],
    },
  },
  {
    key: 'normpremie',
    title: 'Normpremie',
    cite: 'Article 2(2) and (3)',
    law: [
      { article: '2', from: '2. De normpremie bedraagt', to: 'drempelinkomen te boven gaat.' },
      {
        article: '2',
        from: '3. De percentages worden',
        to: '3. De percentages worden',
        then: { from: 'voor een verzekerde zonder partner op', to: 'boven het drempelinkomen uitgaat.' },
      },
    ],
    english:
      '2. The normpremie is a percentage of the drempelinkomen in the calculation year, plus a percentage of the insured person\'s toetsingsinkomen (assessed income) in that year in so far as it exceeds the drempelinkomen. 3. The percentages are […] for an insured person without a partner 1.896% of the drempelinkomen, plus 13.700% of the toetsingsinkomen in so far as it exceeds the drempelinkomen.',
    code: {
      regelrecht: [
        { from: 'percentage_drempelinkomen:', to: 'unit: ratio' },
        { from: 'percentage_toetsingsinkomen:', to: 'unit: ratio' },
        { from: '- output: normpremie', to: '- $drempelinkomen', past: '- $toetsingsinkomen' },
      ],
      catala: [{ from: 'definition normpremie equals', to: 'else $0)' }],
      openfisca: [
        { from: '"percentage_drempelinkomen_alleenstaande": {', to: '},' },
        { from: '"percentage_toetsingsinkomen": {', to: '},' },
        { from: 'def formula(persoon, period, parameters):', to: '+ p.percentage_toetsingsinkomen * boven_drempel' },
      ],
      legalruleml: [{ from: '<lrml:ConstitutiveStatement key="normpremie">', to: '</lrml:ConstitutiveStatement>' }],
    },
  },
  {
    key: 'aanspraak',
    title: 'Entitlement to the difference',
    cite: 'Article 2(1)',
    law: [{ article: '2', from: '1. Indien de normpremie', to: 'ter grootte van dat verschil.' }],
    english:
      '1. If the normpremie for an insured person in the calculation year is lower than the standaardpremie in that year, the insured person is entitled to a healthcare allowance equal to the difference.',
    code: {
      regelrecht: [{ from: '- output: hoogte_zorgtoeslag', to: '- $normpremie' }],
      catala: [{ from: 'definition hoogte_zorgtoeslag equals', to: 'else $0' }],
      openfisca: [{ from: 'standaardpremie = parameters(period)', to: 'return (standaardpremie - persoon("normpremie", period))' }],
      legalruleml: [{ from: '<lrml:PrescriptiveStatement key="aanspraak">', to: '</lrml:PrescriptiveStatement>' }],
    },
  },
  {
    key: 'standaardpremie',
    title: 'Standaardpremie',
    cite: 'Article 1(g) and article 4',
    law: [{ article: '1', from: 'g. de standaardpremie:', to: 'vastgestelde bedrag;' }],
    english: 'g. the standaardpremie (standard premium): the amount set on the basis of article 4;',
    code: {
      regelrecht: [{ from: 'standaardpremie:', to: 'unit: eurocent' }],
      catala: [{ from: '-- standaardpremie:', to: '-- standaardpremie:' }],
      openfisca: [{ from: '"standaardpremie": {', to: '"values": {"2025-01-01": 2112.00}' }],
    },
    absent: {
      legalruleml: 'Names standaardpremie as a relation and leaves its value to another source.',
    },
  },
];

/*
 * Lines that only start a computation: Catala's one-case scope and OpenFisca's
 * curve function. They are part of each file but not of the law or of what the
 * language needs to state it, and the RegelRecht equivalent lives in the
 * page's JavaScript, so none of them is counted. A line in here that a part of
 * the law claims (Catala's standaardpremie) still counts for that part.
 */
const HARNESS: Partial<Record<LanguageKey, Range[]>> = {
  catala: [{ from: 'declaration scope Case:', to: '}).hoogte_zorgtoeslag' }],
  openfisca: [{ from: 'def curve(', to: '}', past: 'calculate("hoogte_zorgtoeslag"' }],
};

const squash = (s: string) => s.replace(/\s+/g, ' ').trim();

/** The text of one article in the corpus regelwerk, with its line breaks folded away. */
function articleText(file: string, number: string): string {
  const text = read(file);
  const start = text.indexOf(`- number: '${number}'`);
  if (start < 0) throw new Error(`${file}: no article ${number}`);
  const next = text.indexOf('- number:', start + 1);
  return squash(text.slice(start, next < 0 ? undefined : next));
}

function between(haystack: string, from: string, to: string, where: string): string {
  const a = haystack.indexOf(from);
  if (a < 0) throw new Error(`rosetta: "${from}" not found in ${where}`);
  const b = haystack.indexOf(to, a);
  if (b < 0) throw new Error(`rosetta: "${to}" not found after "${from}" in ${where}`);
  return haystack.slice(a, b + to.length);
}

/** Line numbers (0-based, inclusive) of a range in a source. */
function lines(source: string, range: Range, where: string): [number, number] {
  const all = source.split('\n');
  const a = all.findIndex((l) => l.includes(range.from));
  if (a < 0) throw new Error(`rosetta: "${range.from}" not found in ${where}`);
  let b = a;
  if (range.past) {
    while (b < all.length && !all[b].includes(range.past)) b += 1;
  }
  while (b < all.length && !all[b].includes(range.to)) b += 1;
  if (b >= all.length) throw new Error(`rosetta: "${range.to}" not found after "${range.from}" in ${where}`);
  return [a, b];
}

function dedent(block: string[]): string {
  const indent = Math.min(...block.filter((l) => l.trim()).map((l) => l.length - l.trimStart().length));
  return block.map((l) => l.slice(indent)).join('\n');
}

const COMMENT: Record<LanguageKey, RegExp> = {
  regelrecht: /^\s*(#|---\s*$)/,
  catala: /^\s*#/,
  openfisca: /^\s*#/,
  legalruleml: /^\s*<!--|^\s*-->|^\s*<\?xml/,
};

/** Lines that are code: not blank, not a comment, not Catala's prose or fences. */
function codeLines(lang: LanguageKey, source: string): boolean[] {
  const all = source.split('\n');
  const out = all.map((l) => l.trim() !== '' && !COMMENT[lang].test(l));
  if (lang === 'catala') {
    let inCode = false;
    all.forEach((l, i) => {
      if (/^```/.test(l)) {
        inCode = l.startsWith('```catala');
        out[i] = false;
      } else if (!inCode) out[i] = false;
    });
  }
  if (lang === 'legalruleml') {
    let inComment = false;
    all.forEach((l, i) => {
      if (l.includes('<!--')) inComment = !l.includes('-->');
      else if (inComment) {
        out[i] = false;
        if (l.includes('-->')) inComment = false;
      }
    });
  }
  if (lang === 'regelrecht') {
    // The statute's text, copied into the regelwerk under `text:`, is the law
    // itself, not code; like Catala's prose it is not counted.
    let indent = -1;
    all.forEach((l, i) => {
      const m = l.match(/^(\s*)text: [>|]/);
      if (m) {
        indent = m[1].length;
        out[i] = false;
      } else if (indent >= 0 && (l.trim() === '' || l.length - l.trimStart().length > indent)) out[i] = false;
      else indent = -1;
    });
  }
  if (lang === 'openfisca') {
    // The module docstring and function docstrings are prose.
    let inDoc = false;
    all.forEach((l, i) => {
      const quotes = (l.match(/"""/g) ?? []).length;
      if (inDoc || quotes > 0) out[i] = false;
      if (quotes === 1) inDoc = !inDoc;
    });
  }
  return out;
}

export type RosettaCell = { lang: LanguageKey; snippet: string | null; absent?: string; lines: number };
export type RosettaRow = { key: string; title: string; cite: string; law: string[]; english: string; cells: RosettaCell[] };
export type LanguageCount = { lang: LanguageKey; name: string; code: number; law: number; harness: number; own: string };

export function rosetta(): { rows: RosettaRow[]; counts: LanguageCount[]; lawUrl: string } {
  const claimed = new Map<LanguageKey, Set<number>>(LANGUAGES.map((l) => [l.key, new Set<number>()]));
  const rows = PARTS.map((part) => ({
    key: part.key,
    title: part.title,
    english: part.english,
    cite: part.cite,
    law: part.law.map((q) => {
      const text = articleText(LAW_FILE, q.article);
      const where = `${LAW_FILE} article ${q.article}`;
      const first = between(text, q.from, q.to, where);
      return q.then ? `${first} […] ${between(text.slice(text.indexOf(first) + first.length), q.then.from, q.then.to, where)}` : first;
    }),
    cells: LANGUAGES.map(({ key, source, file }) => {
      const ranges = part.code[key];
      if (!ranges) return { lang: key, snippet: null, absent: part.absent?.[key], lines: 0 };
      const all = source.split('\n');
      const isCode = codeLines(key, source);
      const pieces = ranges.map((r) => {
        const [a, b] = lines(source, r, file);
        for (let i = a; i <= b; i += 1) if (isCode[i]) claimed.get(key)?.add(i);
        return dedent(all.slice(a, b + 1));
      });
      const count = ranges.reduce((n, r) => {
        const [a, b] = lines(source, r, file);
        return n + isCode.slice(a, b + 1).filter(Boolean).length;
      }, 0);
      return { lang: key, snippet: pieces.join('\n…\n'), lines: count };
    }),
  }));

  const counts = LANGUAGES.map(({ key, name, source, file }) => {
    const isCode = codeLines(key, source);
    const all = source.split('\n');
    const mine = claimed.get(key) ?? new Set<number>();
    const harness = new Set<number>();
    for (const r of HARNESS[key] ?? []) {
      const [a, b] = lines(source, r, file);
      for (let i = a; i <= b; i += 1) if (isCode[i] && !mine.has(i)) harness.add(i);
    }
    // Consecutive unclaimed lines stay together; a gap becomes one "…". They
    // keep their indentation, so nesting still reads.
    const groups: string[][] = [];
    let last = -2;
    all.forEach((l, i) => {
      if (!isCode[i] || mine.has(i) || harness.has(i)) return;
      if (i !== last + 1 || !groups.length) groups.push([]);
      groups[groups.length - 1].push(l);
      last = i;
    });
    return {
      lang: key,
      name,
      code: isCode.filter(Boolean).length - harness.size,
      law: mine.size,
      harness: harness.size,
      own: groups.map((g) => g.join('\n')).join('\n…\n'),
    };
  });

  const lawUrl = read(LAW_FILE).match(/^url: (\S+)/m)?.[1];
  if (!lawUrl) throw new Error(`${LAW_FILE}: no url`);
  return { rows, counts, lawUrl };
}

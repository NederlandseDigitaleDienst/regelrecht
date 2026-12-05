/*
 * The differences that matter between the four versions of article 2 on
 * /concepts/other-languages-line-by-line, one row per question a reader would ask.
 *
 * Every cell says what the language does and, where a line shows it, quotes
 * that line from the source the page runs. The quote is looked up, not copied:
 * a line that is no longer in the source fails the build, so the table cannot
 * claim something the code stopped doing.
 */
import { LANGUAGES, type LanguageKey } from '~/comparison/rosetta';

type Cell = {
  /** What this language does, in a sentence. */
  says: string;
  /** A substring of the line in the source that shows it; the whole line is quoted. */
  line?: string;
};

type Row = {
  key: string;
  question: string;
  /** Why the difference matters, for a reader who has to pick or review. */
  matters: string;
  /** The languages that stand apart from the others on this row. */
  apart?: LanguageKey[];
  cells: Record<LanguageKey, Cell>;
};

const ROWS: Row[] = [
  {
    key: 'article',
    question: 'What article 2(1) is',
    matters:
      'The statute grants an entitlement: "heeft de verzekerde aanspraak op". Only LegalRuleML records that it is a right and whose it is. The other three compute the amount and leave the right unsaid.',
    apart: ['legalruleml'],
    cells: {
      regelrecht: { says: 'An amount: an output of the article.', line: '- name: hoogte_zorgtoeslag' },
      catala: { says: 'An amount: an output of the scope.', line: 'output hoogte_zorgtoeslag content money' },
      openfisca: { says: 'An amount: a variable per person.', line: 'class hoogte_zorgtoeslag(Variable):' },
      legalruleml: { says: 'A right of the insured person, of which the amount is the content.', line: '<lrml:PrescriptiveStatement key="aanspraak">' },
    },
  },
  {
    key: 'money',
    question: 'How money is counted',
    matters:
      'Three different arithmetics. On this article they still agree to the cent for every income this page computes, but nothing in the languages guarantees that for the next article.',
    cells: {
      regelrecht: { says: 'Whole eurocents, typed as an amount; rounded once, where the regelwerk says.', line: 'unit: eurocent' },
      catala: { says: 'A money type: every product of money and a rate is rounded to the cent.', line: 'input toetsingsinkomen content money' },
      openfisca: { says: 'A floating-point number in euro, stored as 32 bits.', line: 'value_type = float' },
      legalruleml: { says: 'A decimal. Rounding is left to whoever executes it.', line: 'xsi:type="xsd:decimal"' },
    },
  },
  {
    key: 'time',
    question: 'When it applies',
    matters:
      'The zorgtoeslag changes every year. Where the date lives decides whether 2024 and 2025 can be computed side by side, and whether a reader can see which text a result rests on.',
    apart: ['catala', 'legalruleml'],
    cells: {
      regelrecht: { says: 'The regelwerk has a date it applies from; next year is a new version beside it.', line: "valid_from: '2025-01-01'" },
      catala: { says: 'No dates in the program. Another year is another program, or another input.' },
      openfisca: { says: 'Every parameter carries the date it applies from.', line: '"values": {"2025-01-01": 28200.96}' },
      legalruleml: { says: 'Can carry temporal annotations; this version has none.' },
    },
  },
  {
    key: 'text',
    question: "Where the statute's words are",
    matters:
      'A reviewer checks a rule against the text it claims to follow. That is quick where the text sits next to the rule and slow where it has to be looked up.',
    cells: {
      regelrecht: { says: 'In the regelwerk, per article, with a link to the text in force.', line: 'url: https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel2' },
      catala: { says: 'Prose between the code blocks of the same file. Here an English paraphrase.', line: 'Article 2(1): an insured person whose normpremie is lower than the' },
      openfisca: { says: 'Labels and comments. The model has no field for the text.', line: 'label = "Zorgtoeslag, article 2(1)"' },
      legalruleml: { says: 'A list of sources by URL. This version does not yet tie each statement to one.', line: 'sameAs="https://wetten.overheid.nl/BWBR0018451/2025-01-01#Artikel2"/>' },
    },
  },
  {
    key: 'delegation',
    question: 'Who sets the standaardpremie',
    matters:
      'Article 4 leaves the amount to the minister. A version that writes the number in has to be edited when the minister publishes a new one; the section on layering below is about this.',
    cells: {
      regelrecht: { says: 'A value in this regelwerk. In the corpus an open term, filled by the ministerial regeling that says it implements article 4.', line: 'value: 211200' },
      catala: { says: 'An input of the scope: whoever calls it provides the amount.', line: 'input standaardpremie content money' },
      openfisca: { says: 'A dated parameter in the model.', line: '"values": {"2025-01-01": 2112.00}' },
      legalruleml: { says: 'Named as a relation. The value comes from another source.', line: '<ruleml:Rel iri="#standaardpremie"/>' },
    },
  },
  {
    key: 'positive',
    question: '"Voor zover dat boven het drempelinkomen uitgaat"',
    matters:
      'The same idea in four notations. This is where the languages differ least, and it is most of what a side-by-side view of code shows.',
    cells: {
      regelrecht: { says: 'The larger of zero and the difference.', line: 'operation: MAX' },
      catala: { says: 'A condition, with zero otherwise.', line: '(if toetsingsinkomen > drempelinkomen' },
      openfisca: { says: 'The difference, clipped at zero.', line: '.clip(min=0)' },
      legalruleml: { says: 'The larger of zero and the difference.', line: 'xpath-functions#max' },
    },
  },
  {
    key: 'runs',
    question: 'Does it run',
    matters: 'Three of the four compute the curve on this page. LegalRuleML is meant for exchanging and annotating rules, not for executing them.',
    apart: ['legalruleml'],
    cells: {
      regelrecht: { says: 'Yes: the RegelRecht engine, here compiled to WebAssembly.' },
      catala: { says: "Yes: Catala's own interpreter, here compiled to JavaScript." },
      openfisca: { says: 'Yes: OpenFisca Core in Python, here in Pyodide.' },
      legalruleml: { says: 'No. There is no interpreter.' },
    },
  },
];

export type DifferenceCell = { lang: LanguageKey; name: string; grammar: string; says: string; quote?: string; apart: boolean };
export type DifferenceRow = { key: string; question: string; matters: string; cells: DifferenceCell[] };

export function differences(): DifferenceRow[] {
  return ROWS.map((row) => ({
    key: row.key,
    question: row.question,
    matters: row.matters,
    cells: LANGUAGES.map(({ key, name, grammar, source, file }) => {
      const cell = row.cells[key];
      let quote: string | undefined;
      if (cell.line) {
        const found = source.split('\n').find((l) => l.includes(cell.line as string));
        if (!found) throw new Error(`differences: "${cell.line}" not found in ${file} (row ${row.key})`);
        quote = found.trim();
      }
      return { lang: key, name, grammar, says: cell.says, quote, apart: row.apart?.includes(key) ?? false };
    }),
  }));
}

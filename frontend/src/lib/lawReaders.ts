/**
 * Who reads a regelwerk from other laws: the answer of
 * `GET .../corpus/laws/{law_id}/consumers`, and what of it concerns one
 * article. Shown in the enrich sheet, so that whoever asks for an enrichment
 * sees which articles elsewhere depend on the result.
 */
import { articleReference } from './articleLabel';

/** How an article elsewhere reaches into the regelwerk (LawBindingKind in the corpus crate). */
export type ReaderKind =
  | 'source_output'
  | 'source_article'
  | 'source_projection'
  | 'implements'
  | 'overrides';

/** One article elsewhere that reaches into the regelwerk. */
export interface LawReader {
  law_id: string;
  article: string;
  /** An output name or an open term; empty when the reader names an article as a whole. */
  target: string;
  /** The article of this regelwerk the reader names, when it names one. */
  target_article?: string | null;
  kind: ReaderKind | string;
}

export interface LawReaders {
  consumers: LawReader[];
  /** False when part of the traject could not be read: the list may miss readers. */
  complete: boolean;
}

/** What the model of an article offers to a reader. */
interface ArticleModel {
  outputs: Set<string>;
  openTerms: Set<string>;
}

function names(list: unknown, key: string): Set<string> {
  if (!Array.isArray(list)) return new Set();
  return new Set(
    list
      .map((item: unknown) => (item && typeof item === 'object' ? (item as Record<string, unknown>)[key] : null))
      .filter((name): name is string => typeof name === 'string'),
  );
}

function modelOf(machineReadable: unknown): ArticleModel {
  const mr = machineReadable && typeof machineReadable === 'object' ? (machineReadable as Record<string, unknown>) : {};
  const execution = mr.execution && typeof mr.execution === 'object' ? (mr.execution as Record<string, unknown>) : {};
  return { outputs: names(execution.output, 'name'), openTerms: names(mr.open_terms, 'id') };
}

/** Whether entry `number` is article `wanted` or one of its entries (`2.1` under `2`). */
function isArticle(number: string, wanted: string): boolean {
  return number === wanted || number.startsWith(`${wanted}.`) || wanted.startsWith(`${number}.`);
}

/**
 * The readers that concern one article: those that name it, and those that
 * name no article and read something its model declares.
 */
export function readersOfArticle(readers: LawReader[], articleNumber: string, machineReadable: unknown): LawReader[] {
  const model = modelOf(machineReadable);
  return readers.filter((reader) => {
    if (reader.target_article) return isArticle(articleNumber, reader.target_article);
    return reader.kind === 'implements' ? model.openTerms.has(reader.target) : model.outputs.has(reader.target);
  });
}

/** What a reader does, as a line under its law and article. Names the
 *  article it reaches, because the list also stands under a whole regelwerk,
 *  where no article is "this" one. */
export function readerAction(reader: LawReader): string {
  const ofArticle = reader.target_article ? ` van ${articleReference(reader.target_article)}` : '';
  switch (reader.kind) {
    case 'source_output':
      return `Leest de uitkomst ${reader.target}`;
    case 'source_article':
      return reader.target
        ? `Leest de uitkomst ${reader.target}${ofArticle}`
        : `Gebruikt het besluit${ofArticle}`;
    case 'source_projection':
      return `Leest de projectie${ofArticle}`;
    case 'implements':
      return `Vult de open term ${reader.target}${ofArticle} in`;
    case 'overrides':
      return `Vervangt de uitkomst ${reader.target}${ofArticle}`;
    default:
      return 'Verwijst naar dit regelwerk';
  }
}

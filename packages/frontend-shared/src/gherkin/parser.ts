/**
 * Gherkin parser - wraps @cucumber/gherkin to produce a simplified AST.
 *
 * Returns { feature, scenarios[] } where each scenario has steps[]
 * and optional dataTables.
 */
import * as Gherkin from '@cucumber/gherkin';
import * as Messages from '@cucumber/messages';

/** A step in the runner's simplified form. */
export interface Step {
  keyword: string;
  text: string;
  dataTable?: string[][];
  docString?: string;
}

export interface Scenario {
  name: string;
  tags: string[];
  steps: Step[];
  /** Comment lines above the scenario (and its tags), `#` included; absent without any. */
  leadingComments?: string[];
  /** Comment lines inside the scenario, wherever they stand; absent without any. */
  comments?: string[];
}

export interface ParsedFeature {
  feature: string;
  background: Step[] | null;
  scenarios: Scenario[];
  /** Comment lines above `Feature:`; absent without any. */
  headerComments?: string[];
  /** Comment lines above and inside the background; absent without any. */
  backgroundComments?: string[];
  /** Comment lines after the last step of the file; absent without any. */
  trailingComments?: string[];
}

/** Parse a .feature text into a structured object. */
export function parseFeature(featureText: string): ParsedFeature {
  const uuidFn = Messages.IdGenerator.uuid();
  const builder = new Gherkin.AstBuilder(uuidFn);
  const matcher = new Gherkin.GherkinClassicTokenMatcher();
  const parser = new Gherkin.Parser(builder, matcher);

  const gherkinDocument = parser.parse(featureText);
  const feature = gherkinDocument.feature;

  if (!feature) {
    return { feature: '', background: null, scenarios: [] };
  }

  let background: Step[] | null = null;
  const scenarios: Scenario[] = [];

  for (const child of feature.children) {
    if (child.background) {
      background = child.background.steps.map(mapStep);
    }
    if (child.scenario) {
      scenarios.push({
        name: child.scenario.name,
        tags: child.scenario.tags.map((t) => t.name),
        steps: child.scenario.steps.map(mapStep),
      });
    }
  }

  const parsed: ParsedFeature = {
    feature: feature.name,
    background,
    scenarios,
  };
  placeComments(parsed, gherkinDocument.comments, feature);
  return parsed;
}

/** The last line a step takes, its table and doc string included. */
function lastLineOf(step: Messages.Step): number {
  const table = step.dataTable?.rows.at(-1)?.location.line ?? 0;
  const doc = step.docString ? step.docString.location.line + step.docString.content.split('\n').length + 1 : 0;
  return Math.max(step.location.line, table, doc);
}

/**
 * Give every comment the place it is written back to. A comment belongs to the
 * section it stands in. Between two sections the indentation says which: one
 * deeper than the title above belongs to that section, any other to the next.
 */
function placeComments(
  parsed: ParsedFeature,
  comments: readonly Messages.Comment[],
  feature: Messages.Feature,
): void {
  if (comments.length === 0) return;
  const sections: { start: number; title: number; indent: number; end: number; scenario: Scenario | null }[] = [];
  let next = 0;
  for (const child of feature.children) {
    const node = child.background ?? child.scenario;
    if (!node) continue;
    const last = node.steps.at(-1);
    sections.push({
      // A scenario starts at its first tag.
      start: Math.min(node.location.line, ...(child.scenario?.tags ?? []).map((t) => t.location.line)),
      title: node.location.line,
      indent: (node.location.column ?? 1) - 1,
      end: last ? lastLineOf(last) : node.location.line,
      scenario: child.scenario ? parsed.scenarios[next++] ?? null : null,
    });
  }
  for (const { location, text } of comments) {
    const line = text.trim();
    if (location.line < feature.location.line) {
      (parsed.headerComments ??= []).push(line);
      continue;
    }
    // The parser gives the whole line, its indentation included.
    const indent = (location.column ?? 1) - 1 + text.search(/\S/);
    const above = sections.filter((s) => s.start < location.line).at(-1);
    const inside = above && (location.line < above.end || indent > above.indent);
    const section = inside ? above : sections.find((s) => s.start > location.line);
    if (!section) (parsed.trailingComments ??= []).push(line);
    else if (!section.scenario) (parsed.backgroundComments ??= []).push(line);
    else if (inside && location.line > section.title) (section.scenario.comments ??= []).push(line);
    else (section.scenario.leadingComments ??= []).push(line);
  }
}

/**
 * Map a Gherkin step AST node to our simplified step format.
 */
function mapStep(step: Messages.Step): Step {
  const result: Step = {
    keyword: step.keyword.trim(),
    text: step.text,
  };

  if (step.dataTable) {
    result.dataTable = step.dataTable.rows.map((row) =>
      row.cells.map((cell) => cell.value),
    );
  }

  if (step.docString) {
    result.docString = step.docString.content;
  }

  return result;
}

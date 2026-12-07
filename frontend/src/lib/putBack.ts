/**
 * putBack - what a review task says about entries the enrichment changed
 * outside its request.
 *
 * A run asked for article 4 that also rewrites article 3 has that change put
 * back: nobody asked for it, so nobody would review it. The proposal for
 * article 3 is kept on the server and handed as a draft to the run that is
 * later asked for article 3. The task carries the numbers (`put_back`, and in
 * `put_back_kept` the ones a proposal was kept for), so
 * the reviewer of article 4 hears that the run wanted more, and can ask for
 * the articles together: one run that may change all of them, which is how a
 * disagreement between them gets resolved in one proposal.
 */
import type { Task } from './taskCategories';

/** The most articles one request takes (MAX_REQUEST_ARTICLES in the editor API). */
const MAX_REQUEST_ARTICLES = 15;

const list = new Intl.ListFormat('nl', { type: 'conjunction' });

/** "artikel 3" or "artikelen 3 en 5". */
function named(articles: string[]): string {
  return `${articles.length === 1 ? 'artikel' : 'artikelen'} ${list.format(articles)}`;
}

/** The entries of the task's run that were put back; empty when there are none. */
export function putBackEntries(task: Task | null | undefined): string[] {
  const entries = task?.payload?.put_back;
  return Array.isArray(entries) ? entries.filter((entry) => typeof entry === 'string' && entry !== '') : [];
}

/** What the details of the task say about them; null when nothing was put back. */
export function putBackNotice(task: Task | null | undefined): { text: string; supportingText: string } | null {
  const entries = putBackEntries(task);
  if (entries.length === 0) return null;
  // Not every entry has a proposal to keep: the run may have removed it or
  // left it without a model. The notice only promises what the server kept.
  const reported = task?.payload?.put_back_kept;
  const kept = Array.isArray(reported) ? entries.filter((entry) => reported.includes(entry)) : [];
  const putBack = 'Dat viel buiten de aanvraag en is teruggezet.';
  return {
    text: `De verrijking wilde ook ${named(entries)} wijzigen`,
    supportingText: kept.length === 0
      ? putBack
      : `${putBack} Het voorstel voor ${named(kept)} is bewaard en gaat als concept mee bij een `
        + 'volgende verrijking daarvan.',
  };
}

/**
 * The articles to ask for together: the task's own article and the ones put
 * back. Null when the task is for a whole regelwerk (the run could already
 * change everything it walked), when nothing was put back, or when it would
 * be more than one request takes.
 */
export function togetherRequest(task: Task | null | undefined): string[] | null {
  const own = task?.payload?.article;
  const entries = putBackEntries(task);
  if (own == null || own === '' || entries.length === 0) return null;
  const articles = [...new Set([String(own), ...entries])];
  return articles.length <= MAX_REQUEST_ARTICLES ? articles : null;
}

/** The label of the action that asks for them. */
export function togetherLabel(articles: string[]): string {
  return `Verrijk ${named(articles)} samen`;
}

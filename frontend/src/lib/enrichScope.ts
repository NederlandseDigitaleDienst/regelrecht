/**
 * Which articles a running enrichment is busy with.
 *
 * Runs on different articles of one regelwerk go side by side; a run for the
 * whole regelwerk, or one that shares an article, has to wait. The editor-api
 * decides that (`Scope::overlap` in the pipeline); this is the same rule, so
 * the pane offers "Verrijken" exactly where a request would be taken.
 */

/** Whether `inner` is `outer` or an entry the harvest hung under it: `69.1` under `69`, not `690`. */
function nested(inner: string, outer: string): boolean {
  return inner === outer || inner.startsWith(`${outer}.`);
}

/**
 * Whether a run asked for `runArticles` touches `article`. Null, undefined or
 * an empty list is a run for the whole regelwerk, which touches every article.
 */
export function runTouchesArticle(
  runArticles: readonly string[] | null | undefined,
  article: string | number | null | undefined,
): boolean {
  if (!runArticles || runArticles.length === 0) return true;
  if (article == null || article === '') return false;
  const here = String(article);
  return runArticles.some((a) => nested(here, a) || nested(a, here));
}

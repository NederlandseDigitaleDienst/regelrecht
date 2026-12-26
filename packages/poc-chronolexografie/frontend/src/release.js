/**
 * Sources on an engine release: a source with `engine` in pocs/registry.yaml
 * does not run in this app but in the app of that release, which the portal
 * serves at `<base>/<engine>/`. This app does not load such a source. It only
 * sends an address that names one of its cases on to the other app, so a link
 * from before the source chose its release still opens the case.
 */
import { bronLijst, haalEenBron } from './api.js';
import { routePath } from './route.js';

/** The path of the app of release `engine`, under the base of this app. */
export const releaseBase = (engine, base) => `${base}${engine}/`;

/** The releases in a list from `bronLijst`, each `{ engine, namen }` with the names of its sources. */
export function releases(lijst = []) {
  const uit = new Map();
  for (const { naam, engine } of lijst) {
    if (engine) uit.set(engine, [...(uit.get(engine) ?? []), naam]);
  }
  return [...uit].map(([engine, namen]) => ({ engine, namen }));
}

/**
 * Where a case this app does not have lives: `{ path }` in the app of a
 * release, with `scenario` a slug from the address, or `{ path: null, weg }`
 * with the names of the sources that could not be read. A case is the file
 * `casussen/<id>.yaml` of its source.
 */
export async function caseOnRelease(casus, scenario, base) {
  const vast = (await bronLijst()).filter((b) => b.engine);
  const bronnen = await Promise.all(vast.map(({ naam }) => haalEenBron(naam)));
  const i = bronnen.findIndex((b) => b.bestanden && Object.hasOwn(b.bestanden, `casussen/${casus}.yaml`));
  if (i >= 0) return { path: routePath(releaseBase(vast[i].engine, base), casus, scenario), weg: [] };
  return { path: null, weg: bronnen.filter((b) => b.fout).map((b) => b.naam) };
}

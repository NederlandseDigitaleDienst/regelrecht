/**
 * A source with `engine` in the list of the portal runs in the app of that
 * engine release, served at `<base>/<engine>/`, and not in this app. An address
 * that names one of its cases is sent on. The portal sends it back once the
 * source runs here (`moved` in packages/poc-portal/src/app.rs).
 */
import { bronLijst, bronPad } from './api.js';
import { haalBronnen } from './bronnen.js';
import { routePath } from './route.js';

/** The path of `casus` in the app of a release, or undefined; `scenario` is a slug or null. */
export async function pathOnRelease(casus, scenario, base) {
  const pinned = (await bronLijst()).filter((b) => b.engine);
  const bronnen = await haalBronnen(pinned, bronPad);
  const i = bronnen.findIndex((b) => b.bestanden?.[`casussen/${casus}.yaml`] !== undefined);
  return pinned[i] && routePath(`${base}${pinned[i].engine}/`, casus, scenario);
}

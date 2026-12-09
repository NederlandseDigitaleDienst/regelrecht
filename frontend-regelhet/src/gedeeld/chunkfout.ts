// Recovery from a screen whose script a new build replaced, shared by the
// router of the combined build and the router of the citizen's entry.

import type { Router } from 'vue-router';

/** Where the path of a reload after a missing script waits, so a second miss does not reload again. */
const HERLADEN = 'regelhet-herladen';

/**
 * Whether `e` says a screen did not load because its script is gone: a new
 * build replaced it while this page was open. Each browser words it its own
 * way.
 */
export const isChunkfout = (e: unknown): boolean =>
  e instanceof TypeError &&
  /dynamically imported module|importing a module script failed/i.test(e.message);

/**
 * Load `pad` anew after the error `e`, once, when a script of the app is
 * gone: the page then gets the scripts of the new build. Whether it did.
 */
export function herstelNaChunkfout(
  e: unknown,
  pad: string,
  opslag: Pick<Storage, 'getItem' | 'setItem'>,
  laad: (pad: string) => void,
): boolean {
  if (!isChunkfout(e)) return false;
  try {
    // Missing after a reload as well: reloading again would not help.
    if (opslag.getItem(HERLADEN) === pad) return false;
    opslag.setItem(HERLADEN, pad);
  } catch {
    // Without storage it cannot tell a first miss from a second, so it does not loop.
    return false;
  }
  laad(pad);
  return true;
}

/**
 * Let `router` load the page anew once when a screen's script is gone, and
 * forget that reload after a navigation that succeeds.
 */
export function herstelChunks(router: Router): void {
  // `href`, not `fullPath`: the address in the browser, with the base of the build in front.
  router.onError((e, to) => herstelNaChunkfout(e, router.resolve(to).href, sessionStorage, (pad) => window.location.assign(pad)));
  router.afterEach((_to, _from, mislukt) => {
    if (mislukt) return;
    try {
      sessionStorage.removeItem(HERLADEN);
    } catch {
      // Without storage there is nothing to clear.
    }
  });
}

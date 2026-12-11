// The path the app is served under: `/` on its own, `/regelhet/gemeente/`
// behind the poc portal. A build for one path has it from Vite (POC_BASE in
// vite.config.ts). A build with a relative base (`POC_BASE=./`) serves any
// path: the server writes the path in front of its files and names it in a
// `<meta name="regelhet-basis">` (packages/regelhet/src/frontend.rs), and
// the app reads it from there. A path in a call to the server is a plain
// string the bundler never sees; every call goes through `basis` instead.

/** `pad`, an absolute path on the server such as `/api/ik`, under the base `base`. */
export function onder(base: string, pad: string): string {
  return base.replace(/\/+$/, '') + pad;
}

/**
 * The path the server named in the `<meta name="regelhet-basis">` of
 * `doc`, when it did; otherwise `bouw`, the base of the build.
 */
export function basisVan(doc: Document | undefined, bouw: string): string {
  const pad = doc?.querySelector('meta[name="regelhet-basis"]')?.getAttribute('content');
  return pad || bouw;
}

/** The path this app is served under. */
export const appBasis = (): string =>
  basisVan(typeof document === 'undefined' ? undefined : document, import.meta.env.BASE_URL);

/** `pad`, an absolute path on the server such as `/api/ik`, under the path of this app. */
export const basis = (pad: string): string => onder(appBasis(), pad);

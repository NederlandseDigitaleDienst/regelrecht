// The path the app is served under: `/` on its own, `/regelhet/` behind the
// poc portal. Vite rewrites what it bundles to that `base` (POC_BASE in
// vite.config.ts), but a path in a call to the server is a plain string the
// bundler never sees; every call goes through `basis` instead.

/** `pad`, an absolute path on the server such as `/api/ik`, under the base `base`. */
export function onder(base: string, pad: string): string {
  return base.replace(/\/+$/, '') + pad;
}

/** `pad`, an absolute path on the server such as `/api/ik`, under the base of this build. */
export const basis = (pad: string): string => onder(import.meta.env.BASE_URL, pad);

/**
 * The key of what this app keeps in `sessionStorage`. The portal serves the
 * app of an engine release on the same origin (release.js), and one app cannot
 * always read the game of the other. So the key carries the path the app was
 * built for. The app of engine-v0.3.0 is from before this and uses `naam`
 * alone.
 */
export const opslagSleutel = (naam, base = import.meta.env.BASE_URL) => `${naam}:${base}`;

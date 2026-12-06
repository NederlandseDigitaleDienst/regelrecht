// The accent colour of the screens, as the server names it
// (REGELHET_ACCENT_COLOR, GET /api/uiterlijk): a theme of the NLDD design
// system. The design system recolours itself through `data-nldd-theme` on
// <html>; the themes themselves come from '@nldd/design-system/themes', which
// start.ts loads. Without an accent, or without an answer, the screens wear
// `donkerblauw` (STANDAARD_ACCENTKLEUR), not the design system's own green:
// this is the one place that default lives, and the colour is no reason to
// stop a screen.
// The same answer names the title of the bar (REGELHET_TITLE, or else the
// case's own `titel`), which the shell shows on every side of a process.
import { ref } from 'vue';
import { haal } from './http';

/** The theme the screens wear when the server names none, or does not answer. */
export const STANDAARD_ACCENTKLEUR = 'donkerblauw';

export interface Uiterlijk {
  /** A theme of the NLDD design system, or null for STANDAARD_ACCENTKLEUR. */
  accentkleur: string | null;
  /** The title of the bar. */
  titel?: string | null;
}

/** The title of the bar the server named, for the shell. */
export const titel = ref<string | null>(null);

/** Sets the theme `uiterlijk` names on `root`, or else the default. */
export function zetUiterlijk(uiterlijk: Uiterlijk, root: HTMLElement = document.documentElement): void {
  root.dataset.nlddTheme = uiterlijk.accentkleur || STANDAARD_ACCENTKLEUR;
  titel.value = uiterlijk.titel ?? null;
}

/** The latest request for the look: an earlier one that answers later counts for nothing. */
let vraag = 0;

/**
 * Asks the server how the screens look, and sets it. Only the answer to the
 * last request counts, and a failed one puts back the default title as well,
 * not only the colour.
 */
export async function laadUiterlijk(root: HTMLElement = document.documentElement): Promise<void> {
  const deze = ++vraag;
  try {
    const uiterlijk = await haal<Uiterlijk>('/api/uiterlijk');
    if (deze === vraag) zetUiterlijk(uiterlijk, root);
  } catch (e) {
    if (deze !== vraag) return;
    zetUiterlijk({ accentkleur: null }, root);
    console.warn('the accent colour could not be loaded; the screens wear the default', e);
  }
}

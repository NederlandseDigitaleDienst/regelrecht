// What the admin panel (BeheerView.vue) does with the panel of the parties:
// load it, and say for whom a fact the law requires of a party is.
import { ref } from 'vue';
import type { Ref } from 'vue';
import { kaalSchermveld } from '../gedeeld/formulier';
import { foutTekst } from '../gedeeld/http';
import { waardeTekst } from '../gedeeld/keten';
import type { Vormen } from '../gedeeld/types';
import { beheerApi } from './api';
import type { Partijen } from './api';

/**
 * The panel of the parties (`panel`), loaded beside what the back office
 * loads (`laad`); a failure goes to `fout`.
 */
export function usePartijen(laad: () => Promise<unknown>, fout: Ref<string>) {
  const panel = ref<Partijen | null>(null);
  async function laadAlles() {
    const [, p] = await Promise.all([laad(), beheerApi.partijen().catch((e: unknown) => foutTekst(e))]);
    if (typeof p === 'string') fout.value = p;
    else panel.value = p;
  }
  return { panel, laadAlles };
}

/**
 * For whom a fact the law requires is, in words: each value it takes from
 * the record it is required for (`given`), by its label.
 */
export function voorWie(gegeven: Record<string, unknown>, teksten: Vormen['teksten'] | undefined): string {
  return Object.entries(gegeven)
    .map(([veld, waarde]) => `${kaalSchermveld(veld, teksten).label} ${waardeTekst(waarde)}`)
    .join(', ');
}

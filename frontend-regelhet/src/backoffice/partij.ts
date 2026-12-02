// What the admin panel (BeheerView.vue) and the screen of an external party
// on a server of its own (PartijView.vue) both do with the panel of the
// parties: load it, and read the requests of a party with the fact that
// answers each.
import { ref } from 'vue';
import type { Ref } from 'vue';
import { kaalSchermveld } from '../gedeeld/formulier';
import { foutTekst } from '../gedeeld/http';
import { waardeTekst } from '../gedeeld/keten';
import type { Gram, Handeling, Vormen } from '../gedeeld/types';
import { beheerApi } from './api';
import type { OpenVerzoek, Partijen } from './api';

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

/** The fields of the answer `h` that the request `verzoek` holds, with the request's values. */
export function vastUit(verzoek: Gram, h: Handeling): Record<string, unknown> {
  return Object.fromEntries(h.velden.filter((v) => v.naam in (verzoek.fields ?? {})).map((v) => [v.naam, verzoek.fields?.[v.naam]]));
}

/** For whom a request is, in words: each field it fixes (`vast`), by its label. */
export function voorWie(vast: Record<string, unknown>, teksten: Vormen['teksten'] | undefined): string {
  return Object.entries(vast)
    .map(([veld, waarde]) => `${kaalSchermveld(veld, teksten).label} ${waardeTekst(waarde)}`)
    .join(', ');
}

/** The open requests among `handelingen`, each with the fact that answers it and the fields it already holds (`vast`). */
export function openVerzoeken(verzoeken: OpenVerzoek[], handelingen: Handeling[]) {
  return verzoeken.flatMap((v) => {
    const handeling = handelingen.find((h) => h.feit === v.antwoordfeit);
    return handeling ? [{ ...v, handeling, vast: vastUit(v.verzoek, handeling) }] : [];
  });
}

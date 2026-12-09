// Rows drawn as steps under each other, as the design system draws them: an
// `nldd-list` with an `nldd-step-cell` per row. What is done is past, the
// first row still to come is current and the rows after it are still ahead;
// the track runs from the first row to the last. Shared by the timeline of
// RegelHet and the confirmation after a submission (IndieningBevestiging.vue).

/** A row of what happens after a submission (IndieningBevestiging.vue): what happens, and who does it or when. */
export interface BevestigingStap {
  tekst: string;
  toelichting?: string;
  /** Whether it happened already, such as the receipt of the submission itself. */
  gedaan: boolean;
}

/** How far along a row is, as `nldd-step-cell` takes it in `status`. */
export type Stapstatus = 'past' | 'current' | 'future';

/** Where a row stands on the track, as `nldd-step-cell` takes it in `position`. */
export type Stappositie = 'first' | 'between' | 'last' | 'only';

/** Every row of `rijen` with its status and its place on the track, in the order given. */
export function opHetSpoor<T extends { gedaan: boolean }>(rijen: readonly T[]): (T & { status: Stapstatus; positie: Stappositie })[] {
  const eersteOpen = rijen.findIndex((r) => !r.gedaan);
  const n = rijen.length;
  return rijen.map((r, i) => ({
    ...r,
    status: r.gedaan ? 'past' : i === eersteOpen ? 'current' : 'future',
    positie: n === 1 ? 'only' : i === 0 ? 'first' : i === n - 1 ? 'last' : 'between',
  }));
}

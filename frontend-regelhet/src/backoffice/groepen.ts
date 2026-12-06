// A table of the executor's data shown per group of rows (`group` under
// `table` of the UI spec, Groepstabel.vue): which rows stand together, which
// columns show once per group and which per row, and the order of it all.
//
// The order is fixed, so a row is found where it was the last time:
// 1. the group the UI spec puts first (`first`), if it is there;
// 2. the groups that still hold a proposal to confirm, then the other groups,
//    each in the order the server gives their first row (the order in which
//    the rows first came into the chronicle);
// 3. within a group the proposals to confirm first, then the rows that are
//    kept, each in the server's order.
// A table without proposals has no rows to confirm, so its groups and rows
// keep the server's order, after the first group.
import { cel } from '../gedeeld/tabel';
import type { Gegevensrij, Tabelgroep, Tabelkolom } from '../gedeeld/types';

/** How many groups show before "Toon meer" when the UI spec does not say (`page`). */
export const GROEPEN_PER_PAGINA = 50;

/** One group of rows: the rows that hold the same values on `by`. */
export interface Rijgroep {
  /** What tells it from the other groups: its values on `by`, as text. */
  sleutel: string;
  /** Its rows, the proposals to confirm first; never empty. */
  rijen: Gegevensrij[];
}

/** The value of `veld` a row groups on: what it shows, or for a field that is no column what its record holds. */
const waarde = (r: Gegevensrij, veld: string) => cel(veld in r.waarden ? r.waarden[veld] : (r.te_bevestigen?.velden[veld] ?? r.velden[veld]));

const sleutelVan = (r: Gegevensrij, groep: Tabelgroep) => JSON.stringify(groep.by.map((v) => waarde(r, v)));

/** The columns of the table split in those of the group (left, once per group) and those of a row (right), each in the order of the table. */
export function groepKolommen(kols: Tabelkolom[], groep: Tabelgroep): { groep: Tabelkolom[]; regel: Tabelkolom[] } {
  const links = groep.columns?.length ? groep.columns : groep.by;
  return { groep: kols.filter((k) => links.includes(k.name)), regel: kols.filter((k) => !links.includes(k.name)) };
}

/** `rijen` per group, in the fixed order above. */
export function groepeer(rijen: Gegevensrij[], groep: Tabelgroep): Rijgroep[] {
  const per = new Map<string, Gegevensrij[]>();
  for (const r of rijen) {
    const s = sleutelVan(r, groep);
    per.set(s, [...(per.get(s) ?? []), r]);
  }
  const open = (r: Gegevensrij) => !!r.te_bevestigen;
  const groepen = [...per].map(([sleutel, rs]) => ({ sleutel, rijen: [...rs.filter(open), ...rs.filter((r) => !open(r))] }));
  const eerst = groep.first && Object.keys(groep.first).length ? JSON.stringify(groep.by.map((v) => (v in groep.first! ? cel(groep.first![v]) : null))) : null;
  // The first group matches on the fields `first` names; a field it leaves out matches any value.
  const isEerst = (g: Rijgroep) => {
    if (!eerst) return false;
    const eigen = JSON.parse(g.sleutel) as string[];
    return (JSON.parse(eerst) as (string | null)[]).every((w, i) => w === null || w === eigen[i]);
  };
  const rang = (g: Rijgroep) => (isEerst(g) ? 0 : g.rijen.some(open) ? 1 : 2);
  // A stable sort: within a rank the server's order stays.
  return groepen.map((g, i) => ({ g, i })).sort((a, b) => rang(a.g) - rang(b.g) || a.i - b.i).map(({ g }) => g);
}

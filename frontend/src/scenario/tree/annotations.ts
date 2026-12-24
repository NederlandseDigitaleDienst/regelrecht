/**
 * What people note on a scenario in the tree view: which value they call
 * crucial, and what they would change about the parameters. It lives in the feature file as comment lines below the
 * scenario's title, so no runner reads it and it never blocks a scenario:
 *
 *   # cruciaal [bsn 999993653] box3.spaargeld: net onder de grens
 *   # voorstel [wet_op_de_zorgtoeslag#3] ontbreekt: de peildatum; vindplaats: art. 5.2
 */

/** Who a value is about: the key column and value of its table row, or nobody. */
export interface Subject {
  keyField: string | null;
  keyValue: string | null;
}

export interface CrucialNote extends Subject {
  path: string;
  reason: string;
}

export const PROPOSAL_KINDS = ['ontbreekt', 'anders', 'overbodig'] as const;
export type ProposalKind = (typeof PROPOSAL_KINDS)[number];

/** A suggestion about the parameters of a provision; it never takes part in a run. */
export interface Proposal {
  /** `law#article`. */
  provision: string;
  kind: ProposalKind;
  text: string;
  /** Where it is laid down, if anywhere. */
  basis: string;
}

export interface Annotations {
  crucial: CrucialNote[];
  proposals: Proposal[];
  /** Comment lines that are none of the above, kept as they are. */
  other: string[];
}

const CRUCIAL = /^#\s*cruciaal\s+(?:\[(\S+)\s+([^\]]+)\]\s*)?([^:]+?)\s*(?::\s*(.*))?$/;
const PROPOSAL = /^#\s*voorstel\s+\[([^\]]+)\]\s*(ontbreekt|anders|overbodig):\s*(.*?)(?:;\s*vindplaats:\s*(.*))?$/;

export function parseAnnotations(lines: readonly string[]): Annotations {
  const out: Annotations = { crucial: [], proposals: [], other: [] };
  for (const line of lines) {
    // The groups the patterns require take part in every match.
    const crucial = CRUCIAL.exec(line);
    const proposal = PROPOSAL.exec(line);
    if (crucial) {
      out.crucial.push({ keyField: crucial[1] ?? null, keyValue: crucial[2] ?? null, path: crucial[3]!, reason: crucial[4] ?? '' });
    } else if (proposal) {
      out.proposals.push({ provision: proposal[1]!, kind: proposal[2] as ProposalKind, text: proposal[3]!, basis: proposal[4] ?? '' });
    } else {
      out.other.push(line);
    }
  }
  return out;
}

const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim();

/**
 * The notes as comment lines. Lines of `before` that still hold keep their
 * place and their wording, so an edit moves nothing it is not about.
 */
export function formatAnnotations(notes: Annotations, before: readonly string[] = []): string[] {
  const lines = format(notes);
  const kept = before.filter((line) => {
    const at = lines.indexOf(format(parseAnnotations([line]))[0] ?? line);
    if (at >= 0) lines.splice(at, 1);
    return at >= 0;
  });
  return [...kept, ...lines];
}

function format({ crucial, proposals, other }: Annotations): string[] {
  const who = (s: Subject) => (s.keyValue === null ? '' : ` [${s.keyField ?? 'sleutel'} ${s.keyValue}]`);
  const tail = (text: string) => (oneLine(text) ? `: ${oneLine(text)}` : '');
  return [
    ...other,
    ...crucial.map((c) => `# cruciaal${who(c)} ${c.path}${tail(c.reason)}`),
    ...proposals.map((p) => {
      const text = oneLine(p.text).replace(/;\s*vindplaats:/gi, ', vindplaats');
      return `# voorstel [${p.provision}] ${p.kind}: ${text}${oneLine(p.basis) ? `; vindplaats: ${oneLine(p.basis)}` : ''}`;
    }),
  ];
}

const about = (s: Subject, of: Subject) => s.keyValue === of.keyValue;

export function crucialOf(notes: Annotations, fact: Subject & { path: string }): CrucialNote | null {
  return notes.crucial.find((c) => about(c, fact) && c.path === fact.path) ?? null;
}

/** Mark a value as crucial, with a reason; null takes the mark away. */
export function markCrucial(notes: Annotations, fact: Subject & { path: string }, reason: string | null): Annotations {
  const crucial = notes.crucial.filter((c) => !(about(c, fact) && c.path === fact.path));
  if (reason !== null) crucial.push({ keyField: fact.keyField, keyValue: fact.keyValue, path: fact.path, reason });
  return { ...notes, crucial };
}

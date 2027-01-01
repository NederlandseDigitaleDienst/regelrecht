/**
 * Welke regelingen een portaal aan iemand voorlegt (RFC-038).
 *
 * Een entrypoint is een artikel dat een beschikking oplevert. De Awb trekt die
 * grens: artikel 1:3 noemt een besluit een schriftelijke beslissing van een
 * bestuursorgaan, een beschikking een besluit dat niet van algemene strekking
 * is, en een aanvraag een verzoek van een belanghebbende om een besluit te
 * nemen. Artikel 2 Wet op de zorgtoeslag geeft de verzekerde een aanspraak die
 * je bij een bestuursorgaan inroept; de penitentiaire beginselenwet stelt vast
 * dát iemand gedetineerd is. Het eerste hoort op een portaal, het tweede niet.
 *
 * Dat staat in de wet zelf, in het `legal_character` van een handeling
 * (`acts`, of `produces` vóór schema v0.10.0). Een wet zonder besluit die de
 * burger wel aangaat, zoals een plicht of het kiesrecht, noemt `portal_laws`
 * in demo-config.yaml.
 *
 * Over wie een regeling gáát, volgt uit de sleutel waarop ze rekent: een wet
 * over een onderneming vraagt om een KvK-nummer, een wet over een persoon om
 * een BSN. Ook dat staat al in de wet en hoeft niet apart verklaard te worden.
 */

import { actsOf, legalCharacterOf, producedItems } from '@regelrecht/frontend-shared/produces';
import type { ExecutionLike, LawDocLike } from './format';

/** Who a regeling is about, read from the key it computes on (see `subjectOf`). */
export type Subject = 'BUSINESS' | 'CITIZEN';

/** The keys of a law that the per-service lists in `demo-config.yaml` name it by. */
export interface ListedLaw {
  service?: string | null;
  law_path?: string;
}

/** A list in `demo-config.yaml`: service -> law paths. */
type LawsByService = Record<string, string[] | undefined> | null | undefined;

/** Does a per-service list (`hidden_laws`, `review_laws`, `portal_laws`, ...) name this law, or a directory above it? */
export function isListed(lists: LawsByService, law: ListedLaw): boolean {
  const path = law.law_path;
  if (path === undefined) return false;
  return (lists?.[law.service ?? ''] ?? []).some((p) => path === p || path.startsWith(`${p}/`));
}

/** De uitvoeringsblokken van alle artikelen van een wet. */
function executions(lawDoc: LawDocLike | null | undefined): ExecutionLike[] {
  return (lawDoc?.articles ?? []).map((a) => a.machine_readable?.execution).filter((ex): ex is ExecutionLike => Boolean(ex));
}

/**
 * Levert deze wet ergens een beschikking op: een besluit dat je aanvraagt of
 * dat je wordt opgelegd, en waartegen bezwaar openstaat (de zorgtoeslag)?
 *
 * Eén artikel is genoeg: een wet hoort op het portaal omdat één van haar
 * artikelen daar hoort. De Wet op de zorgtoeslag heeft naast het recht
 * (artikel 2, een beschikking) ook een vermogenstoets (artikel 3) die anderen
 * consumeren.
 */
export function producesBeschikking(lawDoc: LawDocLike | null | undefined): boolean {
  return executions(lawDoc).some((ex) => producedItems(actsOf(ex)).some((p) => legalCharacterOf(p) === 'BESCHIKKING'));
}

/** The part of `demo-config.yaml` that says which laws are on a portal without a decision. */
export interface PortalConfig {
  portal_laws?: LawsByService;
}

/**
 * Gaat deze wet de burger of het bedrijf zelf aan? Een wet met een beschikking
 * wel. Een plicht of een rechtspositie ontstaat van rechtswege, zonder
 * handeling van een bestuursorgaan (artikel B1 Kieswet: wie kiesgerechtigd is),
 * en dat staat dus niet als handeling in het regelwerk (schema v0.10.0). Welke
 * van die wetten het portaal toch toont, zegt `portal_laws` in
 * demo-config.yaml.
 */
export function concernsSubject(law: ListedLaw & { doc: LawDocLike | null | undefined }, config: PortalConfig | null | undefined): boolean {
  return producesBeschikking(law.doc) || isListed(config?.portal_laws, law);
}

/**
 * Waar deze wet over gaat: `BUSINESS` als ze om een KvK-nummer vraagt,
 * `CITIZEN` als ze om een BSN vraagt, anders `null`.
 *
 * Vraagt een wet om allebei, dan wint het KvK-nummer: ze gaat dan over de
 * onderneming en de BSN is alleen wie er namens haar handelt.
 */
const BUSINESS_KEYS = ['kvk_nummer', 'loonheffingennummer'];

export function subjectOf(lawDoc: LawDocLike | null | undefined): Subject | null {
  const names = new Set<string>();
  for (const ex of executions(lawDoc)) {
    for (const p of ex.parameters ?? []) names.add(p.name);
  }
  if (BUSINESS_KEYS.some((k) => names.has(k))) return 'BUSINESS';
  if (names.has('bsn')) return 'CITIZEN';
  return null;
}

/**
 * De uitvoer waaraan een machtigingswet te herkennen is.
 *
 * Gezag, curatele, bewind en volmacht zijn rechtsposities die de demo gebruikt
 * om te bepalen wie namens wie mag handelen. Ze horen niet als regeling op het
 * portaal: je vraagt ze niet aan en er valt niets te ontvangen.
 *
 * Herkend aan wat ze leveren en niet aan een label op de wet: elke
 * machtigingswet vervult hetzelfde uitvoercontract (`delegation.ts`), en dat
 * contract is wat haar tot machtigingswet maakt.
 */
const DELEGATION_OUTPUTS = ['heeft_delegaties', 'subject_ids', 'delegation_types'];

export function isDelegationProvider(lawDoc: LawDocLike | null | undefined): boolean {
  const names = new Set<string>();
  for (const ex of executions(lawDoc)) {
    for (const o of ex.output ?? []) names.add(o.name);
  }
  return DELEGATION_OUTPUTS.every((n) => names.has(n));
}

/**
 * Hoort deze wet op het portaal van dit soort onderwerp?
 *
 * Wat een deployment vervolgens nog wegfiltert (`hidden_laws`) is een keuze
 * van die deployment en staat los van wat de wet zegt.
 */
export function isEntrypointFor(
  law: ListedLaw & { doc: LawDocLike | null | undefined },
  wantedSubject: Subject | null,
  config?: PortalConfig | null,
): boolean {
  if (isDelegationProvider(law.doc)) return false;
  return concernsSubject(law, config) && subjectOf(law.doc) === wantedSubject;
}

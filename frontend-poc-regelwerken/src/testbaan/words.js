// The words the test track, the keuring and the store share, so the three say the same thing
// about a round in the same terms.
import { countsOf } from './findings.js';

export const BLIND_SPOT = {
  'nooit-geraakt': {
    text: 'Nooit geraakt',
    explanation: 'Een artikel met logica dat geen enkel scenario bereikt. Of het werkt, weet niemand.',
    icon: 'dismiss-circle',
    color: 'critical',
  },
  'niet-getoetst': {
    text: 'Geraakt, niet getoetst',
    explanation:
      'Een uitkomst die wordt berekend, maar die geen scenario zelf controleert. Een fout valt alleen op als ze doorwerkt in een uitkomst die wel wordt gecontroleerd.',
    icon: 'warning',
    color: 'warning',
  },
  'half-gedekt': {
    text: 'Half gedekte keuze',
    explanation: 'Een keuze (IF) in de logica waarvan een tak nooit is genomen. Alleen een deel van de keuze is getest.',
    icon: 'warning',
    color: 'warning',
  },
  'zonder-logica': {
    text: 'Tekst zonder logica',
    explanation:
      'Een artikel met tekst maar zonder logica, markering of vastgelegde reden. Misschien terecht, misschien vergeten: dat staat nergens.',
    icon: 'dismiss-circle',
    color: 'critical',
  },
  'aanvraag-ontbreekt': {
    text: 'Aanvraag in de tekst, niet in de regelwerken',
    explanation:
      'Een beschikking waar geen aanvraag, bezwaar of beroep in de regelwerken om vraagt, terwijl de tekst over een aanvraag of verzoek spreekt. Regelt de wet een aanvraag, dan hoort die als aanvraag in de regelwerken (RFC-045). Het signaal leest woorden en kan zich vergissen.',
    icon: 'dismiss-circle',
    color: 'critical',
  },
};

/** The weight of a finding of the relational layer: what it asks of whom. */
export const WEIGHT = {
  fout: { text: 'Fout', icon: 'dismiss-circle', color: 'critical' },
  gat: { text: 'Gat', icon: 'warning', color: 'warning' },
  vraag: { text: 'Rechtsvraag', icon: 'question', color: 'accent' },
};

/** What a finding's weight asks, in one line, for the list of findings. */
export const WEIGHT_HANDLING = {
  fout: 'Houdt de keuring tegen.',
  gat: 'Dek het met een scenario, of leg het vast als bewuste keuze met een reden.',
  vraag: 'Een jurist beantwoordt haar. Ze gaat open of beantwoord mee in wat wordt ondertekend.',
};

export const KIND = {
  voorbeeld: 'Voorbeeld',
  tegenvoorbeeld: 'Tegenvoorbeeld',
  grensgeval: 'Grensgeval',
  foutgeval: 'Foutgeval',
};

export const OCCASION = {
  opbouw: 'Opbouw',
  herstel: 'Herstel',
  inzicht: 'Nieuw inzicht',
  wetswijziging: 'Wetswijziging',
  terugmelding: 'Terugmelding',
};

/** Where a package stands on the track, judged on its last round. */
export function trackStatus(v, last) {
  const c = countsOf(last?.findings ?? []);
  if (v.status === 'gepubliceerd') {
    // Packages published before the test track asked for full coverage say so.
    if (c.gat) return { id: 'gekeurd', text: 'Gekeurd, met blinde vlekken', color: 'warning' };
    if (c.vraag) return { id: 'gekeurd', text: 'Gekeurd, met open rechtsvragen', color: 'warning' };
    return { id: 'gekeurd', text: 'Gekeurd en gepubliceerd', color: 'success' };
  }
  if (!last) return { id: 'geen-ronde', text: 'Nog geen ronde gereden', color: 'neutral' };
  if (c.fout) return { id: 'pitstraat', text: last.green ? 'In de pitstraat: fouten' : 'In de pitstraat: ronde rood', color: 'critical' };
  if (c.gat) return { id: 'pitstraat', text: 'In de pitstraat: blinde vlekken', color: 'warning' };
  if (c.vraag) return { id: 'keurbaar', text: 'Klaar voor de keuring, met open rechtsvragen', color: 'accent' };
  return { id: 'keurbaar', text: 'Klaar voor de keuring', color: 'accent' };
}

/** "7 van 7 groen", from a driven round. */
export function greenCount(round) {
  const n = round.scenarios.length;
  const g = round.scenarios.filter((s) => s.ok).length;
  return `${g} van ${n} groen`;
}

/** Why the keurmeester cannot attest the last round yet; empty when it can. */
export function roundBlockers(last) {
  if (!last) return ['Er is nog geen ronde op de testbaan gereden.'];
  const found = [];
  const red = last.scenarios.filter((s) => !s.ok);
  if (red.length) found.push(`Ronde ${last.round.nummer} is rood: ${red.map((s) => s.name).join('; ')}.`);
  if (last.pinsCurrent === false) {
    found.push(`Ronde ${last.round.nummer} reed op een andere bouwstand dan je nu zou ondertekenen. Rij eerst een ronde op deze bouwstand.`);
  }
  const open = last.coverage.blindSpots.length;
  if (open) {
    found.push(
      `Ronde ${last.round.nummer} laat ${open} blinde ${open === 1 ? 'vlek' : 'vlekken'} open. Dek ze met een scenario, of leg ze vast als bewuste keuze.`,
    );
  }
  // Findings of the relational layer that block: a conflict, or a gap in the relations.
  // Questions of law do not block; they go along into what is signed.
  for (const f of last.relations?.findings ?? []) {
    if (f.weight !== 'vraag') found.push(f.text);
  }
  return found;
}

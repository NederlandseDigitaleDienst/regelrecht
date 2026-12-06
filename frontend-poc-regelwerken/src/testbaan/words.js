// The words the test track, the keuring and the store share, so the three say the same thing
// about a round in the same terms.

export const BLIND_SPOT = {
  'nooit-geraakt': {
    text: 'Nooit geraakt',
    explanation: 'Een artikel met logica dat geen enkel scenario bereikt. Of het werkt, weet niemand.',
    icon: 'dismiss-circle',
    color: 'critical',
  },
  'niet-getoetst': {
    text: 'Geraakt, niet getoetst',
    explanation: 'Een uitkomst die wordt berekend, maar die geen scenario controleert. Een fout zou onopgemerkt blijven.',
    icon: 'warning',
    color: 'warning',
  },
  'half-gedekt': {
    text: 'Half gedekte keuze',
    explanation: 'Een keuze in de logica waarvan een tak nooit is genomen. Alleen de ene kant is getest.',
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
  if (v.status === 'gepubliceerd') return { id: 'gekeurd', text: 'Gekeurd en gepubliceerd', color: 'success' };
  if (!last) return { id: 'geen-ronde', text: 'Nog geen ronde gereden', color: 'neutral' };
  if (!last.green) return { id: 'pitstraat', text: 'In de pitstraat: ronde rood', color: 'critical' };
  if (last.coverage.blindSpots.length) return { id: 'pitstraat', text: 'In de pitstraat: blinde vlekken', color: 'warning' };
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
  if (last.foreignHashes.length) found.push(`Ronde ${last.round.nummer} rekende op andere bytes dan er worden ondertekend.`);
  const open = last.coverage.blindSpots.length;
  if (open) {
    found.push(
      `Ronde ${last.round.nummer} laat ${open} blinde ${open === 1 ? 'vlek' : 'vlekken'} open. Dek ze met een scenario, of leg ze vast als bewuste keuze.`,
    );
  }
  return found;
}

// The layers of an attestation, in the order they come into being during the handshake.
// Each names the one question it answers, what it is in this demo, and what it would be in
// production. The handshake screen and the "technical parts" list both read this, so the
// two always describe the same thing in the same words.

export function decodeStatement(envelope) {
  if (!envelope?.payload) return null;
  const bytes = Uint8Array.from(atob(envelope.payload), (c) => c.charCodeAt(0));
  return JSON.parse(new TextDecoder().decode(bytes));
}

export const layers = [
  {
    step: 'round',
    title: 'Gesloten ronde',
    question: 'Waarop rust het?',
    explanation:
      "Het manifest van de laatste ronde op de testbaan: welke regelwerken de engine reed (met hun vingerafdruk), welke scenario's, met welke uitkomst, en wat de ronde niet raakte. De verklaring ondertekent de hash ervan. Wie later controleert, kan de ronde opnieuw rijden en moet hetzelfde manifest krijgen.",
    production:
      'In productie rijdt de ronde in CI op een vastgepinde engineversie, en staat het manifest bij de cyclus in de traject-repository (de validatiesnelweg).',
    pick: (b) => b.ronde,
  },
  {
    step: 'digests',
    title: 'Vingerafdruk per regelwerk',
    question: 'Welke bytes precies?',
    explanation:
      'SHA-256 over de exacte bytes van elk YAML-bestand. Eén teken anders geeft een heel andere waarde. Het is dezelfde regulation_hash die de engine in een uitvoeringsbewijs zet (RFC-013), dus een besluit is terug te voeren op deze vaststelling.',
    production: 'Zo ook in productie.',
    pick: (b) => b.manifest?.bestanden ?? b.manifest?.regelwerken,
  },
  {
    step: 'manifest',
    title: 'Manifest',
    question: 'Hoort de hele set bij elkaar?',
    explanation:
      'Alle regelwerk-versies met hun vingerafdruk in één document, canoniek geschreven (JCS, RFC 8785), en daarover weer één vingerafdruk. Zo valt ook een regelwerk op dat is toegevoegd of weggelaten.',
    production: 'Zo ook in productie.',
    pick: (b) => b.manifest,
  },
  {
    step: 'statement',
    title: 'Verklaring',
    question: 'Wat verklaart het bestuursorgaan?',
    explanation:
      'Een in-toto-verklaring: de regelwerk-versies als onderwerp, en als inhoud het besluit van het bestuursorgaan, met per regelwerk wie de regeling vaststelde en op welke grondslag. Het bestuursorgaan stelt de regelwerken vast, de uitleg die het in de uitvoering hanteert; de verordening zelf blijft een besluit van de raad.',
    production: 'Zo ook in productie; het predicaat-type is voor deze demo bedacht.',
    pick: (b) => decodeStatement(b.envelope),
  },
  {
    step: 'signature',
    title: 'Handtekening',
    question: 'Heeft de houder van de sleutel precies deze verklaring afgegeven?',
    explanation:
      'Een DSSE-envelop met een Ed25519-handtekening over de verklaring. Wie de verklaring of de envelop verandert, maakt de handtekening ongeldig.',
    production:
      'In productie hybride: naast Ed25519 een tweede handtekening met ML-DSA-65 (FIPS 204), die ook tegen een kwantumcomputer standhoudt. Die ontbreekt hier, omdat de browser hem nog niet kan zetten.',
    pick: (b) => ({ envelope: b.envelope, hybride: b.hybrid }),
  },
  {
    step: 'certificate',
    title: 'Certificaat',
    question: 'Van wie is de sleutel?',
    explanation:
      'Een certificaat koppelt de sleutel aan het bestuursorgaan: naam, OIN, scope en de functie die ondertekent, en dat de sleutel mag vaststellen. De handtekening geeft geen bevoegdheid; die volgt uit de grondslag. Het certificaat laat zien wie er verklaart.',
    production:
      'Hier uitgegeven door een fictieve Demo-CA. In productie een PKIoverheid-certificaat of een gekwalificeerd eIDAS-certificaat van het bestuursorgaan.',
    pick: (b) => b.certificate,
  },
  {
    step: 'timestamp',
    title: 'Tijdstempel',
    question: 'Wanneer bestond de handtekening?',
    explanation:
      'Een tijdstempeldienst verklaart dat de handtekening op dat moment al bestond. Dat blijft gelden als het certificaat later verloopt of wordt ingetrokken.',
    production:
      'Hier een vereenvoudigd token, en voor de al gepubliceerde regelwerken nagebootst op hun besluitdatum. In productie een gekwalificeerd tijdstempel volgens RFC 3161, waarvan de dienst zelf de tijd bepaalt.',
    pick: (b) => b.timestamp,
  },
  {
    step: 'log',
    title: 'Transparantielog',
    question: 'Staat het openbaar vastgelegd?',
    explanation:
      'De ondertekening komt in een openbaar, alleen-aanvullend log (een Merkle-boom volgens RFC 9162). Een inclusiebewijs laat zien dat ze erin staat. Dat er later niets stil wordt weggehaald of vervangen, vraagt consistentiebewijzen en getuigen; deze demo controleert alleen de inclusie.',
    production: 'Zo ook in productie, met meerdere onafhankelijke getuigen die de boomkop bijhouden.',
    pick: (b) => b.logEntry,
  },
];

export function layer(step) {
  return layers.find((l) => l.step === step);
}

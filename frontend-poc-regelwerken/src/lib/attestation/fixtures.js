// Fictional regelwerken and a fictional bestuursorgaan for the tests. No real data.

export const SCHEMA = 'https://regelrecht.example/schema/v0.5.0/schema.json';

function yaml(id, validFrom, body) {
  return `$schema: ${SCHEMA}\n$id: ${id}\nregulatory_layer: GEMEENTELIJKE_VERORDENING\nvalid_from: '${validFrom}'\n${body}\n`;
}

export function exampleFiles() {
  return [
    {
      path: 'test_verordening_voorbeeld/2025-01-01.yaml',
      id: 'test_verordening_voorbeeld',
      valid_from: '2025-01-01',
      scope: { gemeente_code: 'GM9999' },
      content: yaml('test_verordening_voorbeeld', '2025-01-01', 'articles:\n  - number: "1"\n    text: Het bedrag is € 100.'),
    },
    {
      path: 'test_verordening_voorbeeld/2026-01-01.yaml',
      id: 'test_verordening_voorbeeld',
      valid_from: '2026-01-01',
      scope: { gemeente_code: 'GM9999' },
      content: yaml('test_verordening_voorbeeld', '2026-01-01', 'articles:\n  - number: "1"\n    text: Het bedrag is € 110.'),
    },
    {
      path: 'test_beleidsregel_voorbeeld/2025-07-01.yaml',
      id: 'test_beleidsregel_voorbeeld',
      valid_from: '2025-07-01',
      scope: { gemeente_code: 'GM9999' },
      content: yaml('test_beleidsregel_voorbeeld', '2025-07-01', 'articles:\n  - number: "1"\n    text: Een aanvraag wordt binnen acht weken behandeld.'),
    },
  ];
}

export const VASTSTELLING = { slug: 'test-gemeente-regelwerken-2026', titel: 'Regelwerken Testgemeente 2026' };

export const ORGAAN = {
  naam: 'College van burgemeester en wethouders van Testgemeente (fictief)',
  oin: '00000001000000000999',
  scope: { gemeente_code: 'GM9999' },
};

export function exampleBesluit() {
  return {
    bestuursorgaan: ORGAAN,
    ondertekenaar: { functie: 'burgemeester' },
    datum: '2025-12-15',
    kenmerk: 'TEST-2025-0001',
    regelwerken: [
      {
        id: 'test_verordening_voorbeeld',
        valid_from: '2025-01-01',
        bron_vastgesteld_door: 'gemeenteraad van Testgemeente',
        legal_basis: [{ law_id: 'test_wet_voorbeeld', article: '3' }],
        implements: [{ law: 'test_wet_voorbeeld', article: '3', open_term: 'bedrag' }],
      },
    ],
    aanvaarde_markeringen: [
      { regelwerk: 'test_beleidsregel_voorbeeld', artikel: '1', omschrijving: 'Redelijke termijn niet uitgerekend.' },
    ],
  };
}

export const SUBJECT = {
  organisatie: ORGAAN.naam,
  oin: ORGAAN.oin,
  functie: 'burgemeester',
  scope: ORGAAN.scope,
};

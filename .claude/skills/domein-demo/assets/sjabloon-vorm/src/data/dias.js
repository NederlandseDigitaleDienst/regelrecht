/**
 * De dia's van de presentatie, als gegevens. PresentatieView.vue tekent ze.
 *
 * Vaste volgorde van het verhaal: de casus, de werkwijze, de techniek, de
 * begrippen, de tests. Elke dia heeft één soort inhoud; de velden staan in
 * references/dias.md van de skill domein-demo.
 *
 * Alles tussen %%…%% is een plek om in te vullen. Getallen op een dia tel je uit
 * de regelwerken en de tests, en je zet erbij waar ze vandaan komen (een
 * commentaarregel bij de dia): een getal zonder bron is na een week onjuist.
 */
export const DIAS = [
  {
    soort: 'titel',
    kop: '%%TITEL%%',
    sub: 'Van wettekst tot uitvoering',
    voet: '%%ORGANISATIE%% · werksessie',
  },

  // ------------------------------------------------------------ De casus
  {
    deel: 'De casus',
    kop: 'Welke regeling we modelleren',
    regels: ['%%Eén zin: welke beslissing van welke organisatie, en wat er buiten valt.%%'],
    lijst: [
      ['%%Wet%%', '%%Wat deze wet voor de casus regelt.%%'],
      ['%%Besluit of regeling%%', '%%Wat de lagere regeling invult.%%'],
      ['%%Beleid%%', '%%Hoe de organisatie haar open normen invult, en of dat is bekendgemaakt.%%'],
    ],
    tab: 'regelwerken',
  },
  {
    deel: 'De casus',
    kop: 'Welke artikelen: %%n%% vragen, %%m%% artikelen',
    regels: ['In de volgorde waarin de organisatie de vragen beantwoordt. Elke vraag heeft zijn eigen artikelen.'],
    keten: [
      { vraag: '%%Eerste vraag van de beslissing%%', artikelen: ['%%Wet 1%%', '%%Besluit 2%%'] },
      { vraag: '%%Tweede vraag%%', artikelen: ['%%Wet 5%%'] },
      { vraag: '%%Derde vraag: het besluit%%', artikelen: ['%%Besluit 4%%', '%%Besluit 5%%'] },
    ],
    tab: 'regelwerken',
  },

  // -------------------------------------------------------- De werkwijze
  {
    deel: 'De werkwijze',
    kop: 'De wettekst blijft de bron',
    regels: [
      'We halen de geldende tekst op bij een vaste versiedatum en wijzigen er niets aan.',
      'Naast elk artikel leggen we vast wat het vraagt, wat het oplevert en waarom, met het lid waarop het rust.',
      'Een engine voert dat uit. Elke uitkomst heeft een trace terug naar de wet.',
      'Waar de wet de organisatie laat oordelen, blijft dat een oordeel van de organisatie.',
    ],
    tab: 'regelwerken',
  },
  {
    deel: 'De werkwijze',
    kop: 'Van bron tot uitvoerbaar regelwerk',
    // Getallen: tel ze uit de regelwerken en noteer hier de datum van de telling.
    kolommen: '1fr auto 1fr auto 1.25fr',
    opbouw: [
      {
        kop: 'Waar het vandaan komt',
        blokken: [
          { titel: 'Wetten en besluiten', regels: ['%%Bron en versiedatum%%'] },
          { titel: 'Beleid', regels: ['%%Bekendgemaakt of niet, en waar gevonden%%'] },
          { titel: 'Toelichting en rechtspraak', regels: ['%%Waar opgezocht%%'] },
        ],
      },
      {
        kop: 'Waar het staat',
        blokken: [
          { titel: 'Corpus', aantal: '%%n%%', regels: ['%%Map of repo van de regelwerken%%'] },
          { titel: 'Dossier', regels: ['Bronnen per vraag, met citaat en vindplaats'] },
        ],
      },
      {
        kop: 'Stappen naar uitvoerbaar',
        blokken: [
          { status: 'klaar', titel: '1. Harvesten', aantal: '%%n%%', regels: ['Artikelen als tekst'] },
          { status: 'klaar', titel: '2. Versie controleren', regels: ['Tekst gelijk aan de geldende tekst'] },
          { status: 'deels', titel: '3. Verrijken', aantal: '%%n%%', regels: ['Alleen de keten van de casus is uitvoerbaar'] },
          { status: 'klaar', titel: '4. Valideren en testen', aantal: '%%n%%', regels: ['Schema, integriteit, scenario\'s'] },
          { status: 'deels', titel: '5. Terugvalideren', regels: ['%%Hoeveel vragen nagezocht en geverifieerd%%'] },
        ],
      },
    ],
    sleutels: [['klaar', 'klaar'], ['deels', 'deels']],
    conclusie: 'Uitvoerbaar is alleen de keten van de casus. De rest staat als tekst klaar.',
    tab: 'regelwerken',
  },

  // --------------------------------------------------------- De techniek
  // Elke techniek krijgt één dia: een schema met artikelen uit de casus, de
  // twee stukjes YAML die het verband leggen, en één zin.
  {
    deel: 'De techniek',
    kop: '1. Binding: lees de uitkomst van een ander artikel',
    schema: {
      h: 130,
      knopen: [
        { id: 'bron', x: 20, y: 34, w: 300, soort: 'wet', kop: '%%Wet 5%%', sub: '%%wat dit artikel bepaalt%%', uit: '%%naam_van_de_uitkomst%%' },
        { id: 'a', x: 640, y: 6, w: 340, soort: 'wet', kop: '%%Wet 11%%', sub: '%%leest die uitkomst%%' },
        { id: 'b', x: 640, y: 78, w: 340, soort: 'besluit', kop: '%%Besluit 35%%', sub: 'ander regelwerk: %%leest haar ook%%' },
      ],
      pijlen: [
        { van: 'bron', naar: 'a' },
        { van: 'bron', naar: 'b', streep: true, label: 'over de grens van het regelwerk', dy: 18 },
      ],
    },
    code: [
      { titel: '%%Wet 11%% · invoer', yaml: 'input:\n  - name: %%naam%%\n    source:\n      output: %%naam_van_de_uitkomst%%' },
      { titel: '%%Besluit 35%% · invoer uit een ander regelwerk', yaml: 'input:\n  - name: %%naam%%\n    source:\n      regulation: %%wet_id%%\n      output: %%naam_van_de_uitkomst%%' },
    ],
    regels: ['%%Het ene artikel vraagt niet opnieuw wat het andere al bepaalt.%%'],
    tab: 'uitvoeren',
  },
  {
    deel: 'De techniek',
    kop: '2. Implements: de wet laat het aan een ander over',
    schema: {
      h: 96,
      koppen: [[20, 'Wet'], [365, 'Besluit'], [710, 'Beleid']],
      knopen: [
        { id: 'wet', x: 20, y: 24, w: 270, soort: 'wet', kop: '%%Wet 8%%', sub: '%%wat de wet openlaat%%', uit: 'open: %%open_term%%' },
        { id: 'besluit', x: 365, y: 24, w: 270, soort: 'besluit', kop: '%%Besluit 2%%', sub: '%%criteria, met oordelen%%', uit: 'open: %%oordelen%%' },
        { id: 'beleid', x: 710, y: 24, w: 270, soort: 'beleid', kop: '%%Beleidsregel%%', sub: '%%hoe het oordeel wordt ingevuld%%', uit: 'restgeval: de organisatie oordeelt' },
      ],
      pijlen: [
        { van: 'besluit', naar: 'wet', label: 'vult in', dy: -7 },
        { van: 'beleid', naar: 'besluit', label: 'vult in', dy: -7 },
      ],
    },
    code: [
      { titel: '%%Wet 8%% · de wet laat open', yaml: 'open_terms:\n  - id: %%open_term%%\n    delegated_to: %%wie%%\n    delegation_type: %%AMVB%%' },
      { titel: '%%Besluit 2%% · het besluit vult in', yaml: 'implements:\n  - law: %%wet_id%%\n    article: \'%%8%%\'\n    open_term: %%open_term%%' },
    ],
    regels: ['Beide kanten verklaren de koppeling. Zonder beleid blijft het een oordeel van de organisatie.'],
    tab: 'uitvoeren',
  },
  {
    deel: 'De techniek',
    kop: '3. Hooks: de algemene wet haakt zelf aan',
    schema: {
      h: 110,
      knopen: [
        { id: 'besluit', x: 20, y: 25, w: 310, soort: 'besluit', kop: '%%Besluit 5 · het besluit%%', sub: 'noemt de algemene wet nergens', uit: 'legal_character: BESCHIKKING' },
        { id: 'h1', x: 640, y: 4, w: 340, soort: 'algemeen', kop: '%%Awb 3:46%%', sub: '%%het besluit moet gemotiveerd zijn%%' },
        { id: 'h2', x: 640, y: 62, w: 340, soort: 'algemeen', kop: '%%Awb 6:7%%', sub: '%%bezwaar binnen zes weken%%' },
      ],
      pijlen: [
        { van: 'h1', naar: 'besluit', streep: true, label: 'vóór het besluit', dy: -6 },
        { van: 'h2', naar: 'besluit', streep: true, label: 'na het besluit', dy: 14 },
      ],
    },
    code: [
      { titel: '%%Besluit 5%% · dit is een besluit', yaml: 'execution:\n  produces:\n    legal_character: BESCHIKKING' },
      { titel: '%%Awb 6:7%% · geldt voor elk besluit', yaml: 'hooks:\n  - hook_point: post_actions\n    applies_to:\n      legal_character: BESCHIKKING' },
    ],
    lijst: [['Vraag aan de organisatie', '%%Wat de hook zichtbaar maakt en wat je wilt voorleggen.%%']],
    tab: 'uitvoeren',
  },

  // -------------------------------------------------------- De begrippen
  {
    deel: 'De begrippen',
    kop: 'Eén woord, meerdere artikelen',
    regels: ['Een begrip staat zelden op één plek. De wet verwijst, het besluit vult in, het beleid weegt. En soms betekent hetzelfde woord op twee plekken iets anders.'],
    ketens: [
      { term: '%%woord%%', stappen: [['%%Wet 1%%', 'als bedoeld in art. 5'], ['%%Wet 5%%', '%%wat daar staat%%'], ['%%Besluit 2%%', '%%criteria%%']] },
      { term: '%%woord%%', tegen: true, stappen: [['%%Wet A%%', '%%de ene betekenis%%'], ['%%Wet B%%', '%%de andere betekenis%%']] },
    ],
    tab: 'begrippen',
  },

  // ------------------------------------------------------------ De tests
  {
    deel: 'De tests',
    kop: 'Waar de tests vandaan komen',
    // Tel per label uit de scenario-bestanden en noteer hier de datum van de telling.
    regels: ['%%n%% scenario\'s in gewone taal. Elk scenario draagt een label met zijn bron.'],
    lijst: [
      ['Wettekst · %%n%%', 'De uitkomst volgt uit artikel en lid. %%Een voorbeeld.%%'],
      ['Rechtspraak · %%n%%', 'De uitkomst komt uit de uitspraak, niet uit onze lezing. %%Een voorbeeld.%%'],
      ['Beleid · %%n%%', 'Wat het beleid invult, en waar de organisatie zelf nog oordeelt.'],
      ['Aanname · %%n%%', 'Waar geen bron de uitkomst geeft, staat dat er zichtbaar bij.'],
    ],
  },
  {
    kop: 'Nu in de app',
    demo: [
      ['1', 'De regelwerken', 'De tekst naast het model.', 'regelwerken'],
      ['2', '%%UITVOEREN%%', 'Van aanvraag tot besluit, met de graaf erachter.', 'uitvoeren'],
      ['3', 'De begrippen', 'Per begrip de wettekst, met de vindplaats.', 'begrippen'],
    ],
  },
];

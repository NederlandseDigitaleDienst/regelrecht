# Het aanvraagsysteem: `src/data/regeling.js` veld voor veld

Het aanvraagsysteem (`src/views/AanvraagView.vue`) is voor elke regeling hetzelfde. Wat per
regeling verschilt, staat in `REGELING`. Het concept draait, maar elk onderdeel met
`concept: true` moet je schrijven; haal die regel weg als het af is.

## Bovenaan

| Veld | Wat het is |
|---|---|
| `id`, `wet` | Het `$id` van de regeling; `wet` is het regelwerk waarvan het besluit wordt gevraagd. |
| `naam`, `naamInZin` | "Wet op de zorgtoeslag" en "de Wet op de zorgtoeslag" (voor in een zin). |
| `titel` | Wat de aanvrager doet: "Zorgtoeslag aanvragen". Kop van het paneel. |
| `tab` | De naam van het tabblad: "Aanvragen", of wat er gebeurt ("Melden", "Inschrijven"). |
| `uitleg` | Eén zin onder de kop, met dat alle gegevens fictief zijn. |
| `organisatie` | `{ naam, kort, afdeling? }`. `naam` voluit in de brief, `kort` in "Behandelaar …" en in de graaf bij een oordeel. |
| `kenmerk` | Voorvoegsel van het kenmerk in de brief. |
| `begin` | Per regelwerk het artikel waar het tabblad Regelwerken opent. |

## `besluit`

| Veld | Wat het is |
|---|---|
| `wet`, `outputs` | Welke uitkomsten de engine uitrekent. Neem alle uitvoer van het besluitartikel. |
| `ja` | `{ output, waarde }`: wanneer het besluit positief is. |
| `bedrag` | De uitkomst die een bedrag is, of `null`. Eurocent wordt euro. |
| `labelJa`, `labelNee` | Kort, voor de banner: "Toekennen", "Afwijzen". |
| `tekstJa`, `tekstNee` | De besluitzin in de brief. Bij ja volgt het bedrag vanzelf. |
| `motiveringJa`, `motiveringNee` | Waarom, in gewone taal, met de kern van het artikel. De behandelaar kan het aanpassen. |
| `artikel`, `artikelKort` | "artikel 2 van de Wet op de zorgtoeslag" voor de grondslag; de korte vorm als label. |
| `beschikking` | Neemt het artikel een beschikking (`produces`)? Dan haakt de Algemene wet bestuursrecht aan. |

## `velden`

Elk veld wijst naar een plek in de gegevens van een situatie, zoals het scenario ze zet:

```js
{ id: 'box1.loon_uit_dienstbetrekking', label: 'Uw loon in 2025', uitleg: 'Uw inkomen bepaalt de hoogte van de toeslag.',
  type: 'bedrag', eenheid: 'eurocent', bron: { register: 'box1', kolom: 'loon_uit_dienstbetrekking' },
  registerNaam: 'de Belastingdienst', aanvrager: false }
{ id: 'bsn', label: 'Burgerservicenummer', bron: { parameter: 'bsn' }, aanvrager: false, registerNaam: 'uw inlog' }
```

- **Wie vult wat in.** `aanvrager: true`: de aanvrager vult het in. Anders alleen-lezen, "uit
  `registerNaam`". Vraag alleen wat de uitvoerder niet al weet. Bij een toeslag of uitkering komt
  bijna alles uit registers; laat dan één à drie velden over die de aanvrager echt opgeeft (een
  verwacht inkomen, een huur, een keuze). Een aanvraag waarin niets in te vullen is, mag ook: zeg
  het dan in `uitleg`.
- **`label`**: precies over wat het is, in de taal van de aanvrager, niet de naam uit het model.
  **`uitleg`**: één zin waarom het gevraagd wordt.
- **`type`**: `jaNee` (schakelaar), `getal`, `bedrag` (met `eenheid`), `tekst`. Een datum is
  `tekst` in de vorm JJJJ-MM-DD.
- **`registerNaam`**: wie het weet, in gewone taal ("de Basisregistratie Personen", "de
  Belastingdienst", "uw zorgverzekeraar"), niet de naam van de tabel.
- **Het artikel hoef je niet op te geven.** De app zoekt zelf welke artikelen de naam uit `bron`
  gebruiken, toont ze onder het veld en licht ze uit in de graaf.
- Een veld dat niemand hoeft te zien (een sleutel, een technische kolom) haal je weg. De waarde
  blijft in de situatie en gaat gewoon naar de engine.
- Zet de velden in de volgorde waarin een formulier ze zou vragen.

## `oordelen`

```js
{ id: 'naam_van_open_term', vraag: 'Is …?', uitleg: 'Waarom de wet dit aan de uitvoerder laat.', standaard: false }
```

Open termen die de behandelaar per geval invult. Het concept neemt elke open term met
`decided_per_case_by` die geen ander regelwerk invult. Schrijf de vraag zoals een behandelaar
hem stelt, eindigend op een vraagteken. Een oordeel dat in een situatie niet nodig is, laat de
app zelf weg.

## `situaties`

```js
{ id: 's1', pad: 'laws/wet/…/scenarios/eligibility.feature', scenario: '<naam van het scenario, letterlijk>',
  titel: 'Jong en alleenstaand, met een baan', wat: 'Lisa is 20, werkt en heeft een zorgverzekering.',
  aanvrager: 'L. Voorbeeld', aanrader: true }
```

- `pad` en `scenario` moeten letterlijk kloppen; de app leest daar de gegevens uit.
- Drie tot zes situaties die samen het verhaal vertellen: een gewone toekenning, een afwijzing en
  een grensgeval. Kies ze zo dat elk iets anders in de graaf laat oplichten.
- `titel` en `wat` in gewone taal, over de persoon, niet over het scenario. `aanvrager`: een
  fictieve naam die duidelijk fictief is.
- Ontbreekt een geval dat de sessie nodig heeft, schrijf dan een eigen scenario in `scenarios/`
  van de app (zelfde grammatica als de repo) en verwijs ernaar met `pad: 'laws/demo/<bestand>'`.
  Een redelijke verwachting die het model niet haalt, krijgt `@bron-controle` en een uitleg
  erboven: de trace laat dan zien waar het verschil zit.

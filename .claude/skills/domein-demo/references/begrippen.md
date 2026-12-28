# De begrippen: `src/data/begrippen.js`

De begrippen volgen strikt wat de wet zegt. Er staat geen eigen omschrijving bij en geen
leesbare versie vooraf: de wettekst is de bron, en de app toont die letterlijk, met de vindplaats.

```js
{ term: 'drempelinkomen', wet: 'wet_op_de_zorgtoeslag', artikel: '1',
  wettekst: 'drempelinkomen: 108% van het twaalfvoud van het voor de maand januari van het berekeningsjaar geldende …',
  inModel: ['drempelinkomen'] }
```

## Per begrip

- **`wettekst`**: letterlijk uit het artikel, zoals het in het regelwerk staat. Knip op de grens
  van de definitie (van het begrip tot de puntkomma of punt). Een verwijzing in markdown-vorm
  (`[artikel 4][ref1]`) mag blijven; de app en `npm run af` laten de link weg. Herschrijf niets,
  ook niet de volgorde.
- **`wet`, `artikel`**: waar de definitie staat. Het label in de app linkt ernaar.
- **`inModel`**: de namen in de YAML die over dit begrip gaan, als je wilt laten zien dat het
  woord in het model terugkomt.
- **Geen `uitleg`.** `npm run af` weigert een begrip met een eigen omschrijving, en een
  wettekst die niet letterlijk in het genoemde artikel staat.

## Welke begrippen

- Alleen begrippen die de wet zelf omschrijft: een begripsbepaling ("wordt verstaan onder", "X
  is: …") of een zin die het begrip vastlegt. Een woord dat de wet niet omschrijft, hoort niet in
  de lijst.
- Houd het kort: wat de aanvraag raakt, wat in een veld, de brief of het besluit terugkomt.
  Zes tot tien is genoeg. Het concept neemt elke definitie uit de regelwerken; haal de rest weg.
- Komt hetzelfde woord in twee regelwerken voor met een andere omschrijving, houd dan beide,
  elk met hun eigen `wet` en `artikel`.

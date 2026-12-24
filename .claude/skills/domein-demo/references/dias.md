# De dia's: soorten inhoud en hun velden

De dia's staan in `src/data/dias.js` als een lijst objecten. `PresentatieView.vue` tekent elk veld
dat aanwezig is, in een vaste volgorde: agenda, schema, code, regels, keten, ketens, opbouw,
conclusie, lijst. Combineer hooguit twee of drie soorten per dia; het vlak is 16:9 en knipt af wat
niet past.

## Velden op elke dia

| Veld | Wat het doet |
|---|---|
| `kop` | De titel van de dia. Verplicht. |
| `deel` | Het deel van het verhaal, klein boven de titel. Met een regeling: De regeling, De techniek, De modellering, De begrippen, De tests, Nu in de app (`npm run af` controleert dat). Zonder regeling: De casus, De werkwijze, De techniek, De begrippen, De tests. |
| `tab` | Het tabblad waar "Laat zien" naartoe gaat, bijvoorbeeld `'regelwerken'` of `'begrippen?woord=…'`. |
| `soort: 'titel'` | Alleen voor de eerste dia: gekleurd vlak met `kop`, `sub` en `voet`. De datum komt er vanzelf boven. |

## Soorten inhoud

### `regels`: losse zinnen
```js
regels: ['Eén zin per punt.', 'Hooguit vijf.'],
```
Voor de dragende zin van een dia, of een korte opsomming. Eén regel onder een schema is vaak genoeg.

### `lijst`: begrip met uitleg
```js
lijst: [['Wet X', 'Wat deze wet voor de casus regelt.'], ['Besluit Y', '…']],
```
Twee kolommen: links het trefwoord, rechts de uitleg. Voor regelingen, bronnen van tests, open
vragen. Zet een getal in het trefwoord (`'Wettekst · 18'`) als het om aantallen gaat.

### `keten`: vragen met hun artikelen
```js
keten: [{ vraag: 'Is er een onderneming?', artikelen: ['Wet 5', 'Besluit 2'] }],
```
De vragen van de beslissing in de volgorde waarin de organisatie ze beantwoordt, met per vraag de
artikelen als labels.

### `schema`: artikelen met pijlen
```js
schema: {
  h: 130,                                   // hoogte van het tekenvlak; de breedte is altijd 1000
  koppen: [[20, 'Wet'], [365, 'Besluit']],  // optioneel: kolomkoppen op x-positie
  knopen: [
    { id: 'a', x: 20, y: 34, w: 300, soort: 'wet', kop: 'Wet 5', sub: 'wat het bepaalt', uit: 'naam_van_uitkomst' },
    { id: 'b', x: 640, y: 6, w: 340, soort: 'besluit', kop: 'Besluit 35', sub: 'leest die uitkomst' },
  ],
  pijlen: [{ van: 'a', naar: 'b', streep: true, label: 'over de grens', dy: 18 }],
},
```
- Een knoop is 44 hoog, of 60 met een `uit`-regel (de naam uit het model, in vaste letter).
- `soort` kleurt de rand: `wet` blauw, `besluit` paars, `beleid` oranje, `algemeen` groen.
- Een pijl loopt van de zijkant van `van` naar de zijkant van `naar`, in de richting van de
  posities. Bij een binding wijst hij van bron naar lezer; bij implements van invuller naar open
  term; bij een hook van de algemene wet naar het besluit.
- `streep: true` voor een verband over de grens van een regelwerk of een hook. `dy` schuift het
  label omhoog of omlaag als het een lijn raakt.
- Houd 60 à 70 ruimte tussen knopen onder elkaar; zet bronnen links (x 20) en lezers rechts (x 640).

### `code`: twee stukjes YAML naast elkaar
```js
code: [{ titel: 'Wet 11 · invoer', yaml: 'input:\n  - name: …' }, { titel: 'Besluit 35 · …', yaml: '…' }],
```
Altijd twee: de ene en de andere kant van het verband. Neem de regels letterlijk uit het regelwerk
en kort alleen in door regels weg te laten, niet door ze te herschrijven. Meer dan negen regels
per blok past niet onder een schema.

### `opbouw`: kolommen met blokken en pijlen ertussen
```js
kolommen: '1fr auto 1fr auto 1.25fr',       // één 'auto' per pijl tussen de kolommen
opbouw: [{ kop: 'Waar het vandaan komt', blokken: [{ titel: 'Wetten', aantal: 5, regels: ['…'], status: 'klaar' }] }],
sleutels: [['klaar', 'klaar'], ['deels', 'deels']],
conclusie: 'Eén zin onder de kolommen.',
```
Voor een stroom in stappen: van bron tot uitvoerbaar, of hoe een view een betekenis opbouwt.
`status` (`klaar` groen, `deels` oranje) of `familie` (`a` blauw, `b` oranje) kleurt de rand van
een blok; `sleutels` is de legenda en staat vóór de `conclusie`. Zonder `kolommen` zijn het vier
gelijke kolommen.

### `ketens`: per woord een rij stappen
```js
ketens: [
  { term: 'onderneming', stappen: [['Wet 1', 'als bedoeld in art. 5'], ['Wet 5', '…']] },
  { term: 'vennootschap', tegen: true, stappen: [['Wet A', 'de ene betekenis'], ['Wet B', 'de andere']] },
],
```
Een rij met pijlen (→) is een betekenis die over artikelen wordt opgebouwd. Met `tegen: true`
staat er ≠ tussen: twee plekken die niet hetzelfde zeggen. Houd die twee soorten rijen uit elkaar;
ze vertellen een ander verhaal.

### `demo`: agenda of slot
```js
demo: [['1', 'De regelwerken', 'De tekst naast het model.', 'regelwerken']],
```
Genummerde punten, elk met een knop "Open" naar een tabblad. Voor de laatste dia ("Nu in de app")
en eventueel een agenda vooraan.

## Passen en meten

Tekst en ruimte schalen mee met de breedte van het vlak, dus een dia die op één scherm past, past
op elk scherm. Controleer na elke wijziging alle dia's in één keer in de browser:

```js
const b = document.querySelectorAll('.stippen button'); const uit = [];
for (let n = 0; n < b.length; n++) { b[n].click(); await new Promise((r) => setTimeout(r, 250));
  const p = document.querySelector('.podium'); if (p.scrollHeight > p.clientHeight) uit.push(n); }
uit  // de nummers van de dia's die overlopen; leeg is goed
```

Loopt een dia over, kort dan eerst de tekst in, maak dan het schema lager, en splits pas daarna de
dia. Verklein het lettertype niet: dan is de dia in de zaal niet meer te lezen.

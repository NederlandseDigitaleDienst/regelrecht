# De omgeving: wat erin zit

Alles wat per regeling verschilt, staat in `src/data/` en in `regeling.config.json`. De schil (de
pill "Presentatie", de tabbladen, dia's als gegevens) staat beschreven in `vorm.md`.

## De tabbladen

| Tabblad | Wat het laat zien | Gegevens |
|---|---|---|
| Presentatie (pill) | Het verhaal in dia's; elke dia springt naar het tabblad waar je het laat zien | `data/dias.js` |
| Controle | De eerste stap: verwijzingen, bindingen, open termen en besluiten nalopen | afgeleid; oordelen in `dossier/validatie.json` |
| Regelwerken | Per artikel de wettekst naast de YAML, met de verbanden klikbaar | het corpus |
| Aanvragen | De graaf met de artikelen, met de aanvraag als paneel eroverheen | `data/regeling.js`, `data/keten.js`, de scenario's |
| Begrippen | Per begrip de wettekst, letterlijk, met het artikel | `data/begrippen.js` |
| Scenario's | De tests, in de browser, met trace en uitleg bij een fout | de `.feature`-bestanden |

De naam van het tabblad Aanvragen staat in `REGELING.tab` ("Aanvragen", "Inschrijven", "Melden").

## Het graafscherm (Aanvragen)

Eén scherm: de graaf vult het scherm, de aanvraag ligt er rechts als paneel overheen.

- **De graaf** toont een kader per artikel, met daarin de invoer, de gegevens uit de aanvraag, de
  open termen en de uitvoer. Lijnen: binding (blauw), delegatie (oranje: wie een open term
  invult), hook (paars), verwijzing in de tekst (gestreept). Uitvoeringsbeleid is geel.
- **De graaf volgt de aanvraag.** Bij elke stap lichten de artikelen van die stap op: bij het
  invullen de artikelen die de gegevens gebruiken, bij de beoordeling de artikelen met een open
  term, bij het besluit de artikelen die de engine heeft doorlopen (uit de trace).
- **Een veld of oordeel aanklikken** licht in de graaf uit welk artikel erom vraagt. De knop met
  het artikel onder een veld gaat ernaartoe.
- **Dubbelklik op een kader** opent de tekst van het artikel; vanaf een begrip in het kader wordt
  dat begrip in de tekst gearceerd.
- "Deze stap" tegenover "Alle artikelen", en "Naar de graaf" om het paneel weg te klappen.

Het paneel heeft twee rollen: de aanvrager (kiezen, invullen, controleren, verstuurd, met de
brief zodra die er is) en de behandelaar (de aanvraag alleen-lezen, de beoordeling met het advies
van de engine, het besluit als brief met de afweging achter een vinkje). Zie `aanvraag.md`.

## De keten (`data/keten.js`)

```js
export const KETEN = [
  { id: 'verzekerd', vraag: 'Is de aanvrager verzekerd?', artikelen: [{ wet: 'zorgverzekeringswet', nr: '2' }],
    uitleg: 'Wie in Nederland woont of werkt, is verzekerd voor zorg. …' },
  …
  { id: 'besluit', vraag: 'Heeft de aanvrager recht, en hoeveel?', artikelen: [{ wet: 'wet_op_de_zorgtoeslag', nr: '2' }], uitleg: '…' },
];
```

De keten zijn de vragen die een behandelaar in volgorde beantwoordt. De graaf zet elke vraag in
een kolom, van links naar rechts; de dia over de vragen gebruikt dezelfde vragen.

Het concept deelt de artikelen in op afstand tot het besluit. Maak daar vragen van die een mens
zou stellen: voeg kolommen samen die bij één vraag horen, splits wat twee vragen is, en schrijf
de vraag en een uitleg van twee zinnen. Drie tot zes vragen. Een artikel dat alleen een
tussenstap is, hoort bij de vraag die het dient.

## Wat de app wel en niet zelf doet

De engine rekent elke uitkomst uit; de app beslist niets. Wat de app wel doet, en wat je moet
kunnen uitleggen:

- Ze haalt de gegevens van een situatie uit het scenario (parameters, registers, oordelen) en
  geeft ze aan de engine (`src/lib/aanvraag.js`).
- Een oordeel dat de engine in dit geval niet vraagt, laat ze weg en ze rekent opnieuw.
- De data in de brief: de engine levert de bezwaartermijn in weken; de app telt de dagen vanaf
  de dag na de brief.
- De afweging in de brief is de trace, in zinnen uit de beschrijvingen in de YAML
  (`src/lib/afweging.js`).
- De verwijzingen in regelwerken zonder links herkent ze aan de woorden (`src/lib/controle.js`).

## De engine en de regelwerken

`regeling.config.json` zegt welk corpus, welke regelwerken (met korte naam, volle naam, of het
beleid is en waarom het erbij hoort) en welke engine. `scripts/copy-assets.js` zet ze in
`public/` bij elke start. De engine komt uit `just wasm-build` in de repo, of uit de map in
`RR_WASM`. Bouw haar opnieuw na het bijwerken van de repo: een oudere engine weigert regelwerken met een
nieuwere schemaversie, en dan laadt de app niet.

**Oordelen (findings) rekenen alleen mee met een engine die ze kent**, met de methode
`executeMultipleWithTraceAndFindings`. De engine op main heeft die nog niet: de app rekent dan
zonder de oordelen, en een scenario met findings faalt met een melding daarover. Heeft de regeling
open termen met `decided_per_case_by`, meld dit dan bij het opleveren.

De korte naam en de volle naam van een regelwerk pas je aan in `regeling.config.json`
(`ververs` laat ze staan). Een scenario-bestand gaat alleen mee als alle regelwerken die het
laadt in het stelsel zitten.

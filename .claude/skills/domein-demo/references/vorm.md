# De vorm: presentatie met de demo erachter

Een sessie over een casus heeft een verhaal nodig en het bewijs. Deze omgeving zet die in één app:
de presentatie vertelt het verhaal in dia's, de tabbladen laten zien dat het klopt. De vorm is voor
elke casus gelijk, zodat wie er één heeft gezien de volgende meteen kan lezen. Ze geldt voor beide
startpunten van de skill.

## Waarom deze vorm

- **Eén scherm voor verhaal en bewijs.** Wie tussen een diaprogramma en een browser wisselt,
  verliest de zaal.
- **De presentatie is geen tabblad.** Ze is een stand van de app: de pill opent en sluit haar. De
  tabbalk gaat daardoor alleen over de demo.
- **Je raakt je plek niet kwijt.** De dia wordt onthouden, dus een uitstap naar de demo kost niets.
- **Elke bewering heeft een plek waar je haar laat zien.** Een dia met een bewering heeft een knop
  "Laat zien" naar een tabblad. Is die plek er niet, laat de dia dan weg of bouw de plek.
- **Alleen wat het verhaal draagt.** Achtergrond hoort op een dia of in het dossier, niet in de
  navigatie. Voeg een tabblad alleen toe als een dia ernaar wijst.

## De balk en de presentatieknop

Links in de balk staat de pill, daarnaast de tabbladen. Rechts staat niets.

- **Vorm:** een rustige pill: neutraal getint vlak, volledig rond, hoogte van een md-control,
  icoon `display` en de tekst "Presentatie", met de teller (`9/12`) in een klein wit vlakje. In de
  presentatie: icoon `dismiss` en "Sluit presentatie", zonder teller.
- **Gedrag:** openen gaat naar de dia waar je was; sluiten gaat terug naar het tabblad waar je
  vandaan kwam. De dia blijft bewaard zolang het browsertabblad open is, ook na herladen. De
  teller verschijnt pas als de presentatie één keer geopend is.
- **Waar het staat:** `src/App.vue` (de pill en zijn stijl) en `src/lib/presentatieStand.js` (de
  gedeelde stand: dia, aantal, terug).

De dia's zijn gegevens in `src/data/dias.js`; `src/views/PresentatieView.vue` tekent ze in een vlak
van 16:9, dat afknipt wat niet past. De soorten inhoud en hun velden staan in `dias.md`.

## Van stap in de analyse naar plek in de omgeving

| Stap van de stelselanalyse | Wat het oplevert | Waar het landt |
|---|---|---|
| Afbakenen | De beslissing, de vragen, de artikelen per vraag | Dia's over de regeling (`lijst` en `keten`) |
| Harvesten | Artikelen als tekst, met verwijzingen | Regelwerken: de tekst |
| Versie controleren | Tekst gelijk aan de geldende tekst, of drift | Een dia over de modellering; bij drift een bevinding |
| Verrijken | Per stukje tekst: binding, open term, markering of model | Regelwerken: het model naast de tekst |
| Verbanden leggen | Bindingen, delegaties (implements), hooks | De graaf; dia's over de techniek, met een schema |
| Oordelen aanwijzen | Open termen die de uitvoerder zelf invult | De rol van de behandelaar |
| Testen | Scenario's met een label voor hun bron | De situaties om uit te kiezen; de dia over de tests |
| Bevindingen indelen | Fout in het model, fout in de wet, beperking van de engine, of bewust open | Het dossier; een dia als het de zaal aangaat |
| Begrippen afleiden | Per begrip de wettekst met de vindplaats | Begrippen |

Wat geen plek heeft in deze tabel, hoort in het dossier en niet in de app.

Bij Regelwerken staan de letterlijke tekst en het model altijd naast elkaar, nooit achter een
schakelaar: het verschil tussen wat de wet zegt en wat is toegevoegd moet in één blik te zien
zijn. Een artikel dat niet uitvoerbaar is gemaakt, toont alleen tekst en zegt dat.

## Wat per casus verschilt, en wat niet

- **Verschilt:** de titel, de organisatie, de naam van het tabblad waar de casus wordt doorlopen
  ("Aanvragen", "Inschrijven", "Toetsen"), en de inhoud van dia's en tabbladen.
- **Blijft gelijk:** de pill links, de presentatie als gegevens, "Laat zien" per dia, en de kleuren
  in de schema's: wet blauw, besluit paars, beleid oranje, algemene wet groen.
- Getallen op een dia zijn geteld, met de datum van de telling als commentaar bij de dia.

## Onderdelen van het design system

De app gebruikt `@nldd/design-system` (namen beginnen met `nldd-`) en zijn tokens; eigen stijl
alleen waar het systeem niets heeft (de pill, de dia's, de schema's). Zoek een onderdeel of icoon
op in `node_modules/@nldd/design-system/custom-elements.json` voordat je het gebruikt: een naam
die niet bestaat, tekent niets en geeft geen fout.

## Nalopen in de browser

- [ ] De pill opent de presentatie op de onthouden dia en sluit naar het tabblad waar je was.
- [ ] Geen dia loopt over (meetscript in `dias.md`).
- [ ] Elke dia met een bewering heeft "Laat zien" naar een tabblad waar het te zien is.
- [ ] Er staat geen `%%` meer in de app.
- [ ] Licht en donker zijn beide bekeken.

Een scherm dat niet in de browser is bekeken, is niet af; zeg dat dan ook.

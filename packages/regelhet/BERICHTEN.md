# Berichten: het template

Een bericht aan de burger volgt uit het uitvoeren van de wet. Een bericht dat een besluit bekendmaakt, bevat de outputs van het besluit (`produces.outputs`) en elke output van elke hook die op stage `BEKENDMAKING` van dat besluit vuurt, uit de wet of uit het beleid. Wat er moet staan, zegt dus het regelwerk. Het template zegt alleen hoe het eruitziet.

Drie bestanden naast het regelwerk, elk met één taak:

| bestand | wat | van wie |
|---|---|---|
| `ui_spec.yaml` | het formulier: welke velden, wie ze vult, wat de burger ziet | het bestuursorgaan, per proces |
| `berichten.yaml` | **de templates**: per besluit, indiening of feit de plek, het NLDD-element en de vaste woorden van elke output | het bestuursorgaan, per proces |
| `berichtteksten.yaml` | **de huisstijl**: wie tekent, het briefhoofd, de namen van de kanalen, het woord voor een herroepen besluit | het bestuursorgaan |

Het manifest (`bron.yaml`) noemt de laatste twee onder `berichten` en `berichtteksten`. De server leest ze met `src/berichten.rs` van de poc-crate en geeft ze aan de schermen onder `berichten` in `GET /api/formulier`. Eén component toont elk bericht: `frontend-regelhet/src/gedeeld/Bericht.vue`, met de logica in `gedeeld/bericht.ts`.

## Een template

```yaml
templates:
  - id: beschikking
    naam: beschikking
    besluit: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49
    titel: Besluit op uw aanvraag om een gehandicaptenparkeerkaart
    onderwerp:                          # een zin per waarde van een output
      toont: gehandicaptenparkeerkaart_verstrekt
      tekst: {'true': U krijgt een gehandicaptenparkeerkaart, 'false': U krijgt geen gehandicaptenparkeerkaart}
    geadresseerde: [naam_aanvrager, adres_aanvrager]
    ondertekenaar: beslisser            # een rol uit de huisstijl
    kanaal: wijze_van_toezending        # de output die de weg noemt (gegeven door het beleid)
    aanhef: Geachte heer of mevrouw,
    delen:
      - toont: gehandicaptenparkeerkaart_verstrekt
        nldd: nldd-box
        kop: Ons besluit
        tekst:
          'true': Wij verstrekken u een gehandicaptenparkeerkaart. De kaart is geldig tot en met {kaart_geldig_tot}.
          'false': Wij wijzen uw aanvraag om een gehandicaptenparkeerkaart af.
      - {uit: keten, nldd: nldd-rich-text, kop: Waarom wij zo besluiten}
      - {toont: wettelijk_voorschrift, nldd: nldd-list, kop: Grondslag}
      - {toont: namens_bestuursorgaan, nldd: nldd-text, tekst: 'Namens {namens_bestuursorgaan}'}
      - toont: rechtsmiddel
        nldd: nldd-box
        kop: Bent u het niet eens met dit besluit?
        tekst:
          BEZWAAR: U kunt bezwaar maken. Dat kan {rechtsmiddel_door}, bij {rechtsmiddel_bij}, uiterlijk op {termijn_einddatum}.
          BEROEP: U kunt beroep instellen. Dat kan {rechtsmiddel_door}, bij {rechtsmiddel_bij}, uiterlijk op {termijn_einddatum}.
    slot: Met vriendelijke groet,
```

- **De binding.** Een template hoort bij precies één vastlegging: het besluit van een artikel (`besluit`), de indiening die een artikel vestigt (`indiening`) of een feit dat een artikel eist (`feit`). Een vastlegging zonder template krijgt geen bericht; er is geen standaardbericht om op terug te vallen.
- **De delen** staan in de volgorde van de brief. Een deel toont een output (`toont`), of een paar als lijst, of de keten van het besluit (`uit: keten`), met een NLDD-element: `nldd-rich-text`, `nldd-box`, `nldd-list`, `nldd-table` of `nldd-text`. Het element bepaalt het kader en de lopende tekst; of een waarde als lijst of als tabel verschijnt, volgt uit haar vorm: een lijst van rijen wordt een tabel.
- **De woorden.** `tekst` is één zin, of een zin per waarde van de output. Tussen accolades staat een output of een veld van de vastlegging; het scherm schrijft een datum, een bedrag of een artikel uit. Het template rekent niet en kent geen artikel. "Binnen zes weken" staat er niet in: de dag komt uit artikel 3:45.
- **Een output die `null` is**, laat zijn deel weg: zonder mandaatbesluit geeft artikel 10:10 `null`, en staat er geen "Namens". Een lege zin bij een waarde laat het deel ook weg.
- **De motivering.** Artikel 3:47, eerste lid, eist dat de motivering bij de bekendmaking wordt vermeld, en 7:12, eerste lid, eist dat bij de beslissing op bezwaar. Dat is een plicht en geen output, dus het deel noemt geen output. `uit: keten` toont de keten van het besluit uit de trace van de engine: per ingevuld begrip de waarde, en wie het invulde (het beleid met zijn artikel, of het bestuursorgaan zelf). Een concept van een taalmodel (`src/vlam.rs`) stelt de medewerker alleen iets voor; het vult nooit een deel.

## Opties van een template

Een template kan meer zeggen dan zijn delen. Elke optie is vrij; zonder haar ziet de brief eruit als hierboven.

```yaml
    volgorde: [besluit, motivering, slot, ondertekening, rechtsmiddel, slotregel]
    slotregel: 'Bezwaar kan tot en met {termijn_einddatum}.'
    sleutels:
      aanvuldag: {feit: 'voorbeeldbeleid#12#aanvulling_gevraagd', veld: uiterlijk_op}
    delen:
      - id: besluit
        toont: toegekend
        nldd: nldd-box
        kop: Ons besluit
        kop_bij: {met_voorwaarden: Ons besluit, met voorwaarden}
      - {id: rechtsmiddel, toont: [rechtsmiddel, termijn_einddatum], nldd: nldd-list, punten_als: letters}
      - {id: posten, toont: posten, nldd: nldd-table, groep: jaar, groepkop: ['Over {jaar}', 'Aanvraag van {dagtekening}']}
```

- **`volgorde`** zet de brief in een andere volgorde dan die van de delen. Het noemt elk deel bij zijn `id` en verder alleen de plekken `slot`, `ondertekening` en `slotregel`, zodat het rechtsmiddel onder de ondertekening kan staan. Met een volgorde heeft elk deel een `id` dat erin staat, en geen naam staat er twee keer in. Een plek die de volgorde niet noemt, komt na de genoemde.
- **`slotregel`** is een kleine regel onder de ondertekening, met sleutels zoals elke tekst.
- **`kop_bij`** geeft een deel een andere kop zolang een naam van de vastlegging `true` is. Van meer voorwaarden die gelden, telt de eerste op naam. Zo'n deel heeft ook een eigen `kop`.
- **`punten_als`** zet `letters` of `cijfers` voor de regels van een lijst; `bolletjes` is wat een lijst zonder deze optie doet.
- **`groep` en `groepkop`** delen een tabel in blokken, één per waarde van het veld `groep`. De kop van een blok bestaat uit de regels van `groepkop`, gevuld uit de eerste rij van het blok. Een naam die de rij niet heeft, leest het scherm uit de vastlegging, zoals elke sleutel; zonder waarde staat er een zichtbaar gat en is het bericht niet in orde. Zonder `groepkop` is de kop de waarde van `groep`.
- **`sleutels`** geeft een naam tussen accolades een eigen bron (een `Sleutelbron`): een veld van de vastlegging of van wat zij beantwoordt (`veld`), een output van de vastlegging (`uitkomst`), of een veld van een ander feit (`feit` met `veld`). Dat laatste is het feit dat dezelfde cel over dezelfde indiening vastlegde, niet na de vastlegging van het bericht; van twee telt het laatste. Zo noemt een besluit de dag waarop een eerder herstelverzoek om aanvulling vroeg. Een deel dat zo'n sleutel toont, valt weg als er geen zulk feit is, net als een deel met een output die `null` is. De beschikking op de aanvraag om een gehandicaptenparkeerkaart doet dat met `aanvuldag`.

De server weigert een volgorde met een onbekende naam, een `punten_als` buiten die drie, een `groepkop` zonder `groep`, en een `feit` dat geen `<regelwerk>#<artikel>#<feit>` is, geen `veld` noemt, of een feit noemt dat het artikel niet eist of dat dat veld niet heeft.

## Een bericht dat niet bij een besluit hoort

Een bericht bij een indiening of een feit eist de wet niet, dus het volgt uit het beleid.

- **De ontvangstbevestiging.** Artikel 2:17, eerste lid, onder a, eist in een portaal geen bevestiging. Het beleid van Wilgendaal kiest er wel een, met een hook op elke aanvraag die `ontvangst_bevestigen` geeft. Het template noemt die output onder `volgt_uit`, en het bericht gaat alleen als zij `true` is.
- **Het herstelverzoek.** Artikel 4:5 eist geen brief maar de gelegenheid om aan te vullen, binnen een termijn van het bestuursorgaan. Artikel 12 van het beleid legt het verzoek vast als feit, met wat ontbreekt en tot welke dag; het template toont die twee.

## De controle

De server controleert de templates bij het laden van een bron tegen de wet van de casus op haar speeldatum, en `just regelhet-check` doet hetzelfde (`controleer` in `src/berichten.rs`). Voor elk besluit waarvan de procedure een stage `BEKENDMAKING` heeft, weigert zij:

- een besluit zonder template;
- een output die het bericht moet tonen, zonder plek in het template;
- een plek voor een output die het besluit en zijn hooks niet geven;
- twee templates op hetzelfde besluit, dezelfde indiening of hetzelfde feit;
- een besluit waarvan de procedure op de speeldatum niet geldt, omdat het regelwerk dat haar geeft dan geen versie heeft.

Geen outputnaam is voor de controle bijzonder. Het rechtsmiddel staat in het bericht omdat de hook van artikel 3:45 van de Awb (in `corpus/regulation`) het op stage `BEKENDMAKING` geeft, net als elke andere mededeling. Welke indieningen tegen een besluit openstaan, leest de server niet uit die output: hij voert het artikel dat op de indiening beslist hypothetisch uit, met het besluit als het bestreden besluit en al het andere onbekend (`src/rechtsmiddel.rs` van de poc-crate).

Een sleutel of veld dat niets in de wet noemt, weigert zij ook. Een geweigerde bron houdt haar casussen, maar geen vastlegging toont een bericht. De server geeft de redenen mee onder `berichten.weigering`, en het scherm van de medewerker toont ze waar anders "Bericht verzenden" zou staan. CI draait de controle over de manifesten die `just regelhet-check-all` noemt.

Wat de wet over een template zegt zonder dat een bericht daardoor fout is, is een **opmerking** (`berichten.opmerkingen`, per template). Voorbeelden zijn een zin bij de waarde `ja` van een output die alleen `true` of `false` kan zijn, en een kop van een blok die een naam noemt die geen kolom van de rijen is en niets in de wet. Opmerkingen weigeren niets. De medewerker ziet ze als een stille regel boven het bericht, de burger ziet ze niet, en ze gaan niet mee in de bevroren inhoud van een verzonden bericht.

Wat alleen per vastlegging te zien is, staat in het bericht als fout: een waarde waarvoor het template geen zin heeft, een output die de engine onbepaald liet, of een deel met `uit: keten` terwijl de keten van het besluit ontbreekt, bijvoorbeeld omdat het ophalen ervan mislukte. Het scherm van de medewerker zegt het naast "Bericht verzenden" en verzendt niet; de burger ziet dat het bericht niet in orde is.

## Verzenden en doorsturen

Een bericht dat uitgaat is een **vastlegging**, geen weergave die steeds opnieuw wordt opgebouwd. `berichten.yaml` zegt onder `verzending` welk feit dat is:

```yaml
verzending:
  feit: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_verzonden'
  doorsturen: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_doorgestuurd'
  velden:
    bsn_aanvrager: {veld: bsn_aanvrager}   # over wie het gaat: zo staat het in haar dossier
```

Elk veld onder `velden` is een `Sleutelbron`, net als een sleutel van een template: `veld`, `uitkomst`, of `feit` met `veld` (`bronWaarde` in `gedeeld/bericht.ts`). De controle toetst die bron tegen de wet zoals bij een sleutel.

- **Verzenden** legt het feit vast in de kroniek van de afzender, met het template, de vastlegging waar het bij hoort, het kanaal, de dag en de **bevroren inhoud**: het bericht zoals de burger het leest, met een SHA-256-hash ervan (`verzendvelden` en `bevries` in `gedeeld/bericht.ts`). Een latere wijziging van het template, de huisstijl of de vastlegging verandert een verzonden bericht niet. Een nieuw bericht vervangt het vorige met een verwijzing (`vervangt`).
- De **dag van verzending** is de dag van bekendmaking (Awb 3:41). De burger ziet het bericht onder "Mijn berichten" in haar dossier; de medewerker ziet boven het besluit de verzonden versie, met de dag en de hash.
- **Doorsturen** is een feit van hetzelfde artikel, met dezelfde parameters als de ontvangst bij de andere cel, zoals de rechtbank. De kern levert het af zoals elk feit tussen cellen. Van twee feiten met dezelfde parameters is het eerstgenoemde in `requires` het verzonden feit en het latere de ontvangst.

## Een nieuw template toevoegen

1. **Zoek de vastlegging.** Bij een besluit zegt de controle het al: elk besluit dat bekendgemaakt wordt, vraagt een template. Bij een indiening of feit hoort eerst het beleid dat het bericht kiest in het regelwerk.
2. **Geef elke output een plek.** Draai `just regelhet-check <manifest>`: de controle noemt elke output zonder plek, met het artikel dat haar geeft.
3. **Schrijf de woorden**, met een zin per waarde waar dat beter leest. Geen zin die de wet navertelt; een waarde uit de wet staat tussen accolades.
4. **Bewijs het.** `tests/berichten.rs` laat de vastlegging ontstaan en toetst dat elke output die het template noemt, een waarde vindt; `gedeeld/bericht.test.ts` toetst de opbouw. Of de uitkomsten bij elkaar passen, toetst een scenario naast het regelwerk.

## De casussen

`berichten.yaml` van Wilgendaal heeft een template voor de beschikking op de aanvraag om een kaart (BABW artikel 49), het duplicaat (artikel 52), de bedrijfsparkeervergunning (artikel 2 van de fictieve parkeerverordening) en de beslissing op bezwaar (Awb 7:11), met de ontvangstbevestiging en het herstelverzoek uit het beleid. Groningen (`iit-groningen/berichten.yaml`) heeft er een voor de individuele inkomenstoeslag (Participatiewet artikel 36) en de beslissing op bezwaar. Verzenden en doorsturen gaan in Wilgendaal langs artikel 13 van het fictieve beleid.

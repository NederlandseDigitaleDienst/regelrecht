# Berichten: het template

Een bericht aan de burger volgt uit het uitvoeren van de wet. Een bericht dat een besluit bekendmaakt, bevat de outputs van het besluit (`produces.outputs`) en elke output van elke hook die op stage `BEKENDMAKING` van dat besluit vuurt, uit de wet of uit het beleid. Wat er moet staan, zegt dus het regelwerk. Het template zegt alleen hoe het eruitziet.

Drie bestanden naast het regelwerk, elk met één taak:

| bestand | wat | van wie |
|---|---|---|
| `ui_spec.yaml` | het formulier: welke velden, wie ze vult, wat de burger ziet | het bestuursorgaan, per proces |
| `berichten.yaml` | **de templates**: per besluit, indiening of feit de plek, het NLDD-element en de vaste woorden van elke output | het bestuursorgaan, per proces |
| `berichtteksten.yaml` | **de huisstijl**: wie tekent, het briefhoofd, de namen van de kanalen, het woord voor een herroepen besluit | het bestuursorgaan |

Het manifest (`bron.yaml`) noemt de laatste twee onder `berichten` en `berichtteksten`. De server leest ze met `src/berichten.rs` van de poc-crate en geeft ze aan de schermen onder `berichten` in `GET /api/formulier`. De schermen die een bericht opbouwen, komen met `frontend-regelhet`.

## Een template

```yaml
templates:
  - id: beschikking
    naam: beschikking
    besluit: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49
    titel: Besluit op uw aanvraag om een gehandicaptenparkeerkaart
    onderwerp:                          # een zin per waarde van een output
      toont: soort_besluit
      tekst: {TOEKENNING: U krijgt een gehandicaptenparkeerkaart, 'algemene_wet_bestuursrecht#AFWIJZING': U krijgt geen gehandicaptenparkeerkaart}
    geadresseerde: [naam_aanvrager, adres_aanvrager]
    ondertekenaar: beslisser            # een rol uit de huisstijl
    kanaal: wijze_van_toezending        # de output die de weg noemt (gegeven door het beleid)
    aanhef: Geachte heer of mevrouw,
    delen:
      - toont: gehandicaptenparkeerkaart_verstrekt
        nldd: nldd-box
        kop: Ons besluit
        tekst:
          'true': Wij verstrekken u een gehandicaptenparkeerkaart. Hoe lang de kaart geldig is, rekenen wij vanaf de dag waarop wij haar aan u uitreiken.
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
- **De woorden.** `tekst` is één zin, of een zin per waarde van de output. De sleutel is de waarde zoals de output haar geeft: een variant die een ander regelwerk declareert, staat er onder haar volle naam (`algemene_wet_bestuursrecht#AFWIJZING`), een eigen variant onder haar korte. Tussen accolades staat een output of een veld van de vastlegging; het scherm schrijft een datum, een bedrag of een artikel uit. Het template rekent niet en kent geen artikel. "Binnen zes weken" staat er niet in: de dag komt uit artikel 3:45.
- **Een output die `null` is**, laat zijn deel weg: zonder mandaatbesluit geeft artikel 10:10 `null`, en staat er geen "Namens". Een lege zin bij een waarde laat het deel ook weg.
- **De motivering.** Artikel 3:47, eerste lid, eist dat de motivering bij de bekendmaking wordt vermeld, en 7:12, eerste lid, eist dat bij de beslissing op bezwaar. Dat is een plicht en geen output, dus het deel noemt geen output. `uit: keten` toont de keten van het besluit uit de trace van de engine: per ingevuld begrip de waarde, en wie het invulde (het beleid met zijn artikel, of het bestuursorgaan zelf).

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
- **`kop_bij`** geeft een deel een andere kop zolang een naam van de vastlegging `true` is. Gelden er meer voorwaarden, dan telt de voorwaarde waarvan de naam in alfabetische volgorde vooraan staat. Zo'n deel heeft ook een eigen `kop`.
- **`punten_als`** zet `letters` of `cijfers` voor de regels van een lijst; `bolletjes` is wat een lijst zonder deze optie doet.
- **`groep` en `groepkop`** delen een tabel in blokken, één per waarde van het veld `groep`. De kop van een blok bestaat uit de regels van `groepkop`, gevuld uit de eerste rij van het blok. Een naam die de rij niet heeft, leest het scherm uit de vastlegging, zoals elke sleutel; zonder waarde staat er een zichtbaar gat en is het bericht niet in orde. Zonder `groepkop` is de kop de waarde van `groep`.
- **`sleutels`** geeft een naam tussen accolades een eigen bron (een `Sleutelbron`): een veld van de vastlegging of van wat zij beantwoordt (`veld`), een output van de vastlegging (`uitkomst`), of een veld van een ander feit (`feit` met `veld`). Dat laatste is het feit dat dezelfde cel over dezelfde indiening vastlegde, niet na de vastlegging van het bericht; van twee telt het laatste. Zo kan een besluit de dag noemen waarop een eerder verzoek om aanvulling vroeg. Een deel dat zo'n sleutel toont, valt weg als er geen zulk feit is, net als een deel met een output die `null` is.

De server weigert een volgorde met een onbekende naam, een `punten_als` buiten die drie, een `groepkop` zonder `groep`, en een `feit` dat geen `<regelwerk>#<artikel>#<feit>` is, geen `veld` noemt, of een feit noemt dat het artikel niet eist of dat dat veld niet heeft.

## Een bericht dat niet bij een besluit hoort

Een bericht bij een indiening of een feit eist de wet niet, dus het volgt uit het beleid.

- **De ontvangstbevestiging.** Artikel 2:17, eerste lid, onder a, eist in een portaal geen bevestiging. Het beleid van Wilgendaal kiest er wel een, met een hook op elke aanvraag die `ontvangst_bevestigen` geeft. Het template noemt die output onder `volgt_uit`, en het bericht gaat alleen als zij `true` is.

## De controle

De server controleert de templates bij het laden van een bron tegen de wet van de casus op haar speeldatum, en `just regelhet-check` doet hetzelfde (`controleer` in `src/berichten.rs`). Voor elk besluit waarvan de procedure een stage `BEKENDMAKING` heeft, weigert zij:

- een besluit zonder template;
- een output die het bericht moet tonen, zonder plek in het template;
- een plek voor een output die het besluit en zijn hooks niet geven;
- twee templates op hetzelfde besluit, dezelfde indiening of hetzelfde feit;
- een besluit waarvan de procedure op de speeldatum niet geldt, omdat het regelwerk dat haar geeft dan geen versie heeft.

Geen outputnaam is voor de controle bijzonder. Het rechtsmiddel staat in het bericht omdat de hook van artikel 3:45 van de Awb (in `corpus/regulation`) het op stage `BEKENDMAKING` geeft, net als elke andere mededeling.

Een sleutel of veld dat niets in de wet noemt, weigert zij ook. Een geweigerde bron houdt haar casussen, maar geen vastlegging toont een bericht. De server geeft de redenen mee onder `berichten.weigering`, en het scherm van de medewerker toont ze waar anders "Bericht verzenden" zou staan. CI draait de controle over de manifesten die `just regelhet-check-all` noemt.

Wat de wet over een template zegt zonder dat een bericht daardoor fout is, is een **opmerking** (`berichten.opmerkingen`, per template). Voorbeelden zijn een zin bij de waarde `ja` van een output die alleen `true` of `false` kan zijn, en een kop van een blok die een naam noemt die geen kolom van de rijen is en niets in de wet. Opmerkingen weigeren niets. De medewerker ziet ze als een stille regel boven het bericht, de burger ziet ze niet, en ze gaan niet mee in de bevroren inhoud van een verzonden bericht.

Wat alleen per vastlegging te zien is, staat in het bericht als fout: een waarde waarvoor het template geen zin heeft, een output die de engine onbepaald liet, of een deel met `uit: keten` terwijl de keten van het besluit ontbreekt, bijvoorbeeld omdat het ophalen ervan mislukte. Het scherm van de medewerker zegt het naast "Bericht verzenden" en verzendt niet; de burger ziet dat het bericht niet in orde is.

## Verzenden en doorsturen

Een bericht dat uitgaat, is een **vastlegging** en geen weergave die steeds opnieuw wordt opgebouwd. `berichten.yaml` kan onder `verzending` zeggen welk feit dat is, met het feit van doorsturen ernaast:

```yaml
verzending:
  feit: 'voorbeeldbeleid#13#bericht_verzonden'
  doorsturen: 'voorbeeldbeleid#13#bericht_doorgestuurd'
  velden:
    bsn_aanvrager: {veld: bsn_aanvrager}   # over wie het gaat: zo staat het in haar dossier
```

Elk veld onder `velden` is een `Sleutelbron`, net als een sleutel van een template. De controle toetst die bron tegen de wet zoals bij een sleutel. Het beleid van Wilgendaal heeft zo'n feit nog niet, dus `berichten.yaml` van Wilgendaal zegt nog niets onder `verzending`.

## Een nieuw template toevoegen

1. **Zoek de vastlegging.** Bij een besluit zegt de controle het al: elk besluit dat bekendgemaakt wordt, vraagt een template. Bij een indiening of feit hoort eerst het beleid dat het bericht kiest in het regelwerk.
2. **Geef elke output een plek.** Draai `just regelhet-check <manifest>`: de controle noemt elke output zonder plek, met het artikel dat haar geeft.
3. **Schrijf de woorden**, met een zin per waarde waar dat beter leest. Geen zin die de wet navertelt; een waarde uit de wet staat tussen accolades.
4. **Bewijs het.** `just regelhet-check-all` houdt elk template tegen de wet. Of de uitkomsten bij elkaar passen, toetst een scenario naast het regelwerk.

## De casussen

`berichten.yaml` van Wilgendaal heeft een template voor de beschikking op de aanvraag om een kaart (BABW artikel 49) en voor de beslissing op bezwaar (Awb 7:11), met de ontvangstbevestiging uit het beleid.

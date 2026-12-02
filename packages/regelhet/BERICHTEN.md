# Berichten: het template

Een bericht aan de burger volgt uit een **vastlegging** in de kroniek: een besluit, een indiening of een feit. Wat er in het bericht staat, komt uit die vastlegging en uit de wet. De tekst komt uit een register van het bestuursorgaan. Nergens staat een zin los van de gegevens: zo kan een besluit niet "positief beoordeeld" en "€ 0,00" zeggen terwijl de bijlage op een ander bedrag uitkomt.

Drie bestanden, elk met één taak:

| bestand | wat | van wie |
|---|---|---|
| `ui_spec.yaml` | het formulier: welke velden, wie ze vult, wat de burger ziet | het bestuursorgaan, per proces |
| `berichten.yaml` | **de berichtenspec**: welk bericht uit welke vastlegging volgt, en hoe het uit die vastlegging wordt opgebouwd | het bestuursorgaan, per proces |
| `berichtteksten.yaml` | **de tekstlaag**: de standaardteksten van de berichten, met sleutels | het bestuursorgaan (een register) |

Het manifest (`bron.yaml`) noemt de twee laatste onder `berichten` en `berichtteksten`. De server leest ze met `src/berichten.rs` van de poc-crate en geeft ze aan de schermen onder `berichten` in `GET /api/formulier`. Eén component toont elk bericht: `frontend-regelhet/src/gedeeld/Bericht.vue`, met de logica in `gedeeld/bericht.ts`.

## Het template

Elk bericht heeft dezelfde vorm: een berichtsoort met een binding, een wettelijk skelet van delen, een tekstlaag met sleutels, een status en een kanaal, en invarianten.

### 1. De berichtsoort en haar binding aan de vastlegging

```yaml
berichtsoorten:
  - id: beschikking
    naam: beschikking
    patroon: beschikking            # het wettelijke skelet, zie 2
    vastlegging:
      rol: besluit                  # besluit | indiening | vastlegging
      artikel: 'regelwerk#49'       # het artikel van de vastlegging
      feit: 'regelwerk#12#feit'     # alleen bij rol: vastlegging
      rechtskarakter: BESCHIKKING   # wat het artikel voortbrengt (produces)
      uitkomst: kaart_verstrekt     # de uitkomst die het besluit draagt
      stap: besluit                 # de stap in de kroniek
    sjabloon: beschikking_kaart     # het sjabloon in de tekstlaag, zie 3
```

Het scherm zoekt bij een vastlegging de berichtsoort met dezelfde rol en hetzelfde artikel, en bij een feit hetzelfde feit. Volgen uit de besluiten van één artikel twee berichtsoorten, zoals een buitenbehandelingstelling naast de beschikking, dan zegt `vastlegging.als` onder welke voorwaarde op de vastlegging (een `uitkomst` of `veld` met een toets) deze berichtsoort geldt; de eerste die past, telt. Een besluit zonder berichtsoort krijgt de delen die de Awb van elk besluit vraagt, gevuld uit de wet; een andere vastlegging zonder berichtsoort krijgt geen bericht.

### 2. De delen: het wettelijke skelet

Een patroon zegt welke delen de wet eist. De server weigert een berichtsoort waarin zo'n deel ontbreekt.

| patroon | delen die de wet eist |
|---|---|
| `beschikking` | dictum (Awb 1:3), grondslag (3:47), motivering (3:46), ondertekening (10:10), rechtsmiddelen (3:45) |
| `beslissing_op_bezwaar` | dictum (7:11), motivering (7:12), ondertekening (10:10), rechtsmiddelen (3:45) |
| `buitenbehandelingstelling` | dictum (4:5), motivering (3:46), ondertekening (10:10), rechtsmiddelen (3:45) |
| `ontvangstbevestiging` | dictum (2:17) |
| `herstelverzoek` | dictum (4:5), specificatie (4:5): wat ontbreekt en tot wanneer |
| `mededeling` | geen |

Per deel:

```yaml
    delen:
      - id: dictum
        plek: dictum               # de plek, en daarmee de volgorde
        vereist_door: 'Awb 1:3'    # het artikel dat het deel eist
        bron: {tekst: [Ons besluit]}
        als: toekenning            # alleen als deze sleutel waar is
        nldd: nldd-box             # het element van het design system
        titel: Uw kaart            # een kop, als het sjabloon er geen geeft
```

- **`plek`** is een van `kop`, `inleiding`, `dictum`, `grondslag`, `motivering`, `onderbouwing`, `specificatie`, `mededeling`, `ondertekening`, `rechtsmiddelen`, `slotregel`, `bijlage`. De plek bepaalt de **volgorde**: een bericht toont zijn delen in deze volgorde, in welke volgorde de spec ze ook noemt. Een berichtsoort kan haar plekken een eigen volgorde geven, zie hieronder.
- **`bron`** zegt waar de inhoud vandaan komt; meer dan één mag:
  - `tekst`: alinea's van het sjabloon, op kop (`''` voor de alinea's zonder kop) of op positie (een getal);
  - `regels`: velden van de vastlegging of van het stuk waarop zij antwoordt, met hun waarde;
  - `tabel`: een specificatie, met `rijen` (sleutels met een bedrag) en een `totaal`;
  - `bijlage`: een tabel in kolommen, zie hieronder;
  - `wet`: wat de wet geeft: `grondslag` (het artikel van het besluit), `keten` (de artikelen die het besluit toepaste), `rechtsmiddelen` (wat de wet tegen het besluit toelaat, met de laatste dag) of `ondertekening` (de afzender, onder mandaat met "namens deze", Awb 10:10).
- **`nldd`** is een van `nldd-rich-text`, `nldd-box`, `nldd-table`, `nldd-list`, `nldd-identity`, `nldd-text`. Een element dat het scherm niet kent, weigert de server.

Een deel dat de wet eist en leeg blijft, staat in het bericht als **"Dit onderdeel ontbreekt"**, met het artikel erbij.

**Een eigen volgorde en een slotregel.** Met `volgorde` op de berichtsoort staan haar plekken in die volgorde, bijvoorbeeld de rechtsmiddelen vóór de ondertekening. De plek `slotregel` is voor een regel onder de ondertekening, zoals wanneer het bericht is vastgesteld en klaargezet: een alinea van het sjabloon met sleutels, getoond als kleine tekst zonder kop.

```yaml
  - id: beschikking
    volgorde: [kop, inleiding, dictum, grondslag, motivering, rechtsmiddelen, ondertekening, slotregel, bijlage]
    sleutels:
      besluitdag: {veld: besluit_datum, eigen: true, vorm: datum}
      klaardag: {veld: bekendmaking_datum, eigen: true, vorm: datum}
    delen:
      - {id: stand, plek: slotregel, bron: {tekst: [Stand]}, nldd: nldd-text}
# tekstlaag
      - {kop: Stand, tekst: 'Vastgesteld op {besluitdag} · klaargezet op {klaardag}'}
```

De server weigert een `volgorde` die een plek noemt die geen plek is, een plek twee keer noemt, de plek van een deel weglaat, `kop` niet vooraan zet of `bijlage` niet achteraan: een bijlage sluit het bericht, op een eigen blad.

**Een bijlage in kolommen.** Een deel met `bron.bijlage` toont rijen in kolommen, zoals een berekening per post. De rijen komen uit het model: een sleutel waarvan de waarde rijen zijn, of rijen die de spec uit sleutels bouwt (`velden`, eventueel onder `als`). Elke kop en elke cel komt uit de tekstlaag (`bijlagen.<labels>`), met de velden van een rij tussen accolades; de spec noemt alleen velden en tekstsleutels.

```yaml
      - id: berekening
        plek: bijlage
        bron:
          bijlage:
            labels: per_post          # de teksten in de tekstlaag, onder bijlagen
            rijen: posten             # een sleutel met de rijen uit het model
            groep: soort              # een blok per waarde van dit veld, met de tekst 'groep' als kop
            bedrag: bedrag            # het bedrag van een rij; zonder dit veld geen sommen
            bedragen: [per_eenheid, bedrag]   # velden die in eurocent staan
            kolommen:
              - {kop: kop_post, tekst: cel_post}
              - {kop: kop_aantal, tekst: cel_aantal, onder: cel_deel, onder_als: {veld: deel, groter_dan: 1}}
            totaal: modeltotaal       # de sleutel waarvan de waarde het totaal is
```

Een naam tussen accolades in een tekst van een bijlage is een veld van de rij. Heeft de rij geen veld met die naam en de berichtsoort wel een sleutel, dan is het die sleutel: zo noemt de kop van een blok of de regel van een som wat de vastlegging één keer draagt en niet per rij.

```yaml
# berichten.yaml
    sleutels:
      jaar: {veld: jaar, vorm: tekst}
# tekstlaag
bijlagen:
  per_post:
    groep: '{soort} in {jaar}'          # {soort} uit de rij, {jaar} uit de sleutels
    samen: 'Samen voor {groep} in {jaar}'
```

Voor zo'n sleutel geldt wat overal geldt: zonder waarde staat hij als `[sleutel ontbreekt]` in de bijlage, met een schending. Bouwt de spec de rijen zelf (`velden`), dan kent de server hun velden en meldt hij bij de berichtsoort een naam die geen veld en geen sleutel is. Rijen uit het model kent alleen de vastlegging; een naam die daar veld noch sleutel is, laat de cel leeg.

De kop van een blok is één regel (de tekst `groep`), of de regels die de spec onder `groepkop` noemt: per regel een tekst uit de tekstlaag, gevuld zoals een cel uit de eerste rij van het blok. De regel van de som (`samen`) wordt ook zo gevuld; `{groep}` is daarin de kop van het blok. Met `groepkop` hoeft de tekst `groep` er niet te zijn.

```yaml
# berichten.yaml
            groep: soort
            groepkop: [kop_soort, kop_jaar]   # tekstsleutels, elk een regel
# tekstlaag
bijlagen:
  per_post:
    kop_soort: 'Soort: {soort}'
    kop_jaar: 'Jaar: {jaar}'
    samen: 'Samen voor {soort}'
```

Een bijlage rekent niet. Elk bedrag per rij komt uit het model; de som per blok is de som van zijn rijen (met de tekst `samen`), en het totaal is de waarde van `totaal`. Wat moet gelden is een invariant: de rijen maken samen het totaal, en met `bedrag_is_totaal` op de bijlage is het totaal het bedrag van het besluit. Een bijlage staat in de brief na de ondertekening, en geprint op een eigen blad.

### 3. De tekstlaag en de sleutels

In de berichtenspec staat geen zin. De tekst staat in de tekstlaag, een register van het bestuursorgaan:

```yaml
afzender:
  organisatie: Het college van burgemeester en wethouders van de gemeente Wilgendaal
  in_mandaat: false
  namens: namens deze,          # bij mandaat (Awb 10:10)
  rollen: {beslisser: het college van burgemeester en wethouders}
zinnen:
  bezwaarzin: ', dus uiterlijk op {bezwaardag}'
sjablonen:
  - id: beschikking_kaart
    ondertekenaar: beslisser
    betreft_bij: {toekenning: U krijgt een kaart, afwijzing: U krijgt geen kaart}
    aanhef: Geachte heer of mevrouw,
    alineas:
      - tekst: Op {aanvraagdag} vroeg u een kaart aan.
      - {kop: Ons besluit, als: toekenning, tekst: 'Wij verstrekken u een kaart, geldig tot en met {geldig_tot}.'}
    slot: Met vriendelijke groet,
```

**Een tweede kop en genummerde punten.** Een alinea kan onder een voorwaarde een andere kop tonen (`kop_bij`, per voorwaarde een kop; gelden er meer, dan telt de eerste op naam). Een deel neemt de alinea nog steeds op haar eigen `kop`. De punten van een alinea zijn bolletjes, of met `punten_als` letters (a, b, c) of cijfers.

```yaml
    alineas:
      - kop: Waarom wij zo besluiten
        kop_bij: {afwijzing: Waarom wij uw aanvraag afwijzen}
        tekst: 'U voldoet aan de volgende voorwaarden:'
        punten: [u woont in de gemeente, u vroeg op tijd aan]
        punten_als: letters           # bolletjes (standaard) | letters | cijfers
```

Is de tekstlaag een register van een ander, dan zegt de berichtenspec hetzelfde zonder haar te wijzigen: `kop_uit` op de berichtsoort noemt per voorwaarde het veld van de alinea waarin de andere kop staat, en `punten_als` op een deel geldt voor de alinea's van dat deel die het zelf niet zeggen.

```yaml
# berichten.yaml
    kop_uit: {afwijzing: kop_kort}   # geldt `afwijzing`, dan toont een alinea haar veld `kop_kort`
    delen:
      - {id: motivering, plek: motivering, bron: {tekst: [Waarom wij zo besluiten]}, punten_als: cijfers}
```

De voorwaarde van een kop is een sleutel met een bron, en `punten_als` een van de drie vormen; anders weigert de server.

Een sleutel (`{aanvraagdag}`) of voorwaarde (`als: toekenning`) in de tekst krijgt in de berichtenspec zijn bron. Een sleutel zonder toets mag ook als voorwaarde dienen: de alinea staat dan als hij een waarde heeft.

```yaml
    sleutels:
      toekenning: {uitkomst: kaart_verstrekt, is: true}      # een voorwaarde
      aanvraagdag: {veld: dagtekening, vorm: datum}          # een waarde
      bedrag: {uitkomst: vastgesteld_bedrag, vorm: bedrag}
      totaal: {keten: subsidiebedrag_totaal}                 # een uitkomst uit de keten van het besluit
      beslisdag: {indiening: redelijke_beslistermijn_einddatum, vorm: datum}
      bezwaarzin: {zin: bezwaarzin}                          # een zin uit de tekstlaag
```

De bronnen: `uitkomst` (van de vastlegging), `veld` (van de vastlegging of het stuk waarop zij antwoordt, het dichtstbijzijnde eerst; met `eigen: true` alleen van de vastlegging zelf, zoals de motivering van een beslissing op bezwaar, die niet die van het bestreden besluit is), `feit` met `veld` (een veld van een andere vastlegging, zie hieronder), `keten` (een uitkomst in de keten van het besluit, uit `waarom`), `indiening` (wat een indiening onder haar eigen artikel geeft), `record` (`recorded_on`, `id`, `kenmerk`), `label` (de naam van een veld in de UI-beschrijving), `afzender` (uit de tekstlaag) en `zin` (een zin uit de tekstlaag, die alleen staat als al haar sleutels een waarde hebben). Met een toets (`is`, `gelijk`, `groter_dan`, `gevuld`, `niet_gevuld`) wordt een sleutel een voorwaarde; `alle`, `een_van` en `niet` combineren voorwaarden. `vorm` zegt hoe een waarde wordt geschreven: `bedrag` (eurocent als euro), `datum`, `getal` of `tekst`.

**Een andere vastlegging lezen.** Met `feit` leest een sleutel een veld van een andere vastlegging in dezelfde kroniek: het feit `<regelwerk>#<artikel>#<feit>` over dezelfde indiening. Zo noemt een besluit wat een eerder verzoek om aanvulling vroeg.

```yaml
    sleutels:
      aanvuldag: {feit: 'regelwerk#12#verzoek_tot_aanvulling_verzonden', veld: aanvullen_uiterlijk, vorm: datum}
```

Welke vastlegging dat is, ligt vast en is smal:

- alleen een vastlegging van **dezelfde cel** als de vastlegging van het bericht: een bericht citeert niet uit de kroniek van een ander;
- alleen een vastlegging over **dezelfde indiening**: zij verwijst naar de vastlegging van het bericht of naar een stuk waarop die antwoordt, langs dezelfde koppeling die een bericht al volgt (`refers_to`, wat van een andere cel binnenkwam, of het veld `aanvraag` van een feit);
- niet van ná de vastlegging van het bericht; van meer dan één telt de laatste;
- alleen uit wat de lezer al mag zien: het bericht leest de vastleggingen van het dossier, niets daarbuiten.

Is er geen zo'n vastlegging, dan heeft de sleutel geen waarde: als voorwaarde (`als: aanvuldag`) laat hij de alinea weg, in een tekst staat hij als `[sleutel ontbreekt]`. De server weigert een `feit` dat geen `<regelwerk>#<artikel>#<feit>` is, zonder `veld`, of met `eigen`. Welk bericht bij een vastlegging hoort (`vastlegging.als`) leest alleen die vastlegging zelf.

**Het briefhoofd.** De tekstlaag geeft onder `briefhoofd` de tekst in het lint bovenaan (`lint`, anders de naam van de afzender), het `retouradres` boven het adresblok en de regels van de `voettekst`. Het lint is een neutrale balk met tekst: het design system levert geen beeldmerk voor een andere afzender dan de Rijksoverheid, en een logo van een echte organisatie komt niet in deze repository. Rechts staat de kenmerkkolom: datum, onze referentie, uw brief van (de dag van het stuk waarop het bericht antwoordt), betreft, het kanaal en de bijlage. Geprint is het bericht een brief op papier van 210 bij 297 mm met "Blad x van y" onderaan elk blad; een concept draagt een stempel.

### 4. Status en kanaal

```yaml
    status:
      bekendgemaakt: {veld: bekendmaking_datum, gevuld: true}
    kanaal: {vast: portaal}
    # of: kanaal: {sleutel: kanaal, waarden: {portaal: portaal, papier: papier}}
```

- **Status**: *concept* (een voorvertoning: niets vastgelegd), *vastgesteld* (de vastlegging staat in de kroniek), *bekendgemaakt* (de voorwaarde onder `status.bekendgemaakt` geldt).
- **Kanaal**: `email` (Awb 2:8), `portaal` met een kennisgeving (2:8 en 2:10) of `papier` (3:41). Een kanaal dat uit een sleutel moet komen en daar niet uit volgt, is een schending.

### 5. Invarianten

Wat tussen de delen moet gelden. Een schending is **zichtbaar, nooit stil**: de medewerker ziet vóór het verzenden een melding naast "Bericht verzenden" en de schending zelf boven de brief onder "Toon brief", de burger een melding dat het bericht niet in orde is. Een gat in de spec zelf, zoals een alinea die geen deel opneemt, ziet alleen de medewerker: het is geen fout van dit bericht.

Altijd, zonder dat de spec ze noemt:

- **elk deel dat de wet eist, is gevuld** of staat zichtbaar als "ontbreekt";
- **geen sleutel zonder bron**: een sleutel of voorwaarde die de spec niet bindt, weigert de server al bij het laden; komt hij toch voor, dan staat hij als `[sleutel: geen bron]` in het bericht;
- **geen sleutel zonder waarde**: een sleutel waarvoor de vastlegging geen waarde heeft, staat als `[sleutel ontbreekt]` in het bericht;
- **elke alinea van het sjabloon heeft een plek**: een alinea die geen deel opneemt, meldt de server bij de berichtsoort. Dat is een opmerking over het sjabloon, geen schending van een bericht: het scherm toont haar aan de medewerker als een rustige, uitklapbare regel (`opmerkingen` van het berichtmodel), zij houdt het verzenden niet tegen en zij wordt niet meebevroren met een verzonden bericht;
- **het rechtskarakter klopt**: een besluit is van het rechtskarakter dat de binding noemt.

Op te nemen per berichtsoort:

```yaml
    invarianten:
      # Het bedrag in het dictum is het totaal van de specificatie, en dat
      # totaal is de som van haar regels.
      - {soort: bedrag_is_totaal, bedrag: bedrag, specificatie: specificatie}
      # Precies één oordeel geldt, en het past bij de uitkomst.
      - soort: oordeel_past
        oordelen:
          toekenning: {sleutel: bedrag, groter_dan: 0}
          afwijzing: {een_van: [{sleutel: bedrag, gelijk: 0}, {sleutel: bedrag, niet_gevuld: true}]}
```

`bedrag_is_totaal` vangt een besluit van € 0,00 met een bijlage van € 322,72. `oordeel_past` vangt "positief beoordeeld" bij € 0,00, en een bericht dat twee oordelen tegelijk of geen enkel oordeel geeft.

### 6. Verzenden en doorsturen

Een bericht dat uitgaat is een **vastlegging**, geen weergave die steeds opnieuw wordt opgebouwd. De spec zegt onder `verzending` welk feit dat is:

```yaml
verzending:
  feit: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_verzonden'
  doorsturen: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_doorgestuurd'
  velden:
    bsn_aanvrager: {veld: bsn_aanvrager}   # over wie het gaat: zo staat het in haar dossier
```

- **Verzenden** legt het feit vast in de kroniek van de afzender, met de berichtsoort, de vastlegging waar het bij hoort, het kanaal, de dag en de **bevroren inhoud**: het bericht zoals de burger het leest, als tekst, met een SHA-256-hash ervan (`verzendvelden` en `bevries` in `gedeeld/bericht.ts`). Een latere wijziging van de spec, de tekstlaag of de vastlegging verandert een verzonden bericht niet: wie het verzonden bericht toont, leest het uit het feit en bouwt het niet opnieuw op. Een nieuw bericht vervangt het vorige met een verwijzing (`vervangt`); niets wordt overschreven.
- De **dag van verzending** is de dag van bekendmaking (Awb 3:41): een feit, geen invoerveld. De burger ziet het bericht onder "Mijn berichten" in haar dossier, uit dat feit; de medewerker ziet boven het besluit de verzonden versie, met de dag en de hash.
- **Verzenden direct na het besluit** zet de spec aan met `na_besluit: true` onder `verzending`:

  ```yaml
  verzending:
    feit: 'regeling_x#9#bericht_verzonden'
    na_besluit: true
  ```

  Het scherm dat het besluit neemt (`BehandelenPaneel.vue`) verzendt dan het bericht van dat besluit direct nadat het besluit is vastgelegd, met dezelfde code als de knop "Bericht verzenden" (`backoffice/verzenden.ts`). Het doet dat alleen voor de berichtsoort die bij het besluit hoort, alleen als het bericht compleet is (geen schending van het sjabloon, dus ook geen sleutel zonder waarde) en alleen als het kanaal het portaal is; een brief op papier moet nog de deur uit en blijft een handeling van een medewerker. De verzending staat op naam van de beslisser, want die doet haar, en is niet gemarkeerd als door het systeem gedaan. Het scherm meldt daarna "Besluit genomen en bericht verzonden", of "Besluit genomen; het bericht is nog niet verzonden" met de reden; in dat geval staat de knop er zoals altijd. Mislukt het verzenden, dan blijft het besluit staan. De verzending heeft één idempotentiesleutel per besluit, dus een tweede poging verzendt niet dubbel; na een herlaad verzendt het scherm niet uit zichzelf. Zonder de sleutel verandert er niets.

  **Bekende beperking.** Het besluit en de verzending zijn twee stappen, geen één: sluit de browser ertussen, dan is het besluit genomen en het bericht niet verzonden, en verzendt een medewerker het met de knop. De server kan dit niet zelf doen, want hij bouwt geen bericht op: het bericht, de bevroren inhoud en de hash ontstaan in de browser (`gedeeld/bericht.ts`). Verzenden in de stap van het besluit zelf, als stap van het systeem, vraagt dat de opbouw van een bericht ook op de server bestaat en dezelfde inhoud en hash geeft; dat is het vervolg.
- **Doorsturen** is een feit van hetzelfde artikel, met dezelfde parameters als de ontvangst bij de andere cel (zoals de rechtbank). De kern levert het af zoals elk feit tussen cellen: de ontvanger legt de ontvangst in haar eigen kroniek vast. Van twee feiten met dezelfde parameters is het eerstgenoemde in `requires` het verzonden feit en het latere de ontvangst; zo legt de cel van de zaak een feit vast dat zij doorstuurt, en nooit de ontvangst ervan.

## Een nieuwe berichtsoort toevoegen

1. **Zoek de vastlegging.** Welk besluit, welke indiening of welk feit staat in de kroniek als het bericht moet uitgaan? Heeft de wet er geen feit voor, dan hoort dat feit eerst in het regelwerk (zoals artikel 12 van het fictieve beleid voor het herstelverzoek van Wilgendaal).
2. **Kies het patroon.** Is het een besluit (`beschikking`, `beslissing_op_bezwaar`, `buitenbehandelingstelling`), een ontvangstbevestiging, een herstelverzoek of een andere mededeling? Het patroon zegt welke delen er moeten zijn.
3. **Schrijf of kies het sjabloon** in de tekstlaag: alinea's met een kop, sleutels tussen accolades, voorwaarden onder `als`. Is de tekstlaag een register van een ander, dan blijft zij zoals zij is; een ontbrekende zin komt dan als voorstel terug bij de eigenaar.
4. **Bind elke sleutel en voorwaarde** in `sleutels` aan een bron. Een sleutel zonder bron weigert de server.
5. **Leg de delen op hun plek**: elke alinea van het sjabloon in een deel, elk deel dat het patroon eist met `vereist_door`, en per deel het NLDD-element.
6. **Neem de invarianten op** die voor dit bericht gelden: een bedrag en zijn specificatie, een oordeel en de uitkomst.
7. **Bewijs het.** Een integratietest laat de vastlegging ontstaan en toetst dat zij precies één berichtsoort heeft en dat elke sleutel een waarde vindt (zie `tests/berichten.rs`); de schermtoets (`gedeeld/bericht.test.ts`) toetst de opbouw en de invarianten, aan beide kanten: een bericht dat klopt, en een dat een schending geeft.

## De parkeerkaart van Wilgendaal

`berichten.yaml` heeft vier berichtsoorten op dit template: de **beschikking** (toekenning en afwijzing op één template, met de kaart als specificatie, de gegevens op de kaart als kleine bijlage in kolommen, en de dag uit een eerder herstelverzoek als dat er was), de **ontvangstbevestiging** van de aanvraag, het **herstelverzoek** (Awb 4:5, uit artikel 12 van het fictieve beleid) en de **beslissing op bezwaar** (niet-ontvankelijk, ongegrond en gegrond op één template). De teksten staan in `berichtteksten.yaml`, met het briefhoofd van de gemeente. Verzenden en doorsturen gaan langs artikel 13 van het fictieve beleid: het college legt het verzonden bericht vast, en de rechtbank de ontvangst van een doorgestuurd bericht.

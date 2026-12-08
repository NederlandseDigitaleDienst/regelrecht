Voorstel voor de stap "scope" in de keten van #2180: welke artikelen doen mee. Dit voorstel noemt die stap **afbakening** en maakt er een checklist van, die mensen en AI samen doorlopen. De afbakening begint bij scenario's uit de toelichting bij de wet; de checklist controleert wat die opleveren. Het is een voorstel ter bespreking; er is nog niets van gebouwd.

## Waarom een checklist

Nu bepaalt het pakket (`pakket.yaml`) wat de testbaan telt: elk artikel van elk regelwerk in de ronde. Komt een hele wet in het pakket, dan wordt elk artikel zonder logica een blinde vlek. Wat buiten de ronde ligt, ziet de testbaan niet: in #2181 meldt Lage Weiden geen ontbrekende aanvraag, omdat de aanvraag in de Uitvoeringsregeling Invorderingswet 1990 staat.

Welke artikelen meedoen, is deels af te leiden uit het model en deels een juridisch oordeel. Een checklist houdt die twee uit elkaar. Per vraag staat wat de tooling afleidt, wat een taalmodel aandraagt, wie beslist en welk gewicht een open punt heeft.

## Casussen

**KVK-kandidaten (traject in `regelrecht-corpus`).** Het traject noemt als regelvoorstellen Handelsregisterwet 2007 art. 11 en 14, Handelsregisterbesluit 2008 art. 35 en Hrb art. 3, 4 en 5 (opgave, inschrijven of weigeren). Het werkdocument voor de scope-bepaling is nog leeg. Van de 69 artikelen van de Hrw en de 63 van het Hrb heeft elk één artikel logica. Hrb 3 vraagt in het model een uitkomst op bij de Dienstenwet en de Handelsregisterwet die in geen van beide bestaat; de afleiding zou die als onopgelost melden. De tekst gaat verder dan het model: Hrb 3 noemt ook artikel 19 van de wet, Hrb 4 vraagt wie "tot het doen van een opgave bevoegd is", en Hrb 5 lid 2 onder d laat weigeren bij strijd "met gegevens uit een ander basisregister". De inschrijving en de weigering zijn besluiten, waarop de Awb van toepassing is. Elk van die punten is een vraag in de checklist hieronder.

**Financieel CV.** Daar is de scope voorbereid in een werkblad met een wegkruistabel voor de jurist. Het vertrekpunt waren de outputs van de regelingen die de regelhulp levert; die waren niet weg te kruisen. Alles wat die outputs raken of zouden kunnen raken, stond eerst op de lijst, ook wat nog niet geoogst of gemodelleerd was, ingedeeld naar de soort verwijzing. De besluiten van de jurist zijn elders vastgelegd. Een ervan is een scopecriterium: wat een mens beoordeelt, wordt niet verder uitgewerkt en blijft een aangeleverd feit met een vindplaats; rekenregels op aangeleverde feiten worden wel gemodelleerd. Vier besluiten staan daarom alleen als tekst in het corpus.

**Twee casussen in een eigen corpusrepo.** De ene legt de scope vast in een handgeschreven manifest: een lijst regelwerken met per regelwerk een laag en een vlag voor wat onmisbaar is. Een ontbrekend regelwerk slaat de loader over met een waarschuwing. In de toelichting staat bij een regelwerk dat het model het nog niet leest; de lijst loopt voor op het model. De andere legt per ontwerpronde vast wat buiten de scope valt, en vond een regeling waarvan geen ander regelwerk de uitkomsten leest. Beide laten zien dat een lijst per regelwerk niet zegt waarom een regelwerk meedoet, en dat de lijst en het model uit elkaar kunnen lopen.

## Eerst scenario's uit de toelichting

De checklist begint bij het model. Een snellere route naar de randen van een casus begint bij de toelichting: de memorie van toelichting bij een wet, de nota van toelichting bij een AMvB of regeling, en de toelichting bij latere wijzigingen. De wetgever beschrijft daarin situaties en voorbeelden. Een scenario dat daaruit komt, toetst wat de wetgever bedoelde, en laat meteen zien welke artikelen een situatie raakt, ook buiten de regelvoorstellen. Dezelfde werkwijze zet `law-mvt-research` al in voor rekenvoorbeelden (#1430); hier gaat het ook om situaties zonder bedrag.

1. **Bronnen zoeken.** De toelichting bij elk regelwerk in de regelvoorstellen, via het dossiernummer (SRU op `repository.overheid.nl`). De nota van toelichting bij een AMvB staat in het Staatsblad, en soms als bijlage bij het Kamerdossier van de wet.
2. **Situaties uitschrijven.** Per passage een scenario, met de vindplaats en het citaat. Het citaat moet woordelijk in de bron staan (spelregel 2).
3. **Toetsen aan de wet zoals die op de peildatum geldt.** Een toelichting beschrijft de tekst van toen. Wat sindsdien is gewijzigd of vervallen, valt af of krijgt een nieuwe bron.
4. **Geraakte artikelen vastleggen.** Eerst uit de tekst: welke artikelen het scenario nodig heeft. Na het draaien uit het spoor van de engine. Wat de scenario's raken en niet in de regelvoorstellen staat, is de rand van de afbakening.
5. **Impact van de randen beschrijven.** Voor elk artikel op de rand: wat het meebrengt als het binnenkomt, en wat ontbreekt als het buiten blijft (zie hieronder).
6. **De checklist als controle.** De scenario's geven startpunten, grondslag, oordeelsruimte en randen. De checklist vangt wat een toelichting niet beschrijft: overgangsrecht, samenloop, verwijzingen die geen situatie hebben.

### Uitgewerkt: KVK-kandidaten

Bronnen, alle drie gelezen op 8 december 2026:

- memorie van toelichting Handelsregisterwet 200. (Kamerstukken II 2005/06, 30 656, nr. 3), bij artikel 11 en 14;
- nota van toelichting Handelsregisterbesluit 2008 (Stb. 2008, 240), bij artikel 3, 4 en 5;
- nota naar aanleiding van het verslag (Kamerstukken II 2006/07, 30 656, nr. 6) en amendement nr. 14, dat artikel 39 onder f in de wet bracht ("de criteria om een inschrijving te weigeren").

Peildatum voor de scenario's: op of na 2025-07-16, de versie van de Handelsregisterwet met logica. Tekst van het Handelsregisterbesluit: versie 2024-10-01.

| # | Situatie | Herkomst | Raakt (regelvoorstellen vet) |
|---|---|---|---|
| 1 | Een onderneming geeft op het formulier een eerste vestiging op; de opgave is van een bevoegd persoon en juist. De Kamer schrijft in en kent een vestigingsnummer toe. | MvT art. 11: "Een onderneming zal altijd ten minste één vestiging hebben." en "Aan elke vestiging wordt een nummer toegekend." NvT art. 4: "Indien de kamer geen reden heeft om te twijfelen aan de bevoegdheid van de persoon en de juistheid van de inschrijving, wordt overgegaan tot inschrijving." | **Hrw 11 lid 1**, **Hrb 3 lid 1**, **Hrb 4 lid 1 en 3**, **Hrb 35**; Hrw 18 (wie opgave doet), Hrw 19 lid 1 (opgaven die de Kamer nodig heeft); Awb (inschrijving is een besluit) |
| 2 | De Kamer ontvangt een verhuisbericht en aanvaardt dat als opgave van het nieuwe adres. | NvT art. 3: "Een voorbeeld hiervan is een ontvangen verhuisbericht van een onderneming." en "dit is een discretionaire bevoegdheid van de kamer en de opgave dient uiteraard wel volledig en ondertekend te zijn door een opgaveplichtige." | **Hrb 3 lid 2** (kan-bepaling), **Hrw 11 lid 1 onder c**; Hrw 18 (opgaveplichtige) |
| 3 | Een onderneming met een tweede vestiging wijst een hoofdvestiging aan. | MvT art. 11: "Indien er meerdere vestigingen zijn, wordt van de onderneming gevraagd één hoofdvestiging te kiezen." | **Hrw 11 lid 2** |
| 4 | Een stichting zonder onderneming geeft een vestiging op; opgenomen wordt de naam in plaats van een handelsnaam. | MvT art. 9–15: "Artikel 12 geeft aan welke authentieke gegevens over rechtspersonen in het register ingeschreven moeten worden, en 14 welke gegevens over de vestiging van een rechtspersoon worden opgenomen." | **Hrw 14**; Hrw 6 (welke rechtspersonen), Hrw 18 lid 1 (bestuurders doen opgave) |
| 5 | De opgave komt van iemand die niet bevoegd is. De Kamer weigert. | NvT art. 5: "De kamer moet in een dergelijk geval de inschrijving weigeren." | **Hrb 4 lid 1**, **Hrb 5 lid 1**; Hrw 18 lid 1 tot en met 6 (wie verplicht of bevoegd is); Awb |
| 6 | Een gegeven in de opgave wijkt af van een ander basisregister. De Kamer kan weigeren; het andere register is leidend. | NvT art. 5: "Wanneer een gegeven, bijvoorbeeld een op een bepaalde manier gespelde persoonsnaam, daarvan afwijkt, is de wijze waarop het gegeven in de gemeentelijke basisadministratie staat leidend." | **Hrb 5 lid 2 onder d** (kan-bepaling); de Wet BRP, opvolger van de gemeentelijke basisadministratie. Voor een vestigingsadres zou dat de Wet BAG zijn; daar geeft de NvT geen voorbeeld van. |
| 7 | De opgave is onvolledig of ondertekend door een ander dan op het formulier staat. De Kamer stelt in de gelegenheid aan te vullen, of weigert. | NvT art. 5: "bijvoorbeeld de handtekening ontbreekt" (onder a) en "indien de oprichtingsovereenkomst van een vennootschap andere vennoten noemt dan degenen die opgegeven zijn op het formulier" (onder b). | **Hrb 5 lid 2 onder a en b**, **Hrb 5 lid 3** |
| 8 | Een opgave tot wijziging botst met wat al is ingeschreven. | NvT art. 5 onder c: "een opgave wordt ingediend betreffende de uittreding van een bestuurder met een ingangsdatum die blijkens de bestaande inschrijving ligt vóór de datum van diens benoeming." | **Hrb 5 lid 2 onder c**; voor een vestiging **Hrw 11 lid 1 onder d** (ingebruikname en beëindiging). Dat is een eigen variant van het voorbeeld. |
| 9 | De Kamer twijfelt aan de juistheid, vraagt bewijsstukken, en krijgt die niet. | NvT art. 4: "Voor dit onderzoek kan de kamer vragen om nadere bewijsstukken." NvT art. 5: "Indien dit bewijs achterwege blijft of niet overtuigend is, kan dit onderdeel worden ingeroepen." | **Hrb 4 lid 2**, **Hrb 5 lid 2 onder e** (kan-bepaling) |
| 10 | Tegen een weigering wordt bezwaar gemaakt. | NvT art. 5: "Een dergelijke weigering is een besluit in de zin van de Algemene wet bestuursrecht, waartegen bezwaar en beroep openstaan." | **Hrb 5**; Awb (bezwaar, motivering, bekendmaking) |

Scenario 5 als schets in Gherkin. De stappen volgen nog niet de grammatica van `bdd/grammar.yaml`:

```gherkin
# Herkomst: Stb. 2008, 240, nota van toelichting bij artikel 5:
#   "De kamer moet in een dergelijk geval de inschrijving weigeren."
# Raakt: handelsregisterbesluit_2008 art. 4 lid 1, art. 5 lid 1;
#        handelsregisterwet_2007 art. 18; algemene_wet_bestuursrecht (besluit)
Scenario: opgave van een vestiging door iemand die niet bevoegd is
  Gegeven de rekendatum is 2026-01-01
  En een opgave ter inschrijving van een vestiging
  En de Kamer is er niet van overtuigd dat de opgave afkomstig is van een tot opgave bevoegd persoon
  Als de Kamer beslist op de opgave
  Dan weigert de Kamer om tot inschrijving over te gaan
  En is de weigering een besluit waartegen bezwaar openstaat
```

**Wat de scenario's laten zien.**

| Wat | Gevonden via | Checklistvraag |
|---|---|---|
| Startpunten: de inschrijving (Hrb 4 lid 3) en de weigering (Hrb 5) zijn besluiten. | scenario 1, 5, 10 | 2 |
| Hrw 18: wie verplicht of bevoegd is tot opgave. Het artikel staat niet in de regelvoorstellen; elke opgave leunt erop. | scenario 1, 2, 4, 5 | 3, 6 |
| Hrw 19 lid 1 en, via lid 3, de Dienstenwet: de opgaven die de Kamer nodig heeft en het elektronische berichtenverkeer. Hrb 3 lid 3 noemt beide. | scenario 1 | 3, 6 |
| Grondslag van de weigeringsgronden: Hrw 39 onder f, ingevoegd bij amendement nr. 14. | NvT art. 5 | 5 |
| Oordeelsruimte: Hrb 3 lid 2, Hrb 5 lid 2 en "ervan overtuigd" in Hrb 4 lid 3 en Hrb 5 lid 1. | scenario 2, 5, 6, 9 | 8 |
| Andere basisregisters (Wet BRP; voor adressen mogelijk de Wet BAG). | scenario 6 | 3 of naar datakoppelingen |
| De Awb op inschrijving en weigering: zie PDR 01 op de trajectbranch; op een actuele rekendatum schaduwt een geoogste Awb-versie zonder procedure. | scenario 1, 5, 10 | 4 |
| De NvT bij art. 3 noemt een kosteloze bevestiging van de inschrijving. Die staat niet in de tekst van art. 3, toen en nu; de grondslag is nog niet gevonden. | NvT art. 3 | 6 |

**Wat afvalt of opnieuw een bron nodig heeft.**

- De MvT zegt dat een onderneming wordt ingeschreven "bij de kamer waar zij haar hoofdvestiging heeft". De wet kent nu één Kamer; dat deel van scenario 3 valt af.
- Hrb 4 lid 1 heeft nu een uitzondering voor onderzoek in een andere lidstaat, en Hrb 5 lid 3 en Hrb 3 lid 3 en 4 luiden anders dan in 2008. De toelichting bij die wijzigingen is nog niet gezocht.
- Hrb 51 lid 3 en 4 (Stb. 2024, 210) schermen het bezoekadres van een eenmanszaak en het telefoonnummer van een vestiging af tegen inzage. Dat gaat over inzage en ligt buiten de opname van gegevens; een kandidaat om buiten de afbakening te leggen.

### De impact van een artikel binnenhalen of buiten laten

Een artikel op de rand van de afbakening, zoals Hrw 18 in de KVK-casus, krijgt een impactbeschrijving vóór iemand beslist. Die beschrijving zegt wat er meekomt als het artikel binnenkomt, en wat er ontbreekt als het buiten blijft.

1. **Wat het artikel regelt**, per lid.
2. **Wat het leest.** Verwijzingen in de tekst en in het model, en delegaties ("bij algemene maatregel van bestuur") met het regelwerk dat eraan voldoet. Dit komt mee als het artikel wordt gemodelleerd.
3. **Wat erop inwerkt.** Andere artikelen en andere wetten die ernaar verwijzen, in de hele bron: wie de uitkomst leest, termijnen, handhaving.
4. **Versies.** Wanneer de tekst veranderde, en welke verwijzingen elders daardoor verouderd zijn.
5. **De keuzes, elk met gevolg.**
   - *Uit*: met reden. De testbaan toont wat dan onbeantwoord blijft.
   - *In als aangeleverd feit*: het model leest het oordeel als feit met een vindplaats in het artikel. Er komen geen regelwerken bij.
   - *In als model*: wat er dan meekomt (punt 2 en 3), welke open normen en rechtsvragen ontstaan, en welke scenario's erbij komen.
6. **Advies en wie beslist.**

Punt 2 tot en met 4 levert de tooling (checklistvraag 3, 4 en 1). Een taalmodel draagt delegaties zonder link en passages uit de toelichting aan, met citaat. De keuze ligt bij de jurist of het team.

**Voorbeeld: Hrw 18 (wie verplicht is tot opgave).** Hrb 4 lid 1 en Hrb 5 lid 1 vragen of de opgave van een bevoegd persoon komt; Hrw 18 zegt wie verplicht is.

- *Leest*: Hrw 5 en 6 (welke ondernemingen en rechtspersonen), Hrb 6 via lid 6 (extra verplichten, en via Hrb 6 lid 2 BW Boek 1, de Wft en de Faillissementswet), Hrb 12 (gevolmachtigde handelsagent), en drie open begrippen: "toebehoort", "gevestigd" en "dagelijkse leiding".
- *Werkt erop in*: Hrw 19 lid 1 ("De daartoe verplichte personen doen"), Hrw 20 (termijnen), Hrw 47 (verbod, via de Wet op de economische delicten een economisch delict), Hrb 50 (opname zonder opgave door een bevoegd persoon).
- *Versies*: in 2008 acht leden, waarvan lid 6 en 7 de bevoegde Kamer regelden; sinds 2014 zes. De aanhef van het Hrb noemt nog "18, achtste lid". BW Boek 2 art. 77 en 188 verwezen in de versie van 2013 naar het vervallen lid 6 en 7. In de nieuwste versie staat die verwijzing niet meer als link; een zoektocht op links alleen mist zulke verwijzingen.
- *In als model*: Hrw 5 en 6, Hrb 6 en Hrb 12 komen binnen. Er ontstaan drie rechtsvragen: is elke verplichte ook bevoegd; hoe gaat het met een gemachtigde (Awb 2:1, dat niet in de Awb van het traject zit); wie heeft de dagelijkse leiding, wat volgens de MvT "van geval tot geval moeten worden bepaald". Nieuwe scenario's komen uit de MvT: de voorzitter van een stichting, en scholen waarvan OCW de gegevens aanlevert.
- *Advies*: in als aangeleverd feit; de drie rechtsvragen naar de jurist; handhaving (Hrw 20, 47) buiten de afbakening.

## Spelregels

- **De tooling leest alleen het corpus**, op een vastgelegde revisie, en geeft bij dezelfde invoer dezelfde uitkomst.
- **Een taalmodel draagt aan, met een citaat.** De tooling controleert of het citaat woordelijk in de genoemde artikelversie staat; zo niet, dan vervalt het voorstel. Elk voorstel wordt vastgelegd als stand-off notitie, zoals `relaties.yaml` in #2180: model, versie, vingerafdruk van de artikelversie, voorstel en citaat. Bij vragen die een kwalificatie vragen (2 en 9) draagt het taalmodel alleen citaten aan, zonder conclusie.
- **Een mens beslist.** Elk besluit krijgt een rol, een datum en de vingerafdruk van het artikel waarover het gaat. Verandert dat artikel, dan vervalt het besluit en komt het terug op de lijst.
- **De afleiding draait opnieuw** na elk besluit dat de startpunten of het model wijzigt. Een besluit verderop in de lijst kan zo een eerdere vraag opnieuw openen.
- **Elk open punt heeft een gewicht**, zoals de bevindingen in #2180: een *fout* houdt de keuring tegen, een *gat* wordt gedicht of met een reden vastgelegd, een *rechtsvraag* gaat open mee in wat wordt ondertekend.

## Wie beslist

Wie een punt beslist, volgt uit het soort vraag. Een traject kent minstens deze rollen. Eén persoon kan meer rollen hebben; elke rol hoort wel ingevuld te zijn.

- **Eindverantwoordelijke.** Het bestuursorgaan dat de besluiten neemt en het regelwerk vaststelt (`bron_vastgesteld_door` in #2180), in de praktijk vaak via mandaat. Tekent de afbakening (checklistvraag 11), aanvaardt wat buiten valt en welke rechtsvragen open meegaan, en beslist als adviseurs het oneens zijn. Kan de afbakening terugsturen.
- **Beleidsmedewerker van het ministerie dat verantwoordelijk is voor de wet.** Kent het doel van de wet en wat de wetgever met een situatie bedoelde. Ontvangt een signaal als de wettekst een gat, een verouderde verwijzing of een onuitvoerbare bepaling heeft. Beslist niet over de uitvoering; beslist wel of het ministerie iets met zo'n signaal doet, zoals een wijziging van een AMvB.
- **Beleidsmedewerker van de uitvoerder.** Stelt voor hoe de uitvoerder kan-bepalingen en open normen invult: uitvoeringsbeleid, beleidsregels, werkinstructies. Een beleidsregel stelt het bestuursorgaan vast (Awb 4:81), dus de eindverantwoordelijke.
- **Jurist.** Beslist over wat de wet zegt: welke lezing geldt, of iets een besluit is in de zin van de Awb, waar de grondslag ligt, of iets een open norm of oordeelsruimte is, en of een verwijzing ertoe doet. Dat advies is bindend. Laat de tekst twee lezingen toe, dan kiest niemand anders er een.
- **Uitvoeringsdeskundige.** Iemand die de besluiten in de praktijk neemt of voorbereidt. Weet welke situaties voorkomen, welke feiten de uitvoerder registreert en hoe een kan-bepaling nu wordt toegepast. Toetst de scenario's; beslist niet over de afbakening.
- **Team (analist, modelleur, trajectleider).** Beslist over hoe het traject werkt: wat wordt gemodelleerd en wat een aangeleverd feit blijft, wat naar de datakoppelingen gaat, de volgorde, de ronde en de peildatum.
- **Privacyfunctionaris**, als een koppeling persoonsgegevens raakt. Adviseert bij de datakoppelingen.

Hoe een punt wordt beslist:

- Een punt dat meer rollen raakt, wordt gesplitst. Bij Hrw 18 in de KVK-casus koos het team voor een aangeleverd feit; of elke verplichte ook bevoegd is, ligt bij de jurist.
- Verschillen jurist en beleidsmedewerker van mening, dan beslist de eindverantwoordelijke. Beide adviezen worden vastgelegd.
- Een open lezing kiest niemand. De eindverantwoordelijke aanvaardt dat ze open meegaat, of vraagt het ministerie om duidelijkheid.
- Elk besluit krijgt een rol, een datum en de vingerafdruk van het artikel (zie de spelregels).

## De checklist

**1. Periode en overgangsrecht**
- Tooling: welke versies van elk regelwerk gelden in de gekozen periode; welke regelwerken in die periode vervallen of ingaan; welke artikelen een eerdere regeling van toepassing laten (overgangsrecht, eerbiedigende werking).
- Besluit: de analist kiest de periode. De jurist beslist over overgangsrecht: een vervallen versie die blijft gelden, is een versiekeuze binnen de afbakening.
- Gewicht: gat.

**2. Startpunten**
- Tooling: de artikelen die een besluit geven (`produces.legal_character`), met de uitkomst die ze leveren.
- Taalmodel: per artikel de zinnen die zeggen of het een besluit is in de zin van Awb 1:3, en voor wie.
- Besluit: de uitvoerder met de jurist. Een startpunt kan ook een taak van de burger of ondernemer zijn die over meer organisaties loopt, zoals bij het Financieel CV.
- Gewicht: fout zolang er geen startpunt is.

**3. Wat de startpunten lezen**
- Tooling: volgt vanuit de startpunten wat het model leest, tot er niets nieuws bijkomt: `source` (met `regulation` en `output`, en binnen het eigen regelwerk), de grondslag van het regelwerk (`legal_basis` met `law_id` en `article`) en de `legal_basis` van acties, voor zover herleidbaar. Elk artikel krijgt het pad waarlangs het erin kwam. Wat niet te herleiden is (een `$`-verwijzing, een `legal_basis` zonder uniek BWB-nummer), staat op een eigen lijst.
- Besluit: geen keuze. Leest de afbakening een regelwerk buiten de ronde, dan neemt de analist het op, draagt het over aan de stap datakoppelingen (een register), of legt het buiten de afbakening.
- Gewicht: gat.

**4. Wat op de startpunten inwerkt**
- Tooling: zoekt in de hele bron (niet alleen de ronde) wat naar de startpunten verwijst: `hooks` op hun `legal_character` (de Awb), `overrides` en `voids`, `implements` voor hun open termen, en `requests` of `submission` die om hun besluit vragen.
- Besluit: de jurist. Voor de Awb ligt een vaste set voor de hand: aanvraag (4:1–4:6), beslistermijn (4:13), zorgvuldigheid (3:2, 3:4), motivering (3:46), bezwaar en beroep.
- Gewicht: gat.

**5. Grondslag en delegatie**
- Tooling: volgt de grondslag omhoog en de delegatie omlaag, en toont per regelwerk wie het vaststelt (`bron_vastgesteld_door`).
- Taalmodel: zoekt delegaties zonder link ("bij ministeriële regeling", "bij of krachtens algemene maatregel van bestuur") en het regelwerk dat eraan voldoet, met citaat. Zo komt Lage Weiden via Invorderingswet art. 26 bij de Uitvoeringsregeling.
- Besluit: de jurist, ook over de vraag welke artikelen binnen de bevoegdheid vallen van wie tekent.
- Gewicht: fout zolang de bevoegdheid open is.

**6. Verwijzingen in de tekst die het model niet volgt**
- Tooling: de links in de tekst (`[…][ref1]`) en het blok `references`, plus een vaste patroonzoeker ("artikel N", "bedoeld in", namen van regelingen), voor de artikelen in de afbakening.
- Taalmodel: vult aan met verwijzingen die de patroonzoeker mist, met citaat. De mens ziet beide lijsten apart.
- Besluit: de jurist: opnemen (een taak voor de modellering) of buiten de afbakening, met een reden.
- Gewicht: gat.

**7. Waarden en hun tekst**
- Tooling: de vaste waarden in de afbakening (bedragen, percentages, drempels, termijnen) met de `legal_basis` van de actie waarin ze staan; gemeld wordt een waarde zonder grondslag of met een grondslag buiten de afbakening.
- Taalmodel: zoekt het artikel waar de waarde staat, met citaat.
- Besluit: de jurist over de grondslag. Staat de waarde in geen enkele tekst en is het beleid, dan is een beleidsregel nodig, vast te stellen door het bestuursorgaan.
- Gewicht: gat.

**8. Oordeel en beleidsruimte**
- Tooling: de open termen, markeringen en hun invulling in de afbakening.
- Taalmodel: zoekt kan-bepalingen, hardheidsclausules en ruimte om van beleid af te wijken (Awb 4:84), met citaat.
- Besluit: de jurist. Wat een mens beoordeelt, blijft een aangeleverd feit met een vindplaats. Wie een open term invult, volgt uit de delegatie; de uitvoerder zegt welk beleid dat is en of het in de ronde komt.
- Gewicht: rechtsvraag.

**9. Eigen besluit of inhoud van een ander besluit**
- Tooling: meldt een artikel met een eigen besluit waarvan een ander startpunt de uitkomst leest.
- Taalmodel: de zinnen die zeggen wat het artikel regelt, zonder conclusie.
- Besluit: de jurist. Regelt het artikel de inhoud van een ander besluit, dan is het geen startpunt en past de analist het model aan.
- Gewicht: fout zolang het open is, omdat het karakter van het besluit de rechtsbescherming bepaalt.

**10. Samenloop**
- Taalmodel: zoekt in de afbakening anticumulatie en samenloopbepalingen, met citaat. Het model kent hier geen verwijzing voor.
- Besluit: de jurist.
- Gewicht: rechtsvraag.

**11. Aanvaarden**
- Tooling: zet alles bij elkaar wat buiten de afbakening is gelegd, per soort: buiten de afbakening, overgedragen aan datakoppelingen, taak voor de modellering, rechtsvraag.
- Besluit: het bestuursorgaan aanvaardt door te tekenen, na juridisch advies, of stuurt terug.

## Wat de testbaan ermee doet

- De testbaan telt alleen artikelen in de afbakening. Een artikel uit het pakket buiten de afbakening wordt als zodanig getoond.
- De open punten van de checklist zijn bevindingen van de ronde, met het gewicht van de vraag.
- Het rondemanifest legt de startpunten, de periode, de afgeleide afbakening met haar vingerafdruk, de revisie van de bron en de besluiten vast, zodat opnieuw rijden dezelfde afbakening oplevert.

## In het pakket

```yaml
afbakening:
  startpunten:
    - regelwerk: demo_verordening_kwijtschelding_lage_weiden
      artikel: '3'
  periode:
    van: '2027-01-01'
analyse:
  afbakening_besluiten:
    - vraag: 5
      regelwerk: uitvoeringsregeling_invorderingswet_1990
      artikel: '7'
      uitkomst: rechtsvraag
      reden: >-
        De verordening steunt op Invorderingswet art. 26; de aanvraag om kwijtschelding
        staat in artikel 7 van de Uitvoeringsregeling. Of het waterschap die regeling
        uitvoert en of de beschikking op aanvraag is, gaat als rechtsvraag mee.
      beoordeeld_door: jurist
      datum: '2026-12-08'
      artikel_vingerafdruk: sha256:…
```

De besluiten staan onder `analyse`, naast `zonder_logica_aanvaard` en `markeringen`. De afgeleide afbakening staat niet in het pakket; ze volgt uit de startpunten en de bron, en het rondemanifest legt haar vast.

## Aansluiting op wat er al is

- **Zes vragen voor de keurmeester** (#2180). De afbakening is de voorwaarde ervoor. Vraag 5 hier hoort bij keurmeestervraag 1 (bevoegdheid), vraag 4 bij 2 en 6 (wat in gang zet, bezwaar), vraag 8 bij 5 (vrijheid en beleid).
- **De relatielaag** (#2180). De verwijzingen van vraag 3 en 4 passen in het profielformaat van `profiel-awb.yaml`, met de lijst "onopgelost" die daar al is.
- **De implements-index van de editor** (#2149). Die legt per artikel de uitgaande verwijzingen naar andere wetten vast en keert ze om voor "wie leest dit". Voor de afbakening moet ze ook verwijzingen binnen een wet, hooks, `requests` en de grondslag dragen.
- **Het scope-manifest van de skill `regelrecht-audit-products`.** De afbakening kan dat manifest opleveren. De lagen daarin volgen uit `regulatory_layer` en de soort verwijzing.

## Een ander woord dan scope

"Scope" heeft in RegelRecht al twee betekenissen: het gebied van een bron of bestuursorgaan (RFC-010, `bevoegd_gezag.scope` in #2180) en de artikelen van een verrijkingsaanvraag (#2149). Dit voorstel gebruikt daarom **afbakening**, voor het tabblad en in het pakket. Dezelfde keuze zou gelden voor keurmeestervraag 1 en de ketenstap in #2180.

## Valideren tegen elk corpus

De tooling van de checklist is een functie over een verzameling regelwerken uit één bron, zonder editor, database of engine. Ze is daardoor te draaien tegen elke branch van `regelrecht-corpus` en tegen elke losse corpusrepo die de indeling van RFC-010 volgt.

- **Welke bronnen.** De trajectbranches en de losse corpusrepo's. Van de ongeveer 225 branches zijn er ongeveer 157 previews van pull requests; main en development bevatten geen modellen en leveren geen startpunten.
- **Startpunten.** Een branch heeft er geen. Voor de validatie telt elk artikel dat een besluit geeft als startpunt.
- **Wat te meten.** Per bron, met revisie en periode: het aantal startpunten; de grootte van een afbakening (mediaan en maximum, in artikelen en regelwerken); het aandeel onopgeloste verwijzingen per soort; het aandeel verwijzingen naar een regelwerk zonder model of buiten de bron (de vraag die RFC-010 met federatie beantwoordt); het aantal tekstverwijzingen dat het model niet volgt; kringen.
- **IJkpunt.** De wegkruistabel van het Financieel CV en de bestaande scope-manifesten: hoeveel van wat daar is opgenomen, vindt de tooling terug, en hoeveel voegt ze toe?
- **Valkuilen.** Veel versies per regelwerk, verschillende schemaversies door elkaar, hetzelfde `$id` in meer bronnen (voorrang volgens RFC-010) en halve modellen.

## Wat niet deterministisch kan

- Welke startpunten bij een dienst horen.
- Of een tekstverwijzing, een delegatie zonder link of een samenloopbepaling ertoe doet.
- Of een waarde op een artikel berust als het model geen herleidbare grondslag draagt.

## Open vragen

- Is de vaste set Awb-artikelen bij vraag 4 voor elke afbakening gelijk, of hangt die af van het soort besluit?
- Hoe gaat de afbakening om met een periode waarin een regeling verandert?
- Wie beslist bij vraag 5, 6 en 9 als er geen jurist bij het traject is, en wie is in een traject "het team"?
- Wat als de toelichting geen situaties beschrijft, of alleen voor een deel van de artikelen?
- Mag een uitvoerder de afbakening van een andere uitvoerder overnemen, en welke vragen moet die dan opnieuw doorlopen?

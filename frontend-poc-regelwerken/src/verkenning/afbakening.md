Voorstel voor de stap "scope" in de keten van #2180: welke artikelen doen mee. Dit voorstel noemt die stap **afbakening** en maakt er een checklist van, die mensen en AI samen doorlopen. Het is een voorstel ter bespreking; er is nog niets van gebouwd.

## Waarom een checklist

Nu bepaalt het pakket (`pakket.yaml`) wat de testbaan telt: elk artikel van elk regelwerk in de ronde. Komt een hele wet in het pakket, dan wordt elk artikel zonder logica een blinde vlek. Wat buiten de ronde ligt, ziet de testbaan niet: in #2181 meldt Lage Weiden geen ontbrekende aanvraag, omdat de aanvraag in de Uitvoeringsregeling Invorderingswet 1990 staat.

Welke artikelen meedoen, is deels af te leiden uit het model en deels een juridisch oordeel. Een checklist houdt die twee uit elkaar. Per vraag staat wat de tooling afleidt, wat een taalmodel aandraagt, wie beslist en welk gewicht een open punt heeft.

## Casussen

**KVK-kandidaten (traject in `regelrecht-corpus`).** Het traject noemt als regelvoorstellen Handelsregisterwet 2007 art. 11 en 14, Handelsregisterbesluit 2008 art. 35 en Hrb art. 3, 4 en 5 (opgave, inschrijven of weigeren). Het werkdocument voor de scope-bepaling is nog leeg. Van de 69 artikelen van de Hrw en de 63 van het Hrb heeft elk één artikel logica. Hrb 3 vraagt in het model een uitkomst op bij de Dienstenwet en de Handelsregisterwet die in geen van beide bestaat; de afleiding zou die als onopgelost melden. De tekst gaat verder dan het model: Hrb 3 noemt ook artikel 19 van de wet, Hrb 4 vraagt wie "tot het doen van een opgave bevoegd is", en Hrb 5 lid 2 onder d laat weigeren bij strijd "met gegevens uit een ander basisregister". De inschrijving en de weigering zijn besluiten, waarop de Awb van toepassing is. Elk van die punten is een vraag in de checklist hieronder.

**Financieel CV.** Daar is de scope voorbereid in een werkblad met een wegkruistabel voor de jurist. Het vertrekpunt waren de outputs van de regelingen die de regelhulp levert; die waren niet weg te kruisen. Alles wat die outputs raken of zouden kunnen raken, stond eerst op de lijst, ook wat nog niet geoogst of gemodelleerd was, ingedeeld naar de soort verwijzing. De besluiten van de jurist zijn elders vastgelegd. Een ervan is een scopecriterium: wat een mens beoordeelt, wordt niet verder uitgewerkt en blijft een aangeleverd feit met een vindplaats; rekenregels op aangeleverde feiten worden wel gemodelleerd. Vier besluiten staan daarom alleen als tekst in het corpus.

**Twee casussen in een eigen corpusrepo.** De ene legt de scope vast in een handgeschreven manifest: een lijst regelwerken met per regelwerk een laag en een vlag voor wat onmisbaar is. Een ontbrekend regelwerk slaat de loader over met een waarschuwing. In de toelichting staat bij een regelwerk dat het model het nog niet leest; de lijst loopt voor op het model. De andere legt per ontwerpronde vast wat buiten de scope valt, en vond een regeling waarvan geen ander regelwerk de uitkomsten leest. Beide laten zien dat een lijst per regelwerk niet zegt waarom een regelwerk meedoet, en dat de lijst en het model uit elkaar kunnen lopen.

## Spelregels

- **De tooling leest alleen het corpus**, op een vastgelegde revisie, en geeft bij dezelfde invoer dezelfde uitkomst.
- **Een taalmodel draagt aan, met een citaat.** De tooling controleert of het citaat woordelijk in de genoemde artikelversie staat; zo niet, dan vervalt het voorstel. Elk voorstel wordt vastgelegd als stand-off notitie, zoals `relaties.yaml` in #2180: model, versie, vingerafdruk van de artikelversie, voorstel en citaat. Bij vragen die een kwalificatie vragen (2 en 9) draagt het taalmodel alleen citaten aan, zonder conclusie.
- **Een mens beslist.** Elk besluit krijgt een rol, een datum en de vingerafdruk van het artikel waarover het gaat. Verandert dat artikel, dan vervalt het besluit en komt het terug op de lijst.
- **De afleiding draait opnieuw** na elk besluit dat de startpunten of het model wijzigt. Een besluit verderop in de lijst kan zo een eerdere vraag opnieuw openen.
- **Elk open punt heeft een gewicht**, zoals de bevindingen in #2180: een *fout* houdt de keuring tegen, een *gat* wordt gedicht of met een reden vastgelegd, een *rechtsvraag* gaat open mee in wat wordt ondertekend.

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
- Wie beslist bij vraag 5, 6 en 9 als er geen jurist bij het traject is?
- Mag een uitvoerder de afbakening van een andere uitvoerder overnemen, en welke vragen moet die dan opnieuw doorlopen?

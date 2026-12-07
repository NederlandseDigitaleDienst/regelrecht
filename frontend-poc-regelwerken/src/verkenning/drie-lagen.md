Een corpus valideren vraagt drie soorten dekking: of de regels goed rekenen, hoe ze zijn aangesloten, en welke rechtsverhoudingen ze dragen. De eerste soort heeft de testbaan al. Deze verkenning beschrijft de andere twee als één generiek bouwblok, los van elk rechtsgebied. Het is een voorstel ter bespreking, nog geen code.

## Herkomst

Dit voorstel komt voort uit [PR #2181](https://github.com/NederlandseDigitaleDienst/regelrecht/pull/2181) van Ravi (r-meijer): *de testbaan meldt een aanvraag die in de tekst staat maar niet in de regelwerken*. Ravi vond het probleem en bouwde de eerste werkende controle. Zijn voorbeelden uit het Financieel CV laten zien waarom zo'n vraag pas in de keten opkomt: de scenario's op de losse regelwerken waren groen.

Het bouwt voort op wat al in de repo staat:

| Bouwsteen | Wat het hier levert |
| --- | --- |
| [RFC-045](https://regelrecht.rijks.app/rfcs/rfc-045) | aanvragen en besluiten als handelingen in het model |
| [RFC-036](https://regelrecht.rijks.app/rfcs/rfc-036) | afwezig tegenover onbekend: wat een register weet |
| [RFC-056](https://regelrecht.rijks.app/rfcs/rfc-056) | een cel gebruikt een antwoord van een andere cel alleen met een grondslag |
| [RFC-005](https://regelrecht.rijks.app/rfcs/rfc-005) | stand-off notities: een laag naast de tekst, die het model niet raakt |
| [RFC-022](https://regelrecht.rijks.app/rfcs/rfc-022) | cellen en wie er bevoegd is (`competent_authority`) |

## Drie lagen, drie gewichten

| Dekking | Vraag | Bron | Een gat is |
| --- | --- | --- | --- |
| **Dynamisch** | Rekent het goed, en is het getoetst? | het spoor van de engine | een fout, of iets wat niet getoetst is |
| **Structureel** | Hoe is het aangesloten? | een graaf, afgeleid uit de YAML | een ontbrekende of verkeerde leiding |
| **Relationeel** | Tussen wie, en in welke positie? | een laag over het model | een open rechtsvraag |

Elke bevinding heeft dezelfde vorm: een laag, een anker (artikel, uitkomst, leiding of relatie), een bewijs (spoor, pad in de YAML of citaat) en een gewicht. Het gewicht bepaalt de afhandeling, en die wordt mee ondertekend:

- een **fout** houdt de keuring tegen;
- een **gat** wordt gedicht, of bewust aanvaard met een reden;
- een **vraag** krijgt een antwoord van een jurist, met wie en waarom.

## Leidingen

De structurele laag leest een graaf van het hele corpus. De knopen zijn regels, gegevens, handelingen en rollen; de verbindingen zijn de leidingen daartussen. Een ronde pint een deel van die graaf vast, dus een leiding die de ronde verlaat, is zichtbaar.

Elke invoer is een leiding met één van vijf eindpunten:

| Eindpunt | In het model | Wat het juridisch betekent |
| --- | --- | --- |
| Parameter | de aanroeper geeft de waarde mee | de burger levert aan, meestal via de aanvraag |
| Ander regelwerk | `source.regulation` met `output` | de wet zelf bepaalt de waarde |
| Register | een databron | "geen waarde" kan een feit zijn (afwezig) |
| Open term | `open_terms` en `implements` | een lager orgaan vult de waarde in |
| Andere cel | het antwoord van een andere organisatie | mag alleen met een grondslag |

Een leiding **omleggen** wordt een experiment op de testbaan: dezelfde scenario's, een ander eindpunt. Je ziet wat er verandert in de uitkomst, en in de betekenis: wordt iets onbekend in plaats van afwezig, moet de burger meer aanleveren, is er een grondslag nodig? De hondenbelasting laat het al zien. Van parameter naar register ging de ontheffing van *onbekend* naar € 42.

## Rechtsverhoudingen als dienst

De relationele laag gebruikt de acht posities van Hohfeld: aanspraak en plicht, vrijheid en geen-aanspraak, bevoegdheid en gebondenheid, immuniteit en onbevoegdheid. Ze blijven **buiten het model**. Het model is de grondwaarheid van wat rekent; een positie is een duiding van die werking, waarover juristen het oneens kunnen zijn terwijl de berekening gelijk blijft.

De dienst doet drie dingen:

1. **Afleiden uit het model.** Een aanvraag geeft de aanvrager een bevoegdheid en het orgaan een beslisplicht. `competent_authority` is een bevoegdheid van een orgaan. Een grondslag uit RFC-056 is een bevoegdheid om gegevens te gebruiken.
2. **Lezen uit de tekst**, door een jurist of een taalmodel, als stand-off notitie (RFC-005).
3. **Vergelijken.** Een verschil is een vraag.

Wat van een rechtsgebied afhangt, staat in een **profiel**: welke handelingen er zijn, en welke positie elke handeling verandert. De code kent alleen het spoor, de graaf en de acht posities.

| Rechtsgebied | Handeling in het profiel | Positie |
| --- | --- | --- |
| Bestuursrecht | aanvraag (Awb 4:1) | bevoegdheid, met een beslisplicht voor het orgaan |
| Verbintenissenrecht | aanbod en aanvaarding (BW 6:217) | bevoegdheid: er ontstaat een verbintenis |
| Verbintenissenrecht | ingebrekestelling (BW 6:82) | bevoegdheid: verzuim en aansprakelijkheid |
| Arbeidsrecht | afwijking bij cao | bevoegdheid over de norm zelf |
| Belastingrecht | aangifte en aanslag | plicht van de burger, bevoegdheid van de inspecteur |
| Werknemersverzekeringen | meldplicht van de werkgever | een plicht zonder besluit |

## De correlatieventoets

Hohfeld geeft een toets mee die geen rechtsgebied nodig heeft: elke positie heeft een correlatief bij de andere partij. Een aanspraak hoort bij een plicht, een bevoegdheid bij gebondenheid. Daaruit volgen drie generieke controles:

1. **Een positie zonder correlatief.** De tekst heeft de relatie, het model heeft aan de andere kant niets. Dat is een vraag.
2. **Een handeling zonder bevoegde rol.** Niemand mag hem verrichten. Dat is een gat.
3. **Tegenstrijdige posities.** Een plicht en een vrijheid voor dezelfde partij op dezelfde handeling. Dat is een fout, of een vraag als het om een uitzondering gaat.

## Rechtsverhoudingen over de elementen van een bron

Een bron is meer dan regelwerken. Het bronmanifest (`bron.yaml`) bundelt wat de chronolexografie en RegelHet als één geheel behandelen. Geen van die bestanden noemt een positie van Hohfeld, maar ze dragen er allemaal een. De dienst leest ze eruit en schrijft niets terug.

| Element | Wat het vastlegt | Verhouding die erin besloten ligt |
| --- | --- | --- |
| Wet | bevoegdheid (`competent_authority`), handelingen (`produces`) | het orgaan mag besluiten; een aanvraag bindt het aan een beslisplicht (Awb 4:13) |
| Beleid | invulling van een open term | het orgaan bindt zichzelf (Awb 4:84), met ruimte om af te wijken |
| Reductie | antwoord van een cel uit haar kroniek | een orgaan gebruikt gegevens van een ander alleen met een grondslag (RFC-056) |
| Bevinding | een feit dat het orgaan zelf vaststelt | de burger kan het pas in bezwaar aanvechten |
| Datalaag | register (`table`), aanlevering (`claim`), eigenaar, betekenis van afwezigheid | wie de gegevens moet leveren (Awb 4:2), en of het orgaan op "geen" mag beslissen |
| UI-spec | voorgevuld, door het systeem, gevraagd of verborgen | wie een feit vaststelt, en of de burger het kan corrigeren |
| Berichten | wat de burger leest, zoals de bekendmaking | de termijn voor bezwaar loopt (Awb 6:8); het orgaan moet de rechtsmiddelen noemen (3:45) |
| Kroniek | wat werkelijk is aangevraagd, besloten en uitgevoerd | wanneer een bevoegdheid werd uitgeoefend of een plicht nagekomen |

De datalaag en de UI-spec zijn juridisch geladener dan ze lijken. Of een gegeven een `claim` of een registerwaarde is, beslist wie de last draagt en of het orgaan een grondslag nodig heeft. Een relationele laag die alleen regelwerken leest, mist precies die vragen.

De elementen hier zijn afgeleid uit wat deze repo met RegelHet deelt: de chronolexografie, `frontend-shared/chronolex`, het bronmanifest en de datalaag van de demo.

## Zes vragen voor de keurmeester

Dit zijn de vragen die validatie moet kunnen beantwoorden voordat een bestuurder kan tekenen. Geen ervan is met één bestand te beantwoorden: elke vraag loopt over meerdere elementen. Daarvoor is tooling nodig, en de methode moet ze kunnen herbergen.

| # | Vraag | Elementen | Wanneer het een bevinding is |
| --- | --- | --- | --- |
| 1 | Mag dit orgaan dit besluit nemen? | wet, casus, cel | een bevoegdheid zonder grond in een wet binnen de scope |
| 2 | Wat zet het besluit in gang, en welke plicht ontstaat dan? | wet, UI-spec, berichten | een aanvraag in de tekst zonder handeling in het model, of een formulier zonder aanvraag |
| 3 | Welk gegeven komt van wie, en mag dat zo? | datalaag, UI-spec, reducties | een register van een ander orgaan zonder grondslag, of een afwezigheid die niet past bij de wet |
| 4 | Wat vragen we de burger, en weet het orgaan dat al? | UI-spec, datalaag | een gevraagd veld dat een gezaghebbend register al heeft |
| 5 | Waar heeft het orgaan vrijheid, en hoe is die ingevuld? | wet, beleid | een open term zonder beleid, of beleid zonder ruimte om af te wijken |
| 6 | Welke bevoegdheden heeft de burger na het besluit, en weet hij dat? | wet, berichten, kroniek | bezwaar staat open, maar het bericht noemt het niet |

Wat dat vraagt:

- **Van de tooling:** een graaf over het hele bronmanifest, een profiel per rechtsgebied, en posities uit de tekst als stand-off notities. De uitkomst is een relatiekaart met bevindingen, verankerd aan het element waar ze uit komen.
- **Van de testbaan:** voor elke afgeleide verhouding een scenario dat haar uitoefent. Een bevoegdheid wordt gebruikt, een plicht wordt geschonden, een leiding wordt omgelegd. Zo wordt een verhouding nagerekend in plaats van alleen beweerd.
- **Van de keuring:** de vingerafdruk van de relatiekaart en de antwoorden op de open vragen worden mee ondertekend.
- **Van de methode:** een plek voor de vraag als derde soort bevinding, naast fout en gat, met een jurist die haar beantwoordt.

## Verhouding tot Wetsanalyse

Het Juridisch Analyseschema (JAS) van Wetsanalyse classificeert formuleringen in de tekst: rechtssubject, rechtsbetrekking, rechtsfeit, voorwaarde. Het werkt **vóór** het model, als basis van het kennismodel. Deze laag werkt **over** het model, als toets achteraf.

Het wezenlijke verschil is waar een feit vandaan komt. In JAS is een rechtsfeit een soort formulering. Hier is elk gegeven aan een echte bron gebonden: een register dat gezaghebbend is voor afwezigheid, een aanvraag waarin de burger aanlevert, of een andere cel met een grondslag. Daardoor wordt een verhouding toetsbaar: of er een bevoegdheid tot aanvragen bestaat, zie je aan wie welk gegeven waarvandaan levert.

De twee vullen elkaar aan. JAS-elementen zijn goede ankers voor de tekstkant van de dienst; Hohfeld voegt de algebra toe die de vergelijking met het model mogelijk maakt. Wat hier over JAS staat, komt uit de methode zoals die in de praktijk bekend is, niet uit een bron in deze repo: iemand die met JAS werkt, loopt het na.

## Ravi's kwestie, uitgewerkt

De tekst van Vlietdorp zegt "op verzoek van de belastingplichtige". In de drie lagen:

| Laag | Wat er gebeurt |
| --- | --- |
| Dynamisch | ronde 2 is groen, alle 9 uitkomsten getoetst; niets te zien |
| Structureel | in de graaf vraagt geen handeling om de beschikking van artikel 4 |
| Relationeel | de tekst geeft de belastingplichtige een bevoegdheid; het correlatief, de beslisplicht van het college, ontbreekt in het model |

De bevinding is een **vraag**, geen fout: is artikel 5 een aanvraag in de zin van de Awb? In #2181 beantwoordt ronde 3 haar, door de aanvraag vast te leggen. Het woord "aanvraag" komt in de code niet meer voor: alleen het Awb-profiel weet dat een `AANVRAAG` die bevoegdheid vestigt. Lage Weiden is dan geen gemiste melding meer, maar een leiding naar een regeling buiten de ronde.

## Wat de keuring ermee wint

De keurmeester ziet drie kolommen:

1. **Nagerekend**: wat de testbaan toetste.
2. **Aangesloten**: hoe de keten in elkaar zit, en welke gaten bewust zijn aanvaard.
3. **Beantwoord**: welke rechtsvragen opkwamen, en wat er besloten is.

De derde kolom is het eigenlijke nemen van verantwoordelijkheid voor een interpretatie. De ondertekening legt die interpretatie vast en maakt haar controleerbaar, zonder haar in het model te stoppen.

## Open vragen

- Welke modelelementen dragen welke positie? Een volledige inventaris is het fundament van de dienst.
- Wie stelt een profiel vast, en hoe wordt het zelf gevalideerd?
- Wie mag een rechtsvraag beantwoorden, en weegt dat antwoord mee in de keuring van een ander pakket?
- Hoe ziet een omlegexperiment eruit dat een jurist kan lezen?

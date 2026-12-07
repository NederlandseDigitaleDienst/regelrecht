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

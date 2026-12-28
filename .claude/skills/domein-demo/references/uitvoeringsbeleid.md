# Vooronderzoek uitvoeringsbeleid (fase 3)

De wet zegt wat moet; de uitvoerder bepaalt vaak hoe. Dit onderzoek maakt zichtbaar waar dat
"hoe" staat, of het binnen de wet blijft, en wat ervan uitvoerbaar te maken is. De uitkomst staat
in `dossier/beleid-vs-wet.md` (sjabloon in `assets/dossier/`), de stukken zelf in `bronnen/`.

## Begin bij de open plekken in de wet

Maak eerst de lijst waar beleid kan zitten. Loop de artikelen van de keten langs op:

- **open normen**: "redelijk", "duurzaam", "voldoende", "naar het oordeel van";
- **bevoegdheden**: "kan", "is bevoegd", "mag weigeren";
- **delegatie**: "bij of krachtens", "bij ministeriële regeling", "nadere regels";
- **procedure**: hoe een aanvraag wordt gedaan, welke bewijsstukken, welke termijnen.

Elke plek is een vraag aan het beleid: hoe vult de uitvoerder dit in?

## Waar je zoekt, in deze volgorde

| Bron | Wat je er vindt | Hoe |
|---|---|---|
| Wettenbank, soort "beleidsregel" | Bekendgemaakt beleid van rijksorganen en zelfstandige bestuursorganen | wetten.overheid.nl, zoek op de naam van de regeling en van de uitvoerder; `law-download` haalt het op |
| Lokale regelgeving | Verordeningen en beleidsregels van gemeenten, provincies, waterschappen | lokaleregelgeving.overheid.nl; `law-download` kent de identificatie (CVDR) |
| Publicatiebladen | De bekendmaking zelf, met toelichting: Staatscourant, gemeenteblad | officielebekendmakingen.nl |
| Website van de uitvoerder | Hoe het aan de burger wordt uitgelegd; voorwaarden die nergens anders staan | Bewaar de pagina als tekst met adres en datum |
| Formulieren | Wat er in de praktijk gevraagd wordt | Elk veld is een aanwijzing: welk artikel vraagt hierom? |
| Werkinstructies, handboeken | Het interne "hoe"; soms openbaar gemaakt | Website van de uitvoerder, open.overheid.nl |
| Toelichting bij de wet | Wat de wetgever met een open norm bedoelde | Repo-skill `law-mvt-research` |
| Rechtspraak | Hoe de rechter de norm en het beleid leest | data.rechtspraak.nl, zoek op het artikel |

Noteer per bron wat je zocht en wat je vond, ook als dat niets was. "Geen beleid gevonden over
artikel 5, gezocht in de wettenbank en op de website op 3 december" is een uitkomst.

Krijg je van de gebruiker stukken van de uitvoerder (een use case, bedrijfsregels, een
gegevensmodel), dan zijn dat bronnen van de eerste orde: lees ze helemaal en zet ze in `bronnen/`.

## Vergelijken

Per punt één regel in de tabel, met het artikel, wat de wet zegt, wat het beleid zegt (letterlijk,
met vindplaats) en de soort:

- **vult in**: het beleid geeft een open norm inhoud, binnen de ruimte van de wet;
- **herhaalt**: het zegt wat de wet al zegt;
- **voegt toe**: het vraagt iets wat de wet niet vraagt (een extra bewijsstuk, een extra stap);
- **wijkt af**: het gaat tegen de woorden van de wet in, of is strenger of ruimer dan de wet
  toelaat.

Geef elk punt een status: **geverifieerd** (letterlijk gelezen in de bron), **gedeeltelijk** (de
tekst gelezen, de praktijk niet te controleren) of **niet te verifiëren**. Een afwijking is een
bevinding voor het gesprek met de uitvoerder, geen oordeel: schrijf op wat er staat, niet wat je
ervan vindt.

## Wat wordt uitvoerbaar

Beleid wordt een eigen regelwerk in `beleid/` als het aan drie dingen voldoet:

1. **Bekendgemaakt**: het is vindbaar en geldt (een beleidsregel, een verordening). Een pagina op
   een website is uitleg, geen regel.
2. **Toetsbaar**: het geeft een regel waarmee een geval te beslissen is (een grens, een lijst,
   een voorwaarde), niet alleen een richting.
3. **Het vult een open term in** die in het model van de wet bestaat. Dan krijgt het `implements`
   naar die term, en gaat het in de engine voor op een los oordeel van de behandelaar.

Voldoet het niet, dan blijft de open term een oordeel van de behandelaar (`decided_per_case_by`).
Dat is geen tekortkoming: het laat zien waar de uitvoerder zelf beslist. Zet in het dossier waarom
het niet uitvoerbaar is gemaakt.

Waar het beleid zelf een restgeval openlaat ("in overige gevallen beoordeelt de organisatie"),
is dat in het beleidsregelwerk weer een open term.

## Wat het de omgeving oplevert

- Het beleid staat in de graaf in een eigen kolom, geel, met een lijn naar de open term die het
  invult. In Regelwerken staat het als uitvoeringsbeleid, niet als wet.
- De dia over implements krijgt een echt voorbeeld: de wet laat open, het beleid vult in.
- De vragen aan de uitvoerder (onderaan `beleid-vs-wet.md`) zijn de agenda voor de sessie.

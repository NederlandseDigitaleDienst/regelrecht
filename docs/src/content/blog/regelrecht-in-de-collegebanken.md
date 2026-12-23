---
title: RegelRecht in de collegebanken (JURIX, 2026)
date: '2026-12-23'
author: Floris Lugtmeijer
role: Redesign Analist
affiliation: Nederlandse Digitale Dienst
summary: >-
  Het RegelRecht-team reisde naar Toulouse voor JURIX 2026. Een verslag van de
  conferentie, met vijf vragen uit de rechtsinformatica die relevant zijn voor
  de digitale overheid.
---

Hoe vertaal je wetgeving naar regels die een computer kan uitvoeren? Welke rol
kunnen taalmodellen daarbij spelen? En hoe zorg je ervoor dat een besluit van de
overheid controleerbaar en begrijpelijk blijft?

RegelRecht werkt aan het machine-uitvoerbaar maken van wetgeving en stelt voor
om de regels waarmee de overheid besluiten neemt openbaar te maken. Zo kan
iedereen een besluit narekenen. Binnen de rechtsinformatica wordt al tientallen
jaren onderzoek gedaan naar vragen die daarbij komen kijken. Reden genoeg voor
het RegelRecht-team om van 8 tot en met 10 december af te reizen naar Toulouse
voor de 39e editie van [JURIX](https://www.irit.fr/jurix2026/).

## Van demo tot dialoog

De eerste dag zat het RegelRecht-team in de Manufacture des Tabacs, een
voormalige tabaksfabriek uit 1843 aan het Canal de Brienne die tegenwoordig bij
de universiteit hoort. Anne Schuth en Eelco Hotting verzorgden er de
interactieve tutorial [Rules as Executed](/research/jurix-2026-tutorial). Een
mooie gelegenheid om een groep wetenschappers uitgebreid mee te nemen in de
aanpak van RegelRecht en daarover met hen in gesprek te gaan.

Aan de hand van concrete voorbeelden lieten Anne en Eelco zien hoe je een
besluit van de overheid kunt narekenen. Nieuw was de vergelijking tussen vier
verschillende regeltalen. Hoe leg je daarin vast dat een wet naar een
ministeriële regeling verwijst, dat algemene wetgeving van toepassing is of dat
een andere wet daar juist van afwijkt? De zaal reageerde enthousiast en had
volop vragen over de ervaringen van RegelRecht.

Nederland bleek opvallend goed vertegenwoordigd. Ook buiten de collegezaal
gingen de gesprekken verder. Na de welkomstreceptie in de Salle des Illustres
van het Capitole, het stadhuis van Toulouse, schoof het team met Nederlandse
onderzoekers en hun studenten aan voor wat het restaurant zelf ‘de officieel
beste cassoulet ter wereld’ noemt.

De volgende twee dagen vond de hoofdconferentie plaats in Rempart, een nieuw
universiteitsgebouw met uitzicht op de middeleeuwse stadsmuur waaraan het zijn
naam dankt. Daar zat RegelRecht weer in de collegebanken, en dat beviel goed.
Tussen de presentaties door boden de postersessies volop gelegenheid om met
onderzoekers door te praten. Flora Bos presenteerde haar [masteronderzoek bij
RegelRecht](/research/citizen-explanation) naar uitleg voor burgers. Anne
en Eelco stonden er met een [poster over het
toetsen](/research/rules-as-promised) van
machine-uitvoerbare wetgeving.

## Waarom we aanhaken bij conferenties

Bij RegelRecht brengen we veel domeinkennis en praktijkervaring mee. Samen met
uitvoeringsorganisaties werken we aan concrete casussen rond de wetten en
regelingen die zij uitvoeren. De wetenschap brengt jarenlang denkwerk over de
onderliggende vragen en aandacht voor complexe randgevallen mee.

Welke vraagstukken zijn al onderzocht, welke oplossingen bestaan er en waar
voegt RegelRecht daadwerkelijk iets toe? Het zou zonde zijn om opnieuw het wiel
uit te vinden. Andersom kunnen onderzoekers dankzij de [openbaar beschikbare
broncode](https://github.com/NederlandseDigitaleDienst/regelrecht) van
RegelRecht hun ideeën toetsen aan concrete wetgeving uit de uitvoeringspraktijk.

## Van juridische tekst naar digitale toepassing: inzichten uit JURIX 2026

### Wat het vakgebied bezighoudt

Op [JURIX 2026](https://www.irit.fr/jurix2026/), de internationale conferentie
over juridische kennis- en informatiesystemen, stonden 79 papers op het
programma. Een globale analyse van een selectie van de bijdragen laat zien dat
veel onderzoek zich richt op het doorzoeken, structureren en analyseren van
rechtspraak en andere juridische teksten. Ook juridisch redeneren, het
formaliseren van wetgeving en de toepassing en regulering van AI zijn
terugkerende onderwerpen.

Uit de onderzoeken, tutorials en gesprekken in Toulouse komen vijf vragen naar
voren die relevant zijn voor de digitale overheid.

### 1. Spreken al die regeltalen eigenlijk dezelfde taal?

Voor het vastleggen van wetgeving in code bestaan verschillende regeltalen, elk
met hun eigen uitgangspunten en mogelijkheden. Maar hoe vergelijk je regels die
in verschillende talen zijn vastgelegd? En kun je ze ook naar elkaar vertalen?

Robert Kowalski en Miguel Calejo presenteerden tijdens hun tutorial over
[Logical English](https://github.com/mcalejo/jurix2026-tutorial) een taal die
leest als gewoon Engels en die een computer toch kan uitvoeren. Kowalski begon
met de instructies voor een noodsituatie in de Londense metro. Calejo liet
vervolgens zien hoe regels uit uiteenlopende systemen, waaronder Catala,
OpenFisca en LegalRuleML, in een gemeenschappelijke taal kunnen worden
uitgedrukt. De onderzoekers controleerden de vertalingen aan de hand van de
oorspronkelijke systemen of een onafhankelijke referentie.

Elke regeltaal heeft haar eigen manier om juridische regels vast te leggen. De
voorbeelden laten zien dat je die regels toch in een gemeenschappelijke taal
kunt uitdrukken en de uitkomsten kunt vergelijken. Ook RegelRecht onderzocht
tijdens de [eigen tutorial](/research/jurix-2026-tutorial) hoe vier regeltalen
de samenhang tussen wettelijke regelingen vastleggen.

### 2. Welke rol spelen taalmodellen?

Taalmodellen worden ingezet om rechtspraak te doorzoeken, argumenten te
herkennen en wetgeving te analyseren. Hoe goed ze daarin zijn, hangt onder meer
af van de taak die ze krijgen.

[Azra At en haar medeonderzoekers](https://cris.unibo.it/handle/11585/1097416)
onderzochten hoe taalmodellen verbanden tussen argumenten herkennen in
uitspraken van het Hof van Justitie van de Europese Unie. De beste resultaten
behaalden ze door het model de hele argumentatie in één keer te laten
reconstrueren. De beschikbare context bleek daarbij belangrijker dan de keuze
voor een specifiek taalmodel.

In [Before the
Logic](https://jurisinformaticscenter.github.io/LEGATO2026/LEGATO2026proceedings.pdf#page=63)
onderzochten Tomáš Polák en zijn collega's hoe taalmodellen de structuur van
Tsjechische belastingwetgeving herkennen. Over de vraag om wat voor soort norm
het gaat, waren de modellen het doorgaans eens. Bij het afbakenen van
voorwaarden en opsommingen daalde de overeenstemming soms tot 38 procent.

Taalmodellen kunnen dus helpen om de structuur van juridische teksten bloot te
leggen. Bij het vertalen van wetgeving naar uitvoerbare regels blijft het
belangrijk om die analyse te controleren. Het maakt nogal wat uit of een
voorwaarde voor een hele opsomming geldt of alleen voor het laatste onderdeel
daarvan.

### 3. Hoe ga je om met de samenhang tussen regels?

Wie wil bepalen op welke ontslagvergoeding iemand in Frankrijk recht heeft, komt
er met het lezen van de wet alleen vaak niet. Ook de toepasselijke cao,
afspraken binnen een bedrijf en de arbeidsovereenkomst kunnen van invloed zijn.
Bovendien kunnen die regelingen in de loop van de tijd veranderen.

In het onderzoek naar
[A-Lex](https://jurisinformaticscenter.github.io/LEGATO2026/LEGATO2026proceedings.pdf#page=19)
werkten Guel Faure, Jean Krivine en Eïtan Carta-Lag uit hoe een systeem kan
helpen om te bepalen welke regels in een concrete situatie van toepassing zijn.
Aan de hand van het Franse arbeidsrecht lieten ze zien hoe het systeem stap voor
stap de relevante bepalingen selecteert en een deskundige om aanvullende
informatie vraagt wanneer die nodig is om verder te komen.

In [When Rules Change the
Rules](https://jurisinformaticscenter.github.io/LEGATO2026/LEGATO2026proceedings.pdf#page=31)
liet Jonathan Garbe zien dat vergelijkbare vraagstukken zich zelfs binnen één
wetsartikel voordoen. In een bepaling uit het Duitse burgerlijk wetboek moet een
schuldeiser onder bepaalde omstandigheden eerst een termijn stellen waarbinnen
de ander alsnog aan zijn verplichtingen kan voldoen. Een uitzondering laat die
verplichting vervallen. Een andere uitzondering vervangt de termijn door een
waarschuwing. Maar wat gebeurt er als beide uitzonderingen tegelijk van
toepassing zijn? In dit geval hoeft de schuldeiser geen termijn te stellen en
evenmin een waarschuwing te geven.

Wie deze bepaling in code vastlegt, moet dus ook beschrijven hoe de
uitzonderingen op elkaar inwerken. Alleen het afzonderlijk vastleggen van de
hoofdregel en de uitzonderingen is daarvoor onvoldoende.

### 4. Waar houdt berekenen op en begint beoordelen?

Wisten de betrokkenen bij een transactie dat ze schuldeisers benadeelden, of
hadden ze dat behoren te weten? Die vraag kan bij een faillissement van belang
zijn. In [Machina Pauliana](https://arxiv.org/html/2610.26241v1) onderzochten
Daan Boven, Gregor Behnke en David Graus hoe technologie kan helpen bij de
toepassing van de actio pauliana uit de Faillissementswet.

De onderzoekers legden de vaste onderdelen van het wetsartikel vast in de
regeltaal Catala. Voor de beoordeling van open normen gebruikten ze een
taalmodel dat relevante rechtspraak bij de afweging betrekt. Juist de vraag wat
iemand wist of behoorde te weten, bleek in de onderzochte zaken het lastigst.

Het onderzoek laat ook zien waarom het zinvol kan zijn om berekeningen en
juridische beoordelingen afzonderlijk te behandelen. Zo plaatste een taalmodel
een rechtshandeling uit 2005 binnen een jaar voor een faillissement uit 2009. De
vastgelegde rekenregels wezen dat terecht af. In de toelichting van het
taalmodel bleef de onjuiste redenering echter staan.

Ook wanneer een juridisch begrip nauwkeurig is beschreven, kan de toepassing
ervan een beoordeling van de omstandigheden vereisen. Bij RegelRecht is een
berekende uitkomst daarom een vertrekpunt. Waar de wet ruimte laat voor een
oordeel, blijft het aan het bevoegd gezag om die afweging te maken.

### 5. Hoe blijft een digitaal besluit controleerbaar en begrijpelijk?

Een belangrijk aspect van de digitale uitvoering van wetgeving is
herleidbaarheid. Kun je van ieder onderdeel van de code terugvinden op welke
wettelijke bepaling het is gebaseerd? Bij het omzetten van wetgeving naar code
worden keuzes gemaakt over de interpretatie van de wet. Uitvoeringsorganisaties
maken die keuzes al in software die vaak niet openbaar is. RegelRecht stelt voor
om de uitvoerbare regels te publiceren en zo die keuzes zichtbaar te maken.

Een burger die een besluit ontvangt, wil ook weten welke regels en persoonlijke
omstandigheden in dat specifieke geval de doorslag gaven. [Flora
Bos](/research/citizen-explanation) onderzocht hoe taalmodellen de stappen van
een berekening aan burgers kunnen uitleggen. In een fictief voorbeeld uit haar
onderzoek kreeg een 68-jarige terecht zorgtoeslag toegekend. Het taalmodel
vermeldde daarbij dat de aanvrager vanwege de leeftijd extra ondersteuning
kreeg. In werkelijkheid speelde die leeftijd alleen een rol bij de vraag of de
aanvrager aan de minimumleeftijd van 18 jaar voldeed.

Wanneer het taalmodel expliciet meekreeg welke wettelijke voorwaarden
doorslaggevend waren, sloot de uitleg gemiddeld beter aan bij de berekening, al
ging het in dit voorbeeld ook dan mis.
Tegelijkertijd beoordeelden juridische deskundigen een uitleg die burgers
begrijpelijk vonden niet altijd als juridisch correct.

### Wat betekent dit voor de digitale overheid?

Regeltalen maken wetgeving uitvoerbaar. Taalmodellen kunnen helpen om juridische
teksten te analyseren en besluiten toe te lichten. Bij beide toepassingen blijft
het nodig om vast te leggen hoe de wet is uitgelegd en welke afwegingen zijn
gemaakt.

Voor RegelRecht betekent dit dat zichtbaar moet zijn welke regels en gegevens de
uitkomst bepaalden en waar een mens een oordeel velde. Wie wil begrijpen waarom
iemand wel of geen recht heeft op een voorziening, moet uiteindelijk de weg van
het besluit terug naar de wet kunnen volgen.

# De presentatie: per dia wat erop moet

Het verhaal gaat van buiten naar binnen: eerst wat de regeling is, voor iemand die haar niet kent;
dan hoe RegelRecht werkt, met voorbeelden uit deze regeling; dan hoe déze regeling is
gemodelleerd. De soorten inhoud (`regels`, `lijst`, `keten`, `schema`, `code`, `opbouw`, `demo`)
en hun velden staan in `dias.md`; lees dat voordat je dia's schrijft.

Het concept in `src/data/dias.js` heeft de goede opbouw en echte schema's en YAML, maar de zinnen
zijn machinaal. Elke dia met `concept: true` schrijf je; `npm run af` controleert daarna de
volgorde, de volledigheid en de afkortingen.

## Wat een dia goed maakt

- **Hij zegt iets over deze regeling.** "Een artikel leest de uitkomst van een ander artikel" is
  uitleg; "Artikel 2 vraagt niet opnieuw of iemand verzekerd is: het leest wat de
  Zorgverzekeringswet bepaalt" is een dia.
- **Eén gedachte.** Hooguit twee of drie soorten inhoud; wat niet past, is een tweede dia.
- **Voluit.** Geen afkorting voordat zij is geïntroduceerd als "Algemene wet bestuursrecht
  (Awb)". De dia over de regelwerken introduceert de korte namen van de wetten; daarna mag je ze
  gebruiken. Andere afkortingen (van registers, organisaties, soorten regelingen) schrijf je
  voluit, of introduceer je op dezelfde manier op de dia waar ze voor het eerst staan.
- **Gewone woorden in de lopende tekst.** Namen uit het model staan alleen in een schema (de
  regel in vaste letter) of in de YAML.
- **Geen plekhouder en geen leeg vak.** Komt iets in deze regeling niet voor, zeg dat dan in een
  zin, met waarom.

## 0. Titel

`soort: 'titel'`, `kop` de naam van de regeling, `sub` wat de zaal gaat zien, `voet` de
organisaties en de gelegenheid.

## 1. De regeling (drie dia's)

**Waar gaat de regeling over?** Twee à drie zinnen die een buitenstaander begrijpt: wat regelt
ze, voor wie, en waarom bestaat ze. Daaronder een `lijst`: wie vraagt aan, wie beslist, wat het
oplevert (het besluit, met een orde van grootte als het een bedrag is), waar het staat. Geen
YAML, geen termen uit het model. Haal de inhoud uit de wettekst en de toelichting, niet uit de
namen van de uitkomsten.

**Welke regelwerken erbij horen.** Een `lijst` met per regelwerk de volle naam, de korte naam
tussen haakjes, en in één zin wat het voor deze beslissing doet ("bepaalt wie verzekerd is",
"geldt voor elk besluit, zonder dat de regeling haar noemt"). Uitvoeringsbeleid hoort hier ook,
met wat het invult. Meer dan zes: neem de belangrijkste en noem de rest in één regel.

**De vragen die de regeling stelt.** Een `keten`: de vragen uit `data/keten.js`, in de volgorde
waarin een behandelaar ze beantwoordt, elk met de artikelen die het antwoord geven. Drie tot vijf.

## 2. De techniek (vier dia's)

**De wettekst als bron.** Vier zinnen: RegelRecht maakt de wet zelf uitvoerbaar; de bron is de
geldende tekst bij een vaste versiedatum; een interpretatie staat bij het lid waarop ze rust;
waar de wet de uitvoerder laat oordelen, blijft dat een oordeel van een mens. Daaronder één
stukje YAML uit deze regeling waarin een interpretatie staat (`legal_basis` met `explanation`),
als die er is.

Dan de drie verbanden, elk op een eigen dia met dezelfde opbouw: een `schema` met artikelen uit
déze regeling, twee stukjes echte YAML (de ene en de andere kant van het verband), en één zin die
zegt wat het hier betekent.

**1. Binding: lees de uitkomst van een ander artikel.** Links de artikelen die iets bepalen (met
de naam van de uitkomst), rechts het artikel dat ze leest. Kies één binding binnen de regeling en
één over de grens van een regelwerk (gestreept). YAML: de `input` met `source` van de lezer,
eenmaal zonder en eenmaal met `regulation`.

**2. Implements: de wet laat het aan een ander over.** Links het artikel met de open term, rechts
wie hem invult: een lagere regeling, uitvoeringsbeleid, of de behandelaar. YAML: de `open_terms`
van de wet en de `implements` van de invuller. Is er geen invulling geladen, dan laat de dia de
open term zien met wie per geval beslist, en zegt hij dat erbij. Laat de wet in het model niets
open, zeg dat dan in twee zinnen en laat het schema weg.

**3. Hooks: algemene regels haken zelf aan.** Links het besluit van de regeling (met zijn
rechtskarakter), rechts de artikelen van de Algemene wet bestuursrecht die aanhaken, elk met wat
ze doen (motivering, bezwaartermijn, wanneer de termijn begint). YAML: `produces` van het besluit
en `hooks` van het aanhakende artikel. Daaronder de zin dat de regeling die wet nergens noemt.

Het concept bouwt deze drie uit de regeling op. Controleer de keuze van het voorbeeld (is dit de
binding die het verhaal draagt?), schrijf de `sub` van elke knoop als wat het artikel bepaalt in
gewone woorden, en schrijf de zin eronder.

## 3. De modellering (drie dia's)

Dit is waar de zaal begrijpt wat er met de regeling is gebeurd. Wees precies.

**Van bron tot uitvoerbaar regelwerk.** Een `opbouw`: links waar het vandaan komt (wetten en
besluiten, uitvoeringsbeleid, wat is geraadpleegd maar niet meegenomen, toelichting en
rechtspraak), rechts de stappen met getallen en een status: binnenhalen, versie controleren,
uitvoerbaar maken, testen, controleren. De `conclusie` zegt wat wel en wat bewust niet
uitvoerbaar is gemaakt. Elk getal uit de inventaris of het dossier.

**Van artikel naar model.** Het besluitartikel uitgelicht: links de zin uit de wet die de kern
is (letterlijk), rechts wat het model ervan vastlegt. Een `lijst` met drie regels in woorden: wat
het artikel vraagt (wat de aanvrager meegeeft, wat uit een ander artikel of een register komt),
wat het oplevert, en wat open blijft en wie dat invult.

**Keuzes die we maakten.** Twee tot vier keuzes, elk als "de wet zegt X, het model leest dat als
Y, omdat Z", met het artikel. Bronnen: de toelichtingen bij het lid (`legal_basis.explanation`),
de markeringen, `dossier/bevindingen.md` en wat de controle opleverde. Een scenario dat faalt of
een vraag aan de uitvoerder hoort hier: het laat zien waar het model nog niet af is.

## 4. De begrippen

Eén dia: twee of drie begrippen waar de regeling op draait, elk met de wettekst letterlijk uit
`data/begrippen.js` en het artikel als trefwoord (`'drempelinkomen · Wzt, artikel 1'`). Geen
eigen omschrijving: de dia laat zien wat de wet zegt. Kies bij voorkeur een begrip dat iets anders
betekent dan in de omgangstaal of dat uit een andere wet komt.

## 5. De tests

Wat een scenario is in één zin, dan een `lijst` per groep scenario's met het aantal en wat ze
toetsen, en hoeveel er slagen (geteld in de app, met de datum als commentaar).

## 6. Nu in de app

`demo` met de tabbladen in de volgorde waarin je ze laat zien. De aanvraag met de graaf is het
hoogtepunt; zet erbij welke situatie je kiest.

## Nalopen

1. `npm run af`.
2. In de browser het meetscript uit `dias.md`: geen dia loopt over.
   Loopt er een over: eerst de tekst inkorten, dan het schema lager, dan pas splitsen.
3. Lees elke dia hardop, zoals de zaal hem hoort. Klopt elke bewering met de wettekst en het
   model? Zou iemand die de regeling niet kent hem volgen?

---
name: domein-demo
description: >
  Zet een demo-omgeving neer voor een domein, een casus of één regeling: een presentatie in dia's met
  de werkende demo erachter, in één app (Vue 3 en het NLDD design system). Twee startpunten. Met een
  regeling: het stelsel in kaart, vooronderzoek naar het uitvoeringsbeleid, de regeling ophalen en
  uitvoerbaar maken, en dan de volledige omgeving met de graaf van artikelen, een aanvraagsysteem
  (aanvrager en behandelaar, trace, besluit als brief), de regelwerken met tekst naast model, de
  begrippen, de scenario's, een controle van elke verwijzing en een volledige presentatie. Nog zonder
  regeling: alleen de vorm en de presentatie, met een licht sjabloon dat meteen draait. Gebruik deze
  skill zodra iemand een demo, proof of concept, aanvraagsysteem of presentatie-omgeving wil: "maak
  een domeindemo", "maak een omgeving voor de huurtoeslag", "demo op basis van BWBR0018451", "zet het
  stelsel neer voor deze wet en maak het uitvoerbaar", "maak een demo voor de sessie met organisatie
  X", "ik wil een presentatie met de demo erachter", "voeg een dia of tabblad toe", "/domein-demo
  wet_open_overheid", en ook om een bestaande omgeving af te maken ("loop de controle na", "maak de
  presentatie af"). Niet voor een kaart in het fysieke domein (skill kaartdemo-ontwerp), niet voor
  alleen de analyse (skill regelrecht-stelselanalyse) en niet voor losse git-stappen.
---

# Domeindemo: van regeling naar proof of concept

Een app waarin de presentatie en de werkende demo bij elkaar zitten. Kies eerst het startpunt:

| Situatie | Startpunt |
|---|---|
| Er is een regeling (een naam, een `$id` of een BWB-nummer) | **A. Met een regeling**: alle fasen hieronder |
| Er is een casus of een sessie, maar nog geen regeling; of er is alleen een presentatie nodig | **B. Nog zonder regeling**: de vorm en de dia's |

De vorm (de pill, de tabbladen, de dia's) is voor beide gelijk en staat in `references/vorm.md`.

## B. Nog zonder regeling

```bash
node .claude/skills/domein-demo/scripts/maak-omgeving.mjs vorm "<titel>" --doel <map> [--org "Naam"] [--tab "Aanvragen"]
```

Dat zet een app neer die meteen draait, zonder engine en zonder regelwerken.

1. **Schrijf eerst het verhaal** in `src/data/dias.js` (velden in `references/dias.md`). De dia's
   laten zien welke tabbladen en gegevens je nodig hebt.
2. **Vul de tabbladen** Regelwerken, Uitvoeren en Begrippen. Een tabblad dat nog niet af is, zegt
   dat zelf.
3. **Vervang elke `%%...%%`** (zoek met `grep -rn '%%' src index.html package.json`) en loop de
   lijst onderaan `references/vorm.md` na.

Komt de regeling later, ga dan verder met A in een nieuwe map. Neem de dia's die je al schreef over
in `app/src/data/dias.js` bij fase 7; de volgorde uit `references/verhaal.md` gaat dan voor.

## A. Met een regeling

Eén regeling in, een proof of concept uit. Dat is meer dan een app
neerzetten: de app laat zien wat er aan de regeling is gedaan, dus dat werk moet eerst gebeuren.
De volgorde ligt vast:

```
1 afbakenen → 2 stelsel → 3 uitvoeringsbeleid → 4 uitvoerbaar maken → 5 neerzetten
                                                                          ↓
                    8 opleveren ← 7 afmaken (teksten, presentatie) ← 6 controleren
```

Sla geen fase over. Is een fase al gedaan (de regeling staat uitvoerbaar in het corpus, met
scenario's), stel dat dan vast, schrijf het op in het dossier en ga door.

**Voer alle fasen in één keer uit, zonder tussendoor op de gebruiker te wachten.** Dat is het doel
van deze skill: één regeling in, een proof of concept uit. Waar een keuze nodig is, neem je de
standaardkeuze uit de tabel hieronder (of, als die er niet is, de keuze die het dichtst bij de
wettekst blijft en het minst bouwt), schrijf je haar in `dossier/keuzes.md` met de reden en het
alternatief, en werk je door. Na elke fase meld je in één regel wat er ligt en ga je verder. Je
stopt alleen als de regeling niet te vinden is, als er geen besluit uit de wet volgt, of als een
stap iets onomkeerbaars buiten het project zou doen (pushen, publiceren, iets verwijderen dat je
niet zelf hebt gemaakt). Aan het eind leg je alle keuzes in één keer voor.

| Keuze | Standaard |
|---|---|
| Welk berekeningsjaar | het jaar dat vandaag geldt, tenzij de gebruiker een jaar noemt |
| Een wet met meer besluiten | het besluit waar de aanvrager om vraagt (de toekenning) |
| Een verwijzing naar een bedrag in een andere regeling (indexering, vaststelling) | ophalen en binden |
| Een begrip met een eigen uitgebreide regeling elders (partnerbegrip, inkomensbegrip) | als gegeven laten binnenkomen, met een bevinding; niet volledig uitvoerbaar maken |
| Verouderde tekst in het corpus | nieuwe versie uit de geldende tekst; de oude als bevinding |
| Beleid dat niet bekendgemaakt is | geen regelwerk; oordeel van de behandelaar |

## Bijhouden terwijl je werkt

Vanaf de eerste stap houd je in `dossier/` bij:

- `werklog.md`: per fase de stappen, met de skill die je gebruikte, en een tabel met elke bron
  die je raadpleegde (link of corpuspad, datum, waarvoor). Aan het eind volgt er een boom uit.
- `keuzes.md`: elke keuze met reden en alternatief.

Deze skill leunt op andere skills en doet hun werk niet over:

| Voor | Gebruik |
|---|---|
| Het stelsel, de bevindingen, de cyclus van plannen tot verifiëren | repo-skill `regelrecht-stelselanalyse` (begin bij twijfel bij `regelrecht-dossier`) |
| Een regelwerk ophalen | repo-skill `law-download` |
| De tekst vergelijken met de geldende versie | repo-skill `law-version-drift-check` |
| Een regelwerk uitvoerbaar maken, met toelichting en terugvalidatie | repo-skill `law-interpret` (roept `law-mvt-research`, `law-generate`, `law-reverse-validate`) |
| Checkpoints en traces in scenario's | repo-skill `regelrecht-scenario-traces` |
| Branch, commit en pull request in de repo | `AGENTS.md` in de hoofdmap |
| De proof of concept later in de monorepo zetten | repo-skill `poc-add` |

## Het project

Alles van één regeling staat bij elkaar, in een map buiten deze repo. Je kiest de plek met
`--doel <map>`, of voor alle projecten tegelijk met de omgevingsvariabele `RR_CASUSSEN`:

```
<projectmap>/
  app/        de omgeving
  bronnen/    wat is opgehaald: wetteksten, beleidsstukken, formulieren, met vindplaats en datum
  beleid/     uitvoeringsbeleid dat uitvoerbaar is gemaakt (YAML), buiten de repo
  dossier/    stelsel.md, beleid-vs-wet.md, bevindingen.md, validatie.json
```

De wetten en besluiten zelf staan in de RegelRecht-repo, in een eigen worktree en branch
(zie `AGENTS.md`). Beleid van de uitvoerder gaat niet ongevraagd de repo in: dat
staat in `beleid/` van het project.

## Fase 1. Afbakenen

Stel vast, en schrijf in `dossier/stelsel.md`:

- **de beslissing**: één besluit van één uitvoerder (een toekenning, een inschrijving, een
  vergunning), met het artikel waar het staat;
- **wie aanvraagt** en **wie beslist**;
- **wat erbuiten valt** en waarom (bezwaar en beroep, terugvordering, overgangsrecht).

Kijk daarna wat er al is:

```bash
node .claude/skills/domein-demo/scripts/maak-omgeving.mjs zoek "<naam, $id of BWBR…>"
```

Dat toont per corpus (deze werkmap en elke andere worktree) de versies, hoeveel artikelen uitvoerbaar zijn en
hoeveel scenario's er zijn. Is de beslissing onduidelijk (een wet met tien besluiten), kies dan
volgens de standaardkeuzes en leg dat vast in dossier/keuzes.md; de rest volgt eruit.

## Fase 2. Het stelsel

Een regeling staat niet op zichzelf. Breng in kaart welke regelwerken erbij horen, met de
repo-skill `regelrecht-stelselanalyse` als werkwijze (plannen, ophalen, valideren, classificeren):

1. **Volg de verwijzingen** vanuit het besluitartikel: naar definities, naar andere wetten
   waaruit gelezen wordt, naar lagere regelingen die iets invullen (delegatie: "bij of krachtens
   algemene maatregel van bestuur", "bij ministeriële regeling"), en naar algemene wetten die
   gelden zonder genoemd te worden (de Algemene wet bestuursrecht bij elk besluit).
2. **Haal op wat ontbreekt** met `law-download`, in de worktree. Een heel groot regelwerk haal je
   gefilterd op: alleen de artikelen waarnaar verwezen wordt.
3. **Controleer de versie** van elk regelwerk dat je gaat bewerken met `law-version-drift-check`.
   Zonder schoon rapport geen wijziging in de YAML.
4. **Leg vast** in `dossier/stelsel.md`: per regelwerk de soort, de versie, waarom het erbij
   hoort en de stand; en per verwijzing naar buiten de keuze (ophalen of bewust erbuiten).

Klaar als: elk regelwerk waar het besluit op rust als tekst in het corpus staat, en van elke
verwijzing naar buiten is besloten wat ermee gebeurt.

## Fase 3. Vooronderzoek uitvoeringsbeleid

Hoe past de uitvoerder de regeling toe? Zie `references/uitvoeringsbeleid.md` voor waar je zoekt
en hoe je vergelijkt. In het kort:

1. **Zoek** bekendgemaakt beleid (beleidsregels in de wettenbank en de publicatiebladen), de
   website van de uitvoerder, formulieren en werkinstructies, en de toelichting en rechtspraak
   bij de open normen. Bewaar wat je vindt in `bronnen/`, met vindplaats en datum.
2. **Vergelijk** per open norm of keuze in de wet: wat zegt het beleid, en is dat invullen,
   herhalen, afwijken of toevoegen? Schrijf dat in `dossier/beleid-vs-wet.md`.
3. **Beslis per punt**: is het beleid bekendgemaakt en concreet genoeg (een toetsbare regel), dan
   wordt het een regelwerk dat de open term invult (`implements`). Zo niet, dan blijft de term
   een oordeel van de behandelaar, en staat in het dossier waarom.

Vond je niets, zeg dat dan ook, met waar je hebt gezocht. Verzin geen beleid.

## Fase 4. Uitvoerbaar maken

Per artikel van de keten, met `law-interpret`, in deze vaste volgorde per stukje tekst: binding
(een ander artikel zegt het al), open term (de wet laat het aan een ander), markering (het
format kan het nog niet), en pas dan model. Daarbij:

- **Het besluit** krijgt `produces` met zijn rechtskarakter, zodat de Algemene wet bestuursrecht
  kan aanhaken.
- **Oordelen van de uitvoerder** worden open termen met `decided_per_case_by`; de engine vult
  ze niet in. Meerekenen kan alleen met een engine die findings kent; die op main kan dat nog niet
  (zie `references/omgeving.md`).
- **Beleid** uit fase 3 wordt een eigen regelwerk in `beleid/` met `implements`.
- **Scenario's**: per vraag van de keten ten minste een toekenning, een afwijzing en een
  grensgeval, met de bron van de verwachte uitkomst als tag (`@bron-wettekst`,
  `@bron-toelichting`, `@bron-beleidsregel`). Gebruik checkpoints op de schakels van de keten
  (`regelrecht-scenario-traces`), niet alleen op de einduitkomst.
- **Draai de scan** `python3 script/cross-law-integriteit.py <corpus>` en de tests (`just bdd`):
  geen binding die naar niets wijst.
- **Classificeer elke bevinding** in vieren (fout in het model, fout in de wet, beperking van de
  engine, open norm die open blijft) en schrijf haar in `dossier/bevindingen.md`.

Klaar als: het besluit met de engine is uit te rekenen voor de scenario's, en de scan schoon is.

## Fase 5. De omgeving neerzetten

```bash
node .claude/skills/domein-demo/scripts/maak-omgeving.mjs maak <$id> --doel <map> [--corpus <pad>] [--org "Naam"] [--org-kort "Kort"]
```

- Verzamelt het stelsel uit het corpus (wat de regeling leest, wat haar scenario's laden, wat
  haar open termen invult, de Algemene wet bestuursrecht bij een besluit) plus het beleid in
  `beleid/`, en meldt wat genoemd wordt maar ontbreekt. Leg de lijst naast `dossier/stelsel.md`:
  ze moeten gelijk zijn.
- Zet het project en de app neer, kopieert regelwerken en engine, en maakt een eerste versie van
  de aanvraag, de keten, de dia's en de begrippen.
- Kiest het corpus waar de regeling het meest uitvoerbaar is; geef `--corpus` mee voor de
  worktree waarin je in fase 2 tot en met 4 werkte.
- Verandert er later iets in het corpus of in `beleid/`: `maak-omgeving.mjs ververs <project>`.
  Dat laat de geschreven teksten staan.

Start met `PORT=3310 npm run dev` in `app/` (kies een vrije poort).
De eerste versie draait, maar is niet af: alles wat machinaal is, draagt `concept: true`.
**Laat de omgeving in deze stand aan niemand zien als het resultaat.**

Wat de app heeft, zie `references/omgeving.md`: de tabbladen, het graafscherm, en wat de app wel
en niet zelf doet.

## Fase 6. Controleren: de eerste stap in de omgeving

De omgeving opent de eerste keer op het tabblad **Controle**. Daar staat alles wat de regeling
met iets anders verbindt, als lijst om na te lopen, in zes stappen: de bronnen, de verwijzingen
in de tekst, de bindingen in het model, de open termen, de besluiten met wat erop aanhaakt, en
de scenario's. Zie `references/controle.md`.

1. **Loop zelf eerst alles na.** Lees elk punt dat de app aanwijst (een verwijzing naar een
   regelwerk dat niet geladen is, een artikel dat ontbreekt, een binding die naar niets wijst,
   een verwijzing waar het model niets mee doet) en zoek uit wat er aan de hand is: lees de zin
   en het doelartikel. Los op wat een fout in het model of het stelsel is (terug naar fase 2 of
   4, daarna `ververs`), en schrijf de rest in `dossier/bevindingen.md`.
2. **Loop het daarna met de gebruiker door**, stap voor stap in de app. Dit is zijn controle,
   niet de jouwe: jij zet niets op "klopt". Zeg per stap wat je zelf al vond en waar je een
   oordeel nodig hebt.
3. **Verwerk** wat de gebruiker markeert: de app schrijft het naar `dossier/validatie.json`.
   Elk punt met "klopt niet" of "vraag" wordt een bevinding, met een label en een actie.

Pas als de controle is afgerond (of de gebruiker zegt dat de open punten mogen blijven staan),
ga je door naar de teksten: die beschrijven een stelsel dat klopt.

## Fase 7. Afmaken: alles ingevuld

Nu het schrijfwerk. Elk bestand in `app/src/data/` heeft onderdelen met `concept: true`; schrijf
de tekst en haal die regel weg.

| Bestand | Wat je schrijft | Leidraad |
|---|---|---|
| `keten.js` | De vragen die een behandelaar in volgorde beantwoordt, met hun artikelen | `references/omgeving.md` |
| `regeling.js` | Het aanvraagsysteem: wie wat invult, labels, oordelen, besluit, situaties | `references/aanvraag.md` |
| `dias.js` | De presentatie, volledig | `references/verhaal.md` |
| `begrippen.js` | Per begrip de wettekst, letterlijk, met de vindplaats; geen eigen omschrijving | `references/begrippen.md` |

De presentatie heeft een vaste opbouw: **de regeling** (waar gaat ze over, welke regelwerken,
welke vragen), **de techniek** (de wettekst als bron, en dan binding, implements en hooks, elk
met een schema en echte YAML uit deze regeling), **de modellering** (van bron tot uitvoerbaar,
één kernartikel van tekst naar model, de keuzes), dan begrippen, tests en de demo.

Schrijfregels voor alles wat een mens leest (dia's, labels, brieven). De begrippen vallen
hierbuiten: die volgen letterlijk de wet, zonder eigen omschrijving:

- **Informatief.** Elke dia zegt iets over déze regeling dat de zaal nog niet wist. Geen dia die
  alleen een kopje en een algemene zin heeft.
- **Geen plekhouders, nergens.** Geen procenttekens om iets heen, geen "nog invullen", geen
  namen uit het model als label.
- **Zo min mogelijk afkortingen.** Schrijf voluit. Een afkorting mag pas nadat zij is
  geïntroduceerd, als "Algemene wet bestuursrecht (Awb)"; de dia over de regelwerken is daar de
  plek voor. Dat geldt ook voor de korte namen van wetten en voor woorden als AMvB en BRP.
- **Elk getal komt uit de inventaris** (`src/data/inventaris.json`) of uit de app, met de datum
  van de telling als commentaar.
- Eigen teksten noemen de uitvoerder bij haar naam; wettekst en namen uit het model blijven
  letterlijk.

## Fase 8. Opleveren

De omgeving is pas af als dit allemaal waar is. Loop het na, in deze volgorde:

1. `npm run af` in `app/` geeft geen fouten. Het script controleert: geen concepten of
   plekhouders, de presentatie volledig en in de vaste volgorde met de drie technische dia's,
   geen afkorting vóór haar introductie, elk begrip met een wettekst die letterlijk in zijn artikel staat en zonder eigen omschrijving, geen modelnamen als
   label, elke situatie wijst naar een bestaand scenario. Het meldt ook de stand van de controle.
2. In de browser, zelf gekeken:
   - geen dia loopt over (meetscript in `references/dias.md`), en lees elke
     dia één keer zoals de zaal hem leest: klopt het, en zegt het iets?
   - elke situatie loopt van kiezen tot brief; het advies van de engine is wat het scenario
     verwacht (hangt de uitkomst af van een oordeel, dan geldt dat alleen met een engine die
     findings kent; meld het als die er niet is); de graaf volgt de stap en het veld;
   - een dubbelklik op een artikel in de graaf opent de tekst;
   - "Alles uitvoeren" bij de scenario's; een scenario dat faalt, heeft een reden die je noemt;
   - licht en donker.
3. Het dossier is bij: `stelsel.md`, `beleid-vs-wet.md`, `bevindingen.md`.

Meld dan wat er ligt, wat de controle opleverde, welke bevindingen open staan en welke vragen er
voor de uitvoerder zijn. Wat je niet in de browser hebt bekeken, is niet af; zeg dat dan.

## Regels die altijd gelden

- Alle gegevens in de omgeving zijn fictief, en dat staat bovenaan het aanvraagsysteem.
- De engine rekent elke uitkomst uit; de app beslist niets (`references/omgeving.md`).
- Aan de wettekst verandert niets. Een vermoeden dat het model niet klopt wordt eerst een
  scenario (in de repo, of in `app/scenarios/` met `@bron-controle` en uitleg) en een bevinding.
- Deze repo is openbaar. Beleid, gegevens en namen uit een casus blijven in het project en komen
  niet zonder toestemming in de repo.
- Niets pushen of publiceren zonder dat erom gevraagd is.

## Bestanden

- `scripts/maak-omgeving.mjs`: `zoek`, `maak`, `ververs`, `vorm`.
- `assets/sjabloon/`: de app. `scripts/copy-assets.js`, `scripts/inventaris.mjs` en
  `scripts/af.mjs` zitten erin.
- `assets/sjabloon-vorm/`: wat er anders is als er nog geen regeling is; de rest komt uit
  `assets/sjabloon/`.
- `assets/dossier/`: de drie dossierbestanden als sjabloon.
- `references/uitvoeringsbeleid.md`: het vooronderzoek van fase 3.
- `references/controle.md`: de zes stappen van de controle en hoe je de bevindingen verwerkt.
- `references/vorm.md`: de vorm van de app, voor beide startpunten.
- `references/dias.md`: de soorten inhoud op een dia, hun velden en het meetscript.
- `references/omgeving.md`: de tabbladen, het graafscherm, de keten.
- `references/aanvraag.md`: `regeling.js` veld voor veld.
- `references/verhaal.md`: de presentatie, per dia wat erop moet.
- `references/begrippen.md`: de begrippen, letterlijk uit de wet.

# De demo is meertalig

Deze regels gelden voor `frontend-demo/` en voor `corpus/demo/`. De hoofdregels
staan ook in de `AGENTS.md` in de root. Paden die met `src/` of `scripts/`
beginnen zijn relatief aan `frontend-demo/`, andere aan de root van de repo.

`frontend-demo/` draait in het Nederlands, het Engels, het Fries en het Frans.
**Nederlands is de bron**: elke tekst staat eerst in `src/i18n/nl.js`, en de
andere woordenboeken zijn er de vertaling van. Bewerk ze in dezelfde wijziging;
een sleutel die maar in één bestand landt is een bug, geen halve klus.

- **De talentabel in `src/i18n/index.js` is de enige bron.** Daar staat per taal
  zijn prefix, zijn `Intl`-tag, zijn naam in de eigen taal en zijn woordenboek.
  Een taal toevoegen is een regel in die tabel plus een pad per pagina in
  `router.ts`; zet nooit een taalcode los in een `===` of een objectsleutel,
  want dat is precies wat een vierde taal stil Nederlands laat worden.
- **Het Fries is vertaald maar nog niet nagekeken.** De vertaling komt van
  taalmodellen, niet van een vertaler. Wat een Friestalige revisor moet
  nakijken staat in `corpus/demo/i18n/REVIEW-fy.md`: de plekken waar de
  vertalers zelf zeiden dat ze het niet zeker wisten, met per geval wat er vast
  staat en wat niet. Vul die lijst aan wanneer je op zo'n plek stuit, in plaats
  van de twijfel in een commit-bericht te laten zitten. Het Frans is op
  dezelfde manier vertaald en heeft zijn eigen lijst,
  `corpus/demo/i18n/REVIEW-fr.md`.
  `MAX_IDENTICAL_SHARE` in `i18n.test.ts` bewaakt dat het aandeel sleutels dat
  nog letterlijk het Nederlands is daalt en niet stijgt; dat getal gaat met de
  hand omlaag, met de reden in de commit.
- **Een Fries woord houdt zijn diakriet, ook vooraan een zin.** `Ôfwiisd`, niet
  `Ofwiisd`. Zo'n fout haalt élke andere controle, want de tekst verschilt nog
  steeds van het Nederlands, en hij is toch fout. Alle vier de vertalers
  maakten hem. `frisian.test.ts` vangt hem nu; breid de stammenlijst daar uit
  als er een woord bijkomt.
- **Paden bevatten geen teken dat gecodeerd moet worden.** Slugs worden vertaald
  (`/en/ruleworks`, `/fy/senarios`), maar een apostrof wordt `%27` en dat is het
  adres dat tijdens een presentatie op het scherm komt. Het Nederlands doet het
  al zo: het tabblad heet "Scenario's" en het pad is `/scenarios`.
  `router.test.ts` weigert een pad met zo'n teken.
- **Gherkin-stappen zijn de uitzondering op "een taal is een tabelregel".** De
  sjablonen in `gherkinNl.ts` zijn geschreven zinnen, geen tabelwaarde. Een taal
  zonder sjablonen toont de canonieke Engelse stap, mét Engelse sleutelwoorden:
  `Functionaliteit` boven een Engelse stap zou een taal suggereren die er niet
  is.

- **Elke zichtbare tekst gaat door `t()`.** Geen `locale === 'en' ? … : …` in
  een component: dat haalt de tekst buiten bereik van elke controle, en het is
  precies hoe de landingspagina zijn strings over drie plekken verspreid kreeg.
  `scripts/check-i18n.mjs` weigert zo'n vertakking, tenzij er een
  `i18n-ok:`-commentaar boven staat dat uitlegt waarom (het enige geldige geval
  nu: terugvallen op corpusinhoud die nog geen vertaling heeft).
- **Na het wijzigen van een Nederlandse tekst: hervertaal en draai
  `node scripts/i18n-bless.mjs`.** `en.sources.js` houdt per sleutel de
  vingerafdruk bij van het Nederlands waaruit vertaald is, zodat een vertaling
  die is blijven staan terwijl het origineel veranderde, opvalt. Zonder die
  stap faalt `i18n.test.ts`, mét de sleutelnamen en het commando erbij.
- **Adressen**: Nederlandse paden blijven zoals ze zijn, Engels staat onder
  `/en/` met vertaalde slugs (`/regelwerken` ↔ `/en/ruleworks`). De tabel staat in
  `src/router.ts`; een pagina spreek je aan op naam (`localeRouteName`), nooit
  op een letterlijk pad, anders belandt een Engelse bezoeker op een Nederlands
  tabblad.
- **Wetteksten worden niet vertaald.** `article.text` is de geldende wettekst;
  een vertaling daarvan heeft geen rechtskracht en is de wet niet. Die blijft
  Nederlands, in elke taal, met `lang="nl"` op het paneel eromheen. Dat is geen
  opmaakdetail, want een schermlezer kiest daarop zijn stem. In elke andere taal
  dan het Nederlands staat er een banner boven (`wet.dutch_only.*`) die uitlegt
  waaróm, met een link naar de bekendgemaakte tekst op wetten.overheid.nl. Dat
  die uitleg er staat is het punt: een onvertaalde tekst zonder verklaring leest
  als werk dat niet af is, en dit is juist een keuze.

  Die banner zegt dat de wetten in deze demo in het Nederlands zijn
  bekendgemaakt, en niet dat een Nederlandse wet alleen in het Nederlands
  bestaat. Dat laatste stond er eerst en is onwaar: Fries is op grond van de Wet
  gebruik Friese taal een officiële taal in Fryslân, en er zijn regelingen met
  een authentieke Friese tekst. Die staan alleen niet in dit corpus. Zeg wat van
  déze teksten waar is.
- **Eigennamen blijven staan.** `Belastingdienst` is de naam van een orgaan,
  geen omschrijving; wie op "Tax Administration" zoekt vindt niets. Een
  Engelse toelichting tussen haakjes mag, vertalen niet.
- **Opmaak loopt via `intlLocale()` in `src/data/format.ts`**, nooit via een
  hardgecodeerde taalcode. Een `Intl`-formatter legt zijn taal vast op het
  moment dat je hem maakt, dus eentje op moduleniveau blijft na een taalwissel
  in de oude taal formatteren.
- **Engels is `en-GB`, niet `en-US`.** Dat geeft "22 September 2026" en een
  24-uurs klok, zoals een Nederlands overheidsscherm een datum en een tijd
  noteert, en het houdt de leesvolgorde van het Nederlandse origineel aan.
  `en-US` zou er "September 22, 2026" en "12:00 AM" van maken. De
  `docs-writing`-skill vraagt Amerikaans Engels voor *proza*; datumvolgorde is
  een andere vraag en dit is het antwoord daarop. Het bedrag blijft in beide
  talen in euro's; alleen de scheidingstekens en de plaats van het symbool
  verschillen.

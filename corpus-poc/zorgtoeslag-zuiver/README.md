# Experiment: de zorgtoeslag in de woorden van de wet

Geen geldend corpus. Een nieuwe verrijking van de Wet op de zorgtoeslag (2025) en de wetten
waar zij op steunt, op schema v0.9.0, naast het bestaande regelwerk. De vraag: kan een
regelwerk zonder burgerservicenummer?

Elke bepaling vraagt naar iemand met een woord in plaats van een nummer: `persoon`,
`belanghebbende` (Awir), `belastingplichtige` (AWR, Wet IB 2001) of `betrokkene` (artikel 21
AWR). Het burgerservicenummer is een kolom in de gegevenstabel, en geen bepaling leest die.
Waar een artikel niemand noemt, zoals artikel 8 Awir, is `persoon` onze keuze.

## Bronnen

De tekst van de Awir, de AWR, de Wet IB 2001, de Wet minimumloon en minimumvakantiebijslag en
de Zorgverzekeringswet is op 22 december 2026 met de harvester opgehaald, in de versie van
1 januari 2025. De Wet algemene bepalingen burgerservicenummer komt uit dezelfde bron, in de
versie die sinds 28 juli 2018 geldt. De tekst van de Wet op de zorgtoeslag komt uit het bestaande corpus. De
scenario's gebruiken ook `regeling_standaardpremie` daaruit.

Twee gegevens komen uit de Staatscourant en staan per persoon in het scenario, omdat een
gegevenstabel een sleutel nodig heeft:

- **het minimumloon per maand op 1 januari 2025, € 2.191,80** (Staatscourant 2024, 33625). Een
  verwijzing leest een ander artikel altijd op de rekendatum, terwijl de wet het bedrag van
  januari vraagt. Bij een berekening na 1 juli zou stil het verkeerde bedrag tellen. Het
  drempelinkomen verwijst daarom niet naar de Wet minimumloon en minimumvakantiebijslag.
  Artikel 8 en 14 daarvan zijn wel vertaald;
- **de woonlandfactor, voor België 0,7981** (Staatscourant 2024, 35698). De wet stelt dit getal
  per land vast, maar een tabel per land kan een open term niet invullen. Een eigen regelwerk
  eist een BWB-nummer, en dat van de wijzigingsregeling is niet gevonden.

## Waar het burgerservicenummer wel hoort

In de Wet algemene bepalingen burgerservicenummer, die hier als eigen regelwerk staat. Een
overheidsorgaan mag het nummer gebruiken (artikel 10). Wisselen gebruikers gegevens over een
persoon uit met een persoonsnummer, dan moeten zij het burgerservicenummer vermelden, tenzij een
uitzondering geldt (artikel 11). Wie het gebruikt, gaat na of het bij de persoon hoort
(artikel 12).

Die wet geldt naast de zorgtoeslag en op eigen kracht: de Wet op de zorgtoeslag verwijst er niet
naar, en het model dus ook niet. Zij verklaart waarom de uitvoering gegevens met een
burgerservicenummer opvraagt. Of iemand recht heeft, hangt niet van het nummer af. Ook hier is de
persoon de ingang en het nummer een gegeven van die persoon, dat mag ontbreken.

## Wat de officiële tekst veranderde

- **Drempelinkomen**: € 28.405,73. Het bestaande regelwerk rekent met € 28.200,96.
- **Partner**: volgt uit artikel 5a AWR, aangevuld door artikel 3 Awir. Het bestaande corpus
  heeft een oudere tekst van artikel 3 Awir.
- **Wijziging in de loop van de maand**: telt vanaf de eerste dag van de volgende maand
  (artikel 5 Awir). Ook daarvan heeft het bestaande corpus een oudere tekst.
- **Rendementsgrondslag**: artikel 5.3 Wet IB 2001. Het bestaande corpus heeft een parafrase
  onder artikel 5.2.

## Leeskeuzes voor een jurist

- **Artikel 3, eerste lid, Wet op de zorgtoeslag**: de eigen grens geldt hier ook voor wie het
  hele jaar een partner heeft. De tekst kan ook betekenen dat de gezamenlijke grens de eigen
  grens dan vervangt. Alleen de eigen grens van degene over wie de vraag gaat, wordt getoetst.
  Heeft alleen Sam te veel vermogen, dan heeft Noor aanspraak en Sam niet, terwijl artikel 2
  partners samen één aanspraak geeft.
- **Artikel 4a, derde en vierde lid**: voor een paar tellen we ieders eigen standaardpremie op.
  De tekst zegt "tweemaal de standaardpremie", met de premie van het eerste lid "in acht genomen".
  Voor een partner die geen verzekerde is, geldt hier het eigen woonland. Het kan ook het
  woonland van de verdragsgerechtigde zijn.
- **Artikel 5, derde lid**: een berekeningsjaar telt mee als een deel ervan in de periode ligt.
- **Artikel 1, eerste lid, onderdeel c**: wie een bijdrage verschuldigd is, blijft hier
  verzekerde zolang die bijdrage verschuldigd is. De tekst noemt geen einde.
- **Artikel 3, derde en vierde lid, Awir**: een nieuwe partner op grond van het tweede lid gaat
  hier voor een eerdere partner op grond van het derde lid. De tekst regelt die volgorde niet.
- **Artikel 3, achtste lid, Awir**: wie alleen door onderdeel e partner was en in de opvang
  woont, is ook op grond van het derde lid geen partner meer.

## Wat het gegeven zelf al moet beantwoorden

- **Peildatum**: het vermogen aan het begin van het berekeningsjaar, en de overige gegevens
  zoals ze op grond van artikel 5 Awir tellen. Alleen een gewijzigde partner rekent het model
  zelf om.
- **Oudste verbintenis** (artikel 5a, vijfde lid, AWR): het model vergelijkt een huwelijk met een
  geregistreerd partnerschap. Welk van meer huwelijken of samenlevingscontracten het oudste is,
  en dat een contract met meer personen niet telt, zit in het gegeven.
- **Vermogen** (artikel 5.3 Wet IB 2001): wat meetelt als bezitting of schuld.
- **Aanverwant** (artikel 3, negende lid, Awir): telt alleen na een gezamenlijk verzoek.

## Niet vertaald

- Zorgtoeslagwet: artikel 1, eerste lid, onderdelen b, d, e en h, en tweede lid; artikel 2,
  zevende lid; de herhaling van het verslag in artikel 6; de Awir-regels waarvan artikel 3,
  eerste lid, en artikel 5, tweede tot en met vierde lid, afwijken.
- Awir artikel 8, derde tot en met zevende lid. **Dit kan een onjuist bedrag geven**: bij
  overlijden zonder partner of medebewoner wordt het inkomen altijd herleid naar een jaar (vijfde
  lid). De andere leden werken op verzoek: na het einde van een partnerschap of medebewonerschap,
  van erfgenamen, en bij kwijtgescholden schulden.
- Awir artikel 3, zevende lid (aanverwantschap bij ongehuwden), en artikel 7, behalve het
  vijfde lid.
- Awir artikel 3, vijfde lid, sluit iemand uit nadat de partner is bepaald. Een eventuele
  volgende kandidaat uit het tweede lid komt dan niet meer in beeld.
- AWR artikel 5a, tweede lid: de Awir verwijst er niet naar.
- Ministeriële regels bij Awir artikel 3, tweede lid, onderdeel e, en zesde lid, en bij AWR
  artikel 5a, derde, zesde en zevende lid.
- Wet minimumloon: van artikel 8 alleen het maandbedrag, en van artikel 14 alleen dat er een
  herzien bedrag wordt vastgesteld. De rekenregels en de route via een algemene maatregel van
  bestuur ontbreken.
- Van Awir artikel 2, AWR artikel 2 en 21, en Zorgverzekeringswet artikel 1, 2, 24, 68b en 69
  zijn alleen de onderdelen vertaald waar de zorgtoeslag op steunt. Ook artikel 69, vijftiende
  en zestiende lid (overgangsgroepen van verdragsgerechtigden), ontbreekt.
- Wet algemene bepalingen burgerservicenummer: alleen artikel 1, onderdelen c en d, en artikel 10,
  11 en 12.

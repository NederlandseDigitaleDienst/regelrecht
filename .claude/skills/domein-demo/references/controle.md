# De controle (fase 6)

De omgeving opent de eerste keer op het tabblad Controle (`/controle`); pas als de controle is
afgerond, opent zij op de presentatie. De lijst wordt afgeleid uit de geladen regelwerken
(`src/lib/controle.js`): er is niets met de hand opgesomd, dus een nieuwe binding is vanzelf een
nieuw punt.

## De zes stappen

| Stap | Wat er staat | Wat de app zelf aanwijst |
|---|---|---|
| 1. Bronnen | Elk regelwerk: soort, versiedatum, aantal artikelen, link naar de bron | Geen link naar de bron |
| 2. Verwijzingen in de tekst | Per verwijzing: links de zin uit de wet, rechts het artikel waarnaar die verwijst, en of het model er iets uit leest | Het regelwerk is niet geladen; het artikel staat er niet in; het model leest er niets uit |
| 3. Bindingen in het model | Per invoer: welk artikel leest, welke uitkomst, van welk artikel | Het regelwerk is niet geladen; geen artikel levert die uitkomst |
| 4. Open termen | Per term: wie hem invult (regeling of beleid) en wie per geval beslist | Niemand vult in en niemand beslist; een invulling wijst naar een term die niet bestaat |
| 5. Besluiten en hooks | Per besluit: welke artikelen aanhaken en wat ze leveren | Een besluit waar niets op aanhaakt |
| 6. Scenario's | Per bestand: aantal, geslaagd, mislukt, met de naam van wat mislukte | Mislukte scenario's |

Bovenaan kies je het bereik: alleen wat van de regeling zelf uitgaat, of het hele stelsel. Begin
met de regeling.

Oudere regelwerken in het corpus hebben geen links in de tekst. Daar herkent de app verwijzingen
aan de woorden ("artikel 1, onder f, van de Zorgverzekeringswet", "van die wet"); bij zo'n punt
staat "uit de tekst herkend". Dat is herkennen, geen zekerheid: een enkele keer is het doel
verkeerd geraden. Lees de zin.

## Wat een punt kan betekenen

- **Een verwijzing naar een regelwerk dat niet geladen is.** Hoort het bij het stelsel? Zo ja:
  ophalen (fase 2) en `ververs`. Zo nee: in `dossier/stelsel.md` onder "verwijzingen naar buiten",
  met de reden.
- **Het regelwerk is geladen, het artikel niet.** Het regelwerk is gefilterd opgehaald, of de
  versie is een andere. Haal het artikel erbij of leg uit waarom het niet nodig is.
- **De tekst verwijst, het model leest niets.** Vaak terecht (een definitie die al in een
  uitkomst zit, een verwijzing buiten de beslissing), soms een gemiste binding: dan moet het
  model het artikel lezen in plaats van de waarde zelf vragen. Dat is een fout in het model.
- **Het model leest uit een ander artikel dan de tekst noemt.** Kijk of de uitkomst inhoudelijk
  dezelfde is (de tekst noemt de definitie, het model leest de toepassing ervan).
- **Een binding die naar niets wijst.** Altijd een fout in het model.
- **Een open term zonder invuller en zonder beslisser.** De engine loopt hier vast.
- **Een besluit zonder hook.** De Algemene wet bestuursrecht ontbreekt, of het artikel is ten
  onrechte als besluit aangemerkt.

## De rollen

**Jij loopt eerst alles na**, zonder iets te markeren: lees elk aangewezen punt, zoek uit wat er
aan de hand is, los op wat op te lossen is en schrijf de rest in `dossier/bevindingen.md`. Zo
begint de gebruiker met een lijst waar de fouten al uit zijn en bij elk aangewezen punt een
verklaring ligt.

**De gebruiker oordeelt.** Per punt: klopt, klopt niet, of vraag, met een notitie. Loop de
stappen samen door; zeg per stap wat je vond en waar het op een keuze aankomt. "Alles zonder
signaal klopt" is voor de gebruiker, na het lezen, niet voor jou.

De oordelen staan in `dossier/validatie.json` (de ontwikkelserver schrijft het bestand; in een
gebouwde app staat het in de browser):

```json
{ "regeling": "…", "afgerond": "2026-12-17T10:00:00Z",
  "punten": [{ "id": "verw:wet#2:…", "stap": "verwijzingen", "oordeel": "klopt-niet",
               "notitie": "…", "beschrijving": "Wzt artikel 1 verwijst naar Zvw artikel 68b: …", "signaal": "…" }] }
```

## Verwerken

Lees `dossier/validatie.json` en maak van elk punt met `klopt-niet` of `vraag` een regel in
`dossier/bevindingen.md`, met één label (repo-skill `regelrecht-stelselanalyse`,
`references/classification.md`):

| Label | Wat je doet |
|---|---|
| Fout in het model | Herstellen in de YAML (fase 4), scenario erbij, `ververs`, het punt opnieuw laten zien |
| Fout in de wet | Opschrijven met het citaat en wat het gevolg is; niet zelf repareren |
| Beperking van de engine | Markering in het model, en melden |
| Open norm die open blijft | Niets: zo is het bedoeld; wel in de presentatie bij de keuzes |
| Vraag aan de uitvoerder | Op de lijst voor de sessie |

Na een herstel verandert het punt in de lijst (een signaal verdwijnt, een binding komt erbij).
Het oude oordeel blijft in het bestand staan; zeg tegen de gebruiker welke punten opnieuw
bekeken moeten worden.

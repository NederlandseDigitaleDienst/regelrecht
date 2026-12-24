---
name: chronolexografie-paper
description: Summary of the two Chronolexografie papers as rules with literal quotes, so a design can be checked against them before it is built. The position paper (v2.0.0, 11 December 2025) and its sequel "Chronolexografie als staatsboekhouding" (v1.0.0, 10 December 2026). Use when designing or reviewing a cell, a chronicle (kroniek), a reduction or its playback logic (afspeellogica), a lexostatus, the sources a decision cites, an order across chronicles (repertorium), how RegelHet stores records or commits them, or an exchange between cells such as a copy (afschrift) or a receipt; and when someone asks "what does the paper say about this?" or "wat zegt de paper hierover?".
---

# The Chronolexografie papers

Two papers by Timen Olthof and Marc van Andel, from the Denktank Achterkant van
de Overheid:

- **PP**: the position paper,
  [Chronolexografie: adequaat digitaal vastleggen van de rechtstoestand](https://chronolexografie.nl/position-paper/),
  **v2.0.0 (11 December 2025)**, read on 9 December 2026. One section also
  draws on a second page of the same site,
  [Het Informatieverwerkingspatroon van Chronolexografie](https://chronolexografie.nl/informatieverwerkingspatroon/)
  (v0.2.0, 12 November 2025), and says so where it does. SB cites PP under
  another title, "Chronolexografie: het bijhouden van de rechtstoestand in de
  tijd", with DOI 10.5281/zenodo.25054925.
- **SB**: its sequel,
  [Chronolexografie als staatsboekhouding](https://doi.org/10.5281/zenodo.25056210),
  **v1.0.0 (10 December 2026)**, DOI 10.5281/zenodo.25056210, CC BY 4.0, read
  on 11 December 2026 and checked again against the PDF on 13 December 2026. It
  calls itself "het vervolg op ons position paper" and gives "een conceptueel
  ontwerp gericht op toepassing in de praktijk" (§1.5, p. 5). It names
  RegelRecht as the building block for executing rules (§8.2, p. 39).

Both are published work. They are frozen in the sense of "Published papers are
frozen" in `AGENTS.md`: nobody adjusts them to match the code. When regelrecht
goes further than a paper, or departs from it, that is recorded in an RFC or on
a docs page. When a new version of either appears, update this skill: the
version lines above, the quotes, the page numbers, and the date you read it.

PP cites by section name. SB cites by section number and the page of the PDF,
which is also the printed page: (§5.2, p. 21). Where SB settles something PP
left open, SB is the later word, but PP stays citable as what was written in
2025. SB drops PP's long terms: it writes cel, kroniek, reductie and synthese,
and never chronolexocel, chronolexokroniek, chronolexoreductie,
chronolexosynthese or chronolexosfeer.

Longer quotes, all research topics in full, SB's open questions and glossary,
and the excerpts from the second page are in `reference.md` next to this file.

## How to use this

1. Name the step you are designing in one sentence: who records what, in which
   chronicle, and who reads it later.
2. Run the checklist at the end. Each question points at a principle or at a
   reading regelrecht has settled.
3. Where the design needs something the papers do not cover, look under
   "What the papers leave open" and "Where regelrecht goes further or
   departs". If regelrecht has not decided it yet, check
   `docs/src/content/docs/concepts/chronolexography/open-questions.md` before
   you invent an answer.
4. Quote a paper literally, in Dutch, with the section, and for SB the page.
   Do not paraphrase a quote into something the paper does not say.

## Terms

The papers' terms, with the regelrecht name where it differs. The mapping for
PP terms is from RFC-022 §2 and the concept page
`docs/src/content/docs/concepts/chronolexography/index.md`. The SB rows are
this skill's reading of SB against the code on 13 December 2026; "none" means
regelrecht has no counterpart yet. SB's glossary (p. 40) is in `reference.md`.

| Paper | What it is in the paper | In regelrecht |
|---|---|---|
| chronolexogram | PP: an elementary, self-consistent element of recording, one act or decision in time. SB: a recording of an act; that it was made is settled | an entry in the chronicle: a submission, a decision or an executogram. `kind` holds the class as a field; SB's type of act is closest to the article (`basis`) with, for an executogram, the fact's name (`fact`). regelrecht records no lexograms, see the next row |
| lexogram | PP: a recording of a (possible, future) change in legislation. SB: the act of a party in the legislative process that changes a rule or its status, such as tabling, passing or publishing a bill (§3.4, p. 13; §6.1, p. 29) | none. A rulework version is not a lexogram but a wetstoestand (next row). RFC-022 (Draft) calls the corpus "the lexogram store", which follows PP |
| wetstoestand | SB: the law in force, derived from the lexograms in the order of a repertorium (§6.1, fig. 24, p. 30) | a rulework version with its `valid_from`; the lexograms it follows from are not recorded |
| decretogram | a recording of a concrete decision or beschikking; SB: the recorder vouches for its content | a decision entry (`BESCHIKKING`; `UITSPRAAK` by analogy, since RFC-053 holds that a judgment is not a besluit) |
| observogram | SB only (new there, footnote 8, p. 14): an observation; the recorder vouches "dat er iets is", such as a received aangifte or payment | no class of its own. A submission (`AANVRAAG`, `BEZWAAR`, `BEROEP`) records a receipt; `EXECUTOGRAM` covers the receipt of a copy (RFC-053) |
| executogram | PP: a recording of actual delivery or settlement. SB: "de nakoming", such as a payment processed on an assessment | `EXECUTOGRAM`: any fact an article below schema v0.10.0 declares under `requires` (RFC-051), including receipts that SB would call observograms; from v0.10.0 every fact is an act of a declared kind (RFC-062) |
| vastleggingstijd | SB: the moment a recording was written in the chronicle, the chronicle's one axis; a time, not only a day (fig. 9, p. 14) | `recorded_at`, which the chronicle sets when it appends; `recorded_on` is a day beside it |
| volgnummer | SB: the place of a recording in the order of its chronicle | `sequence`, which the chronicle sets when it appends; the `id` is a UUID v7 |
| cel | PP (chronolexocel): the domain where chronolexograms are made, kept and processed. SB: a tool, what is used to keep chronicles and reduce them ("Zoals alle techniek doet een cel strikt genomen zelf niets", §5.2, p. 21). It belongs to the castellum and is not the organization (P28) | `Cell` in `packages/cel`; a directory with `cel.yaml`. Its name also stands for the actor that keeps it (`recording_actor`), as in PP |
| kroniek | PP (chronolexokroniek): a function of the cell that keeps chronolexograms on its own time axis. SB: an ordered series of recordings of the one who keeps it; what belongs to someone (§5.1, p. 20) | chronicle; a `Cell` holds one |
| scriptorium | SB: the workplace from which a human writes and signs, acting as a combination of human, role and party (§5.3, p. 21) | none; an entry names only its cell (`recording_actor`) |
| castellum | SB: the one point where an organization can be addressed from outside; its cells and scriptoria belong to it (§5.3, p. 21; fig. 16, p. 22) | closest is the actor that keeps one or more cells (RFC-022 §2); no term of its own |
| bijhoudingsmodel | SB: the form of what is recorded; a type of act is a name with its properties. It follows from the law: "Het bijhoudingsmodel volgt zo uit lexogrammen." (§8.2, p. 39) Where the law describes general acts, as the Awb does for applications and decisions, the same acts recur in every domain (§8.3, p. 39) | what an article declares a record holds: its parameters, `produces`, `requires`. That the form of a record comes from the law agrees with SB |
| reductie | PP (chronolexoreductie): reuse of facts later, inside the cell, into a lexostatus. SB: a mechanical derivation within one chronicle, or over several in the order of a repertorium (p. 40) | a rulework with `regulatory_layer: REDUCTIE` (RFC-048) |
| afspeellogica | SB: what describes how a question is answered by reduction: which types count, how they combine, which time counts, its parameters | a reduction, by `$id` and version |
| gebruiksmodel | SB: the form of what a reduction yields | the outputs of a reduction |
| tijdlijn | SB: a usage model with the state through time | none as such |
| lexostatus | the legal state from the requested perspective, on the facts known in that cell | a named answer of a cell, listed under `answers` in `cel.yaml` |
| synthese | PP (chronolexosynthese): combining several lexostatussen from several cells. SB: combining sources and judging which prevails | what the asking article of law or policy does with the answers (RFC-048 §4) |
| repertorium | SB: a separately kept order over several chronicles, itself recorded in a chronicle | none |
| chronolexosfeer | PP only: the set of cells | `sphere`, the cells a cell knows (RFC-061) |
| staatsboekhouding | SB: a shared, recognizable practice for what parties in the rule of law must keep | none |

Neither paper has a term for `competent_authority`. RFC-022 §2 keeps it and the
security context as separate axes beside the cell. SB comes closer to the
second than PP did: the keeper can guarantee with a cell that a recording
"ondertekend is" (§5.2, p. 21), and identity and access are building blocks of
their own (§8.2, p. 38).

## Principles

Each rule quotes a paper. P1 to P13 come from PP; where SB confirms, refines or
departs, the paragraph under the rule says so. P14 and up are new in SB.

**P1. One act, one recording.**
"Elke vastlegging gebeurt dus in exact één chronolexogram."
(PP, *Het chronolexogram*)
SB confirms: "Eén vastlegging legt één handeling van de vastlegger vast, met
alles wat in die handeling samen gebeurt." (§3.2 *Eenheid van vastlegging*,
p. 12) The act is that of one recorder. One event in the world gives each
recorder a recording of its own (P32).

**P2. A recording says who established what, and when.** It is true from the
perspective of the process that made it, and it does not state the world as it
is.
"Geproduceerde feiten zijn dus niet van de vorm “Lotje woont met ingang van 2
april op adres Lindelaan 5” maar van de vorm “Op 3 april heeft de
gemeente-ambtenaar vastgesteld dat diezelfde dag door Lotje aangifte is gedaan
van het feit dat zij per 2 april is verhuisd naar Lindelaan 5”."
(PP, *Het chronolexogram*)
SB confirms with the same example: "de gemeente legt de aangifte vast die zij
ontving, niet de verhuizing zelf." (§3.2, p. 12) It adds that a recording is
the act of its recorder, not an event in the world.

**P3. Record the act, not the resulting state.**
"In plaats van het vastleggen van resulterende toestanden (na reductie),
registreert chronolexografie de conclusies die in bedrijfsprocessen worden
getrokken." (PP, *Waarom Chronolexografie*, Precieze vastlegging van
ontstaanscontext)
SB: "In plaats van hoe het ervoor staat, houdt chronolexografie daartoe de
handelingen bij waarmee die rechtstoestand is ontstaan." (§3.1 *Bijhouden en
afleiden*, p. 11)

**P4. Atomic only within one recording.** What must succeed or fail together
is one recording.
"Wat tegelijkertijd ontstaat wordt samen vastgelegd als één chronolexogram.
Dit voorkomt multirealiteit binnen één registratieproces."
(PP, *Waarom Chronolexografie*, Transactionele consistentie)
Neither paper offers a transaction across recordings or cells. PP lets one
recording update several chronicles of its own cell: "Binnen deze cel worden
dan de juiste betreffende kronieken bijgewerkt." (PP, *Totaaloverzicht van de
informatieflow*) SB is narrower: "Wat in één handeling samen gebeurt, staat in
één kroniek." (§5.1 *De kroniek*, p. 20)

**P5. A recording belongs to exactly one chronicle, and a chronicle to
someone.**
"Elk chronolexogram wordt in een specifiek domein gecreëerd (tot feit gemaakt)
en daar ook opgeslagen." (PP, *Cel & Kroniek*)
SB: "Een kroniek die van niemand is, bestaat niet." Several people may write in
one chronicle only on behalf of its keeper: "Schrijven meerdere mensen in
dezelfde kroniek, dan handelen zij namens wie haar bijhoudt, of is de kroniek
aan hen doorgegeven." (§5.1, p. 20) PP's domain is the cell; in SB the
chronicle is what belongs to someone, and the cell is a tool (P28).

**P6. No processing outside the cell.**
"Op geen enkele wijze is bewerking hiervan buiten de cel mogelijk."
(PP, *Cel & Kroniek*)
SB does not repeat this sentence. It keeps the reduction in the keeper's cell
(P19) but lets the asker write the playback logic it runs.

**P7. Each actor keeps its own facts, in a chronicle of its own.**
"Elke actor houdt eigen feiten bij in een eigen cel, wat zorgt voor unieke,
canonieke en contextuele vastlegging."
(PP, *Waarom Chronolexografie*, Onafhankelijke registratie door actoren)
Where PP says cel, SB says kroniek (P28). SB rejects a chronicle that everyone
writes in: "Een kroniek waarin alle partijen samen schrijven, lijkt wellicht
eenvoudiger. Maar zo’n kroniek is van wie haar beheert; niemand anders kan dan
nog zelfstandig schrijven." (§5.7 *Repertorium*, p. 27) It rejects a shared
ledger for the same reason: "In de rechtsstaat gaat het echter niet om
transacties, maar om handelingen: ieder legt vast wat hij zelf deed en staat
daarvoor in." and "Chronolexografie geeft daarom ieder een eigen kroniek."
(§7.6 *Gedistribueerde grootboeken*, p. 37)

**P8. No order across chronicles.** A cell may keep several chronicles, each
with its own time axis.
"Een chronolexocel kan één of meerdere chronolexokronieken beheren" and
"chronolexogrammen binnen een chronolexokroniek kennen een gedefinieerde
ordening, maar die ordening bestaat niet over kronieken heen."
(PP, *Cel & Kroniek*)
SB: "Tussen kronieken bestaat normaal geen gemeenschappelijke volgorde."
(§5.7, p. 26) Where one is needed, someone keeps it (P22). A decision that
refers to an aangifte in another chronicle still comes after it, "ook als de
twee kronieken geen gemeenschappelijke klok hebben" (§5.1, p. 20): the
reference orders the two, not a clock.

**P9. Reduction always happens in the cell that holds the recordings.**
"Reductie vindt altijd plaats ín de cel waar de betreffende chronolexogrammen
zijn vastgelegd, op verzoek van een businessproces dat hiervoor een verzoek
indient bij de betreffende cel." (PP, *Reductie & Lexostatus*)
SB adds that reduction needs a guaranteed order: "reductie is dus alleen
mogelijk als die volgorde gegarandeerd is, zoals binnen een kroniek." (§3.7
*Reductie en synthese*, p. 16) A repertorium gives such an order: "Langs die
volgorde kan ook een afleiding over meerdere kronieken heen een mechanische
reductie zijn." (§5.7, p. 26) SB's glossary defines reduction as "mechanische
afleiding binnen één kroniek, of over meerdere in de volgorde van een
repertorium" (p. 40). Where a reduction over chronicles of several parties
runs, SB does not say.

**P10. A question to a cell gives a lexostatus.** The answer reflects only
what that cell knows, from the perspective that was asked for.
"De cel zoekt (filtert) vervolgens uit alle vastgelegde chronolexogrammen de
relevante op en combineert deze via een afleidingsproces tot een lexostatus
[...], oftewel de rechtstoestand zoals gezien vanuit een bepaald (namelijk:
het gevraagde) perspectief, op basis van de in die cel bekende feiten."
(PP, *Reductie & Lexostatus*)
SB makes it reproducible: "dezelfde versie van de afspeellogica met dezelfde
parameters, tot en met hetzelfde volgnummer, altijd dezelfde lexostatus,
ongeacht wie het vraagt." (§5.5 *Gebruiksmodel*, p. 23)

**P11. Synthesis is done by the one who asks.** A cell's answer (its
lexostatus) holds only its own facts; the asking process combines answers from
several cells.
"Waar reductie maximaal de reductie binnen één cel kan bieden, is er vaak meer
analyse nodig." (PP, *Chronolexosfeer & Synthese*) and "Synthese gebeurt bij de
afnemer, niet bij de bron, wat de autonomie van registrerende partijen
waarborgt." (PP, *Waarom Chronolexografie*, Onafhankelijke registratie door
actoren)
SB: "Synthese gebeurt bij wie combineert, niet in de kroniek. Het oordeel is
een handeling van degene die combineert." (§3.7, p. 16) It holds even when
written out in rules and run automatically.

**P12. Ask the source; a copy is a recording of its own.**
"Er ontstaat geen datadubbeling omdat altijd de bron wordt geraadpleegd."
(PP, *Waarom Chronolexografie*, Onafhankelijke registratie door actoren)
SB allows taking a datum over and says what that is: "Wie een
gegeven overneemt in een eigen administratie, legt daarmee een nieuw gegeven
vast: vanuit zijn perspectief is het zijn eigen vastlegging." Its complaint
about copies today: "Meestal is niet vastgelegd wanneer en uit welke versie is
overgenomen." (§2.4 *Kopieën zonder status*, p. 9)

**P13. Recordings are never overwritten.** A correction is a new recording.
"Feiten worden nooit verwijderd, ook niet bij correcties."
(PP, *Waarom Chronolexografie*, Historische integriteit en betrouwbaarheid)
SB: "er wordt nooit iets overschreven; alle eerdere vastleggingen blijven
bestaan." (§3.3 *Corrigeren*, p. 12-13) It allows one exception PP did not: the
law or a court may order a recording removed. It prefers functional removal:
"Meestal is functioneel verwijderen wenselijker dan vernietigen: de vastlegging
blijft bestaan, maar telt bij het afleiden niet meer mee." (§3.3, footnote 6,
p. 13)

**P14. One time axis: the moment of recording.** Every other date is content,
and the question decides which one counts.
"Eén daarvan is de kernas van de kroniek: het moment waarop de vastlegging in
de kroniek werd geschreven." and "Alle andere momenten, zoals “geldig vanaf”
of een geboortedatum, zijn inhoud; welk moment relevant is bij gebruik, hangt
af van de gebruikscontext en de vraag die daar beantwoord moet worden."
(§3.5 *Eén tijd*, p. 14) "Een speciale tweede vaste as kent zij niet." (§7.5
*Bitemporaliteit*, p. 36) The order is the sequence number: "Een vraag naar een
moment wordt vertaald naar het laatste volgnummer tot dat moment." (§3.5,
p. 15) The recording time is a time of day, not only a date: figure 9 shows
"vastgelegd 3-4-2026 10:42" (p. 14).

**P15. A correction is for a slip; a changed world is a new act.**
"Een verschrijving wordt gecorrigeerd met een nieuwe vastlegging die naar de
eerdere verwijst en zegt dat die verkeerd was, eventueel met nieuwe inhoud
erbij." and "Klopte de vastlegging, maar bleek de wereld anders, dan is dat
geen correctie. Er komt dan simpelweg een nieuwe vastlegging bij." (§3.3,
p. 12)

**P16. Record an observation apart from the decision on it.**
"De gemeente die een aangifte van adreswijziging ontvangt, legt vast dat die
binnenkwam, niet dat zij klopt." and "Wie een afgeleide stand wil combineren
met iets wat hij waarneemt, kan die waarneming eerst afzonderlijk vastleggen en
pas daarna het besluit op basis van de combinatie." (§3.4 *Waarnemen en
besluiten*, p. 13) Because the receipt does not judge the content, a request
may name what does not exist yet: "Omdat de ontvangst los van het besluit wordt
vastgelegd, kan iemand ook een verzoek doen met elementen die nog niet bestaan"
(§3.4, p. 13). Several decisions may follow one receipt: "Op één aangifte
kunnen meerdere besluiten volgen, zoals het toekennen van een
burgerservicenummer en de inschrijving." (§6.2, p. 31) Which comes first
depends on the direction: "Komt er geld binnen, dan wordt eerst waargenomen en
daarna verwerkt. Gaat er geld uit, zoals bij een teruggaaf, dan wordt eerst
besloten en daarna betaald." (§6.3, p. 33)
The classes (observogram, decretogram, lexogram, executogram) help the
conversation but "Die klassen zijn geen essentieel kenmerk van deze typen
vastlegging". (§3.4, p. 14) The glossary calls them labels "als etiket
achteraf" (p. 40). What identifies a recording is its type of act (P24).

**P17. Recording is the act of a human, in a role, for a party.**
"“Het systeem heeft uw adres gewijzigd” is een fictie: er is altijd aanwijsbaar
wie dat heeft gedaan en op grond waarvan." (§4.2 *Techniek is gereedschap*,
p. 19) "Voor elke handeling moet hoe dan ook expliciet zijn welke mens in welke
rol en namens wie haar uitvoert." (§5.3 *Scriptorium en castellum*, p. 21) "Ook
bij geautomatiseerde verwerking moet uit de handtekening een bevoegd mens
blijken." (§8.2 *Technische implementatie*, p. 38)
Mass processing does not change that: "Verstuurt een organisatie in één
verwerking honderdduizend aanslagen, dan zijn dat, zo bezien, honderdduizend
handelingen van wie die verwerking in gang zette en ervoor instaat." (§4.2,
p. 19) Saying that "the system" keeps records hides who acts: "Zeggen dat “het
systeem” bijhoudt, is een antropomorfisering die verbergt wie er handelt."
(§4.2, p. 19) Deriving, combining and deciding are human acts too, but "het
zijn zelf niet noodzakelijkerwijs vastleggingshandelingen" (§4.1, p. 18). SB
calls it "waarschijnlijk verstandig om contextscheiding per rol te regelen"
(§5.3, p. 21). Citizens keep chronicles as well: "De burger kan in zijn eigen
kroniek vastleggen dat het geld binnenkwam." (§3.8, p. 16)

**P18. The keeper divides the chronicles, not by person or law.**
"Kronieken worden niet ingedeeld naar de personen of zaken waarover ze gaan:
er is geen kroniek per persoon of per wet." and "Verder kiest wie bijhoudt zelf
hoe hij zijn kronieken indeelt." (§5.1, p. 20) The example: a municipality
keeps aangiften in a chronicle of their own, for their own retention and
access. What a dossier per person needs, SB provides with a repertorium (P22):
"Zodra over een persoon in meerdere kronieken iets is vastgelegd, is ook hier
een repertorium nodig dat daarvan de volgorde bijhoudt." (§6.2, p. 31)

**P19. The asker writes the playback logic; the keeper's cell runs it.**
"de afspeellogica wordt in het scriptorium van de gebruiker uit de regels
afgeleid en vervolgens in de cel van de bijhouder uitgevoerd, uiteraard alleen
als de aanvrager daar recht op heeft." (§5.5, p. 23) This is how SB answers PP's
research question on Consumer Driven Contracts, which footnote 10 explains:
the consumer of a service "legt [...] vast wat hij ervan verwacht en toetst de
aanbieder zijn dienst aan het geheel van die verwachtingen" (p. 23).
The writer publishes its types: "Wie schrijft, publiceert ook de
structuurinformatie van de typen handelingen die hij vastlegt, zodat deze
gebruikt kunnen worden om afspeellogica te ontwerpen." (§5.4
*Bijhoudingsmodel*, p. 22) and "Hij hoeft niet vooraf af te stemmen met
iedereen die zijn vastleggingen ooit wil gebruiken." (§5.5, p. 24) Both sides
come from the rules: "Als het goed is, volgen bijhoudingsmodel en afspeellogica
daarom ook passend bij elkaar uit de wet." (§5.4, p. 22) The playback logic is
itself "een regel uit de wet (of uitvoeringsbeleid)" (§5.5, p. 23).

**P20. A decision cites its sources up to a sequence number.**
A decision can state "op welke gegevens het is gebaseerd: welke
lexostatussen, uit welke kroniek, met welke afspeellogica in welke versie, met
welke parameters en tot en met welk volgnummer." (§5.6 *Bronvermelding bij
besluiten*, p. 24-25) Figure 20 (p. 25) adds the value used: its first row is
the "gegeven", "welk antwoord is gebruikt". The law in force and a repertorium
are sources with a position too: "De aanslag vermeldt bronnen: welke
wetstoestand, welke persoon en welke loonaangiften, elk tot en met een
volgnummer." (§6.3, p. 32) Figure 27 cites "repertorium wetgeving t/m 10" and
"repertorium burgerzaken Lindehoven t/m 5" (p. 33). So a later correction shows
which decisions used the wrong datum, and a revised decision shows its new
sources: "Wanneer het besluit dan ook herzien wordt, is te zien dat het op
nieuwe broninformatie gebaseerd is." (§5.6, p. 25)

**P21. Source citation instead of refusal in advance.**
"Chronolexografie kiest daarom in plaats van rigide controle op vastleggingen
vooraf voor bronvermelding als borging." and "Maar wie bevoegd is iets vast te
leggen, hoort daartoe zelf te kunnen besluiten." (§5.6, p. 26) And: "De
techniek en praktijk van bijhouding, die in feite gereedschap zijn, zo
inrichten dat vastleggen onmogelijk is, zou neerkomen op iemand die zichzelf
weigert iets te doen wat hij wel wil." (§5.6, p. 26) A rule is checked by
deriving, before by the one who decides and after by anyone. A contradiction
calls for a new decision: "herstellen, de regels wijzigen of de
tegenstrijdigheid bewust laten bestaan." (§5.6, p. 26) SB adds that
chronolexography can help warn in advance against a recording that would lead
to an unclear situation. SB names no ground on which a cell refuses a
recording, of content or of form; what a cell does safeguard is listed in P29.

**P22. An order across chronicles is kept by someone, as a repertorium.**
"Soms is echter toch één volgorde nodig over meerdere kronieken heen. De
oplossing hiervoor is eenvoudig: dan krijgt iemand de verantwoordelijkheid die
volgorde apart bij te houden." (§5.7, p. 26) Its keeper need not know the
content, records each entry in a chronicle of its own, and "bepaalt de volgorde
maar houdt niemand tegen" (p. 26). "Eén kroniek kan zo meerdere repertoria
bevatten, bijvoorbeeld één per inwoner." (p. 26) "In een repertorium ligt de
volgorde vast, niet de volledigheid". "Zonder repertorium bepaalt elke
gebruiker de volgorde zelf." (§5.7, p. 27) When a person moves, the new
municipality can take over the repertorium "met een momentopname en
verwijzingen naar wat nog elders ligt" (§6.2, p. 31).

**P23. A reduction is not a decision.**
"Een afleiding door middel van reductie is nog geen besluit, hoe precies de
afleiding ook is." (§3.7, p. 16) Whoever wants an outcome to have effect takes
a decision and records it as an act of their own.

**P24. A type of act has no optional properties, and its name is the
recorder's.**
"Optionele eigenschappen bestaan niet, want afwezigheid kan “niet van
toepassing”, “niet bekend” of “niet vastgelegd” betekenen." and "De naam
beschrijft de handeling vanuit wie haar vastlegt" (§5.4, p. 22), so
`AangifteAdreswijzigingOntvangen`, not `AangifteAdreswijzigingVerstuurd`. A new
type needs no conversion of the old: "Komt er een nieuw soort handeling bij,
dan wordt die gewoon vastgelegd; wat al was vastgelegd, blijft zoals het was."
(§3.6 *Flexibiliteit*, p. 15)

**P25. Filter at derivation, on the rights of the one who asks.** A recording
is not split to hide part of it.
"Wat hij te zien krijgt, wordt dan bepaald en gefilterd bij het afleiden, op
basis van de rechten van degene die de vraag stelt." (§3.2, p. 12)
P10 quotes SB saying the same question gives the same lexostatus "ongeacht wie
het vraagt" (p. 23). That sentence opens with "Maar indien er toegang is", so
access comes first; how filtering per asker and that sameness combine, SB does
not spell out.

**P26. Chronicles of two parties reconcile.** Each party records the same
event from its own side.
"Kronieken zijn dus op elkaar aan te sluiten, zoals een boekhouder zijn boeken
aansluit op het bankafschrift. Waar ze verschillen, valt dat op." (§3.8
*Aansluiten*, p. 16)

**P27. The law in force follows from its changes, as known at a moment.**
Each party to legislation records its own lexogram; where a canonical order
across them is needed, a repertorium keeps it.
"De tekst die op een dag geldt, volgt uit alle wijzigingen die tot dan zijn
bekendgemaakt." (§6.1 *De geldende wet volgt uit haar wijzigingen*, p. 29) The
lexograms are the acts of the legislative process, "WetswijzigingIngediend,
WetswijzigingAangenomen, WetswijzigingBekrachtigd en
WetswijzigingGepubliceerd, allemaal lexogrammen." (§6.1, p. 29) Figure 24
derives the wetstoestand from them in the order of a repertorium (p. 30). A
rulework version is such a wetstoestand, not a lexogram.
"Staat de datum van inwerkingtreding in de bekendmaking, dan is de
inwerkingtreding zelf geen handeling: er verstrijkt alleen tijd." (§6.1, p. 30)
The example, with W2 adding retroactive effect: "Welk tarief geldt voor 2026?
Gevraagd op 1 mei 2026 is het antwoord 36%, gevraagd op 1 oktober 2026 is het
38%." (§6.1, p. 30)

**P28. A chronicle belongs to someone; the cell is the tool that keeps it.**
"Wat je bijhoudt, is per definitie jouw kroniek: je bent verantwoordelijk voor
wat erin staat." (§5.1, p. 20) "Wat wordt gebruikt om kronieken te bewaren en
er reducties mee uit te voeren, noemen we een cel. Zoals alle techniek doet een
cel strikt genomen zelf niets." (§5.2 *De cel*, p. 21) The organization is the
castellum: "Het punt waarop een organisatie of menselijk samenwerkingsverband
naar buiten toe aanspreekbaar is, noemen we het castellum" and "De cel hoort
bij het castellum." (§5.3, p. 21) The human writes from a scriptorium, "als een
combinatie van mens, rol en partij" (§5.3, p. 21). PP put ownership in the cell
(P5, P7); SB puts it in the chronicle. "A cell is an organization" and "the
cell recorded it" read PP into SB.

**P29. With a cell the keeper safeguards three things.**
"Met een cel kan de bijhouder waarborgen dat er alleen wordt bijgeschreven, dat
elke vastlegging een volgnummer en een vastleggingstijd krijgt en dat zij
ondertekend is. Zo zijn een kroniek, een volgnummer en een onderdeel van een
vastlegging aan te wijzen." (§5.2, p. 21) Figure 17 repeats it: "Volgnummer,
vastleggingstijd en ondertekening krijgt elke vastlegging in de cel." (p. 23)
The number and the time come from the cell. Figure 17 also lists the
signature as "uit de cel", while the scriptorium is where a human "schrijft en
ondertekent" (§5.3, p. 21; glossary, p. 40); who holds the key, SB does not
say. Beside these the cell guards access ("Hier is de cel-inrichting dus een
hulpmiddel om de toegang tot gegevens te bewaken", §5.5, p. 23); SB gives it no
check on content.

**P30. A recording may refer to an earlier one, also in another's chronicle.**
"Elke vastlegging is van iemand. Een latere vastlegging kan verwijzen naar een
eerdere, of naar een onderdeel daarvan, ook in andermans kroniek." (§3.2,
p. 12) With a cell, a chronicle, a sequence number and a part of a recording
can be pointed at (P29); SB does not say what a reference must contain. Which
part it touches need not be in the reference:
"Welk onderdeel de vermelding raakt, hoeft niet in een verwijzing te staan: dat
bepaalt de afspeellogica bij het gebruik." (fig. 7, p. 12) In figure 13 "De
pijlen zijn verwijzingen naar een eerdere vastlegging in een andere kroniek."
(p. 19) The reference stays in one's own chronicle; referring is not writing in
the other's (P5).

**P31. No aggregate at recording: identity, boundary and state come apart.**
"Het aggregate uit event sourcing is namelijk tegelijk een identiteit, een
grens van wat samen wordt vastgelegd en een toestand. Bij chronolexografie
vallen die zaken bewust uiteen. Een vastlegging bevat alleen aanwijzingen,
zoals een naam of een nummer. Welk object daarmee bedoeld is, wordt bij het
afleiden bepaald, volgens regels in de afspeellogica." (§7.4 *Event sourcing*,
p. 36) The boundary follows from the unit of recording and the division into
chronicles, the state from the usage model. "Zo kan één vastlegging voor veel
vragen en veel personen tegelijk betekenis hebben." (§7.4, p. 36)

**P32. One event leads to several recordings, each from its own
perspective.**
"Eén gebeurtenis in de leefwereld leidt vaak tot meerdere vastleggingen, elk
vanuit een eigen perspectief." (ch. 4, p. 18) "Dat is geen verspilling als
zo’n vastlegging iets toevoegt: een eigen controle of een eigen
verantwoordelijkheid." (§4.3 *Afzonderlijke vastleggingen*, p. 19) This is the
other side of P1: one act of one recorder is one recording, and each party to
an exchange records its own side (P26).

**P33. An answer says what it rests on.**
"Elke afleiding is herleidbaar tot vastleggingen van iemand, op een specifiek
moment en met verwijzing naar de gebruikte bronnen." (ch. 3, p. 11) Figure 6
shows a lexostatus "gezien vanaf 1-10-2026, t/m 790" and an answer that
"berust op 779, bekend sinds 4 september 2026" (p. 11). The lexostatus carries
its provenance before any decision cites it (P20).

## What the papers leave open

PP calls itself "een eerste minimale uitwerking van het concept
Chronolexografie, waarin veel implicaties en details bewust onbelicht blijven"
(*Verder onderzoek*). It lists seven research topics; the full text of each is
in `reference.md`. What SB does with the ones a cell design runs into most:

- **Notifications and subscriptions.** PP: "Zijn er notificaties of
  abonnementen nodig voor tijdige kennisgeving van veranderingen en hoe
  organiseert een chronolexosfeer zichzelf?" Still open. SB makes
  notifications a building block of their own, beside chronolexography (§8.2,
  p. 38).
- **Contradictions and intended decisions.** PP: "Welke strategieën zijn
  effectief voor het detecteren en oplossen van tegenstrijdige
  chronolexogrammen en zijn ‘voorgenomen’ besluiten reeds besluiten?" SB
  answers the first half (P21): a contradiction found by deriving calls for a
  new decision. SB does not take up intended decisions as a topic. It does
  give two footholds: "Ook een voorlopige aanslag kan op dezelfde wijze vermelden op
  welke gegevens zij berust." (§6.3, p. 32) and "In zekere zin is ook een
  wetsvoorstel al onderdeel van de rechtstoestand." (§6.1, p. 29)
- **Reuse in another cell.** PP: "Onderzoek naar patronen waarmee informatie
  uit één cel veilig kan worden hergebruikt in een andere cel, inclusief
  mechanismen voor digitale equivalenten van inschrijving in (openbare)
  registers." SB says what a copy is (P12), that a recording may refer into
  another's chronicle (P30) and how two chronicles reconcile (P26), and lists
  "hoe gegevens worden overgenomen" as still to be made concrete (§8.2, p. 38).
- **Contracts between cells.** PP: "kunnen Consumer Driven Contracts een
  geschikte methode zijn voor afstemming tussen cellen?" SB says yes (P19).
- **How chronicles are ordered.** PP: "Op welke manier worden
  chronolexogrammen geordend in kronieken en hoe kan het verschil tussen
  chronolexoreductie en chronolexosynthese in de praktijk hanteerbaar worden
  gemaakt?" SB answers both: a sequence number per chronicle (P14), the keeper
  divides (P18), a repertorium for an order across (P22), and reduction only
  where the order is guaranteed (P9).
- **Types.** PP: "Is deze indeling exclusief of zijn er andere relevante
  typeringen?" SB adds the observogram and calls the classes no essential
  property (P16).

PP did not treat these at all. SB now does, in part:

- copies (afschriften) of a record sent to another cell, and their receipt. SB
  treats the receipt as a fact of its own, "met een eigen kenmerk, waarop de
  burger zich kan beroepen" (§3.4, p. 13), and a copy as the copier's own
  recording (P12). How one party offers something and another receives it stays
  open (§8.2, p. 38);
- messages between cells other than the request for a lexostatus. Still open;
  SB adds that the government must be able to receive "een vormvrije brief"
  that a citizen writes in his own chronicle (§8.2, p. 38);
- making a decision known (bekendmaking). SB: "Zoals een wet pas verbindt na
  bekendmaking, treedt ook een besluit pas in werking nadat het is
  bekendgemaakt." What is recorded for it, such as sending the letter, "is een
  keuze in de inrichting" (§6.3, p. 32);
- one cell writing in the chronicle of another. SB rules it out: a chronicle
  has one keeper, and others write in it only on the keeper's behalf (P5, P7).
  Referring to a recording in another's chronicle is allowed (P30);
- how a reduction or a time axis uses a date in law. SB settles it: the date is
  content, and the playback logic picks it (P14);
- keys, signatures, transport and authorization (RFC-022 §2: "The paper has no
  security model at all"). SB has the cell safeguard a signature on each
  recording (P29), requires that it shows a competent human (P17), and puts
  identity and access in building blocks of their own, for instance "met een
  toegangskroniek" (§8.2, p. 38). It adds that who requested what can be
  recorded, so that supervision is possible.

SB opens new questions (§8.3, p. 39, in full in `reference.md`): whether all
chronicles need one beginning, how cooperation grows bottom up, and how the
number of types of act stays manageable. §8.2 (p. 38) adds handing over a
repertorium, a chronicle or a whole cell when responsibility moves, and keeping
recordings, cells and chronicles addressable across reorganizations.

## Where regelrecht goes further or departs

What the RFCs, docs pages and code say, with RFC status as in their frontmatter
on 11 December 2026. The last part lists readings regelrecht settled on
11 December 2026 that no RFC carries yet.

- **Cell, competence and security are three axes** (RFC-022 §2, Draft). The
  cell is the paper's containment and autonomy domain "and nothing more";
  `competent_authority` and the security context sit beside it. One actor may
  keep several cells. SB's castellum, which holds cells, is close to that
  actor.
- **Each stage of a decision is its own decretogram** (RFC-022 §1.2, Draft),
  following P1, while elements that arise together stay one decretogram (P4).
- **Recording is an optional layer** in `packages/cel`, and a chronolexogram
  does not repeat the law (RFC-046, Proposed). The chronicle only grows (P13).
  RFC-046 adds rules the paper does not have: one submission gets one decision,
  and a decision is replaced at most once ("the Awb has no such rule, and this
  RFC adds it"). The cell refuses a recording that breaks them. SB argues
  against technical checks that stop a recording in advance (P21), and it
  contradicts the first rule outright: "Op één aangifte kunnen meerdere
  besluiten volgen" (§6.2, p. 31). A decision is explained by taking it again.
- **A decision cites rulework versions and its sources.**
  An entry keeps `law_versions`: each rulework version it ran and the
  reductions that answered it, with a hash. Beside it, `sources` cites each
  answer as P20 asks: the cell and its chronicle, the reduction by `$id`,
  article and `valid_from`, the parameters, the value and `last_sequence`,
  and for an answer from another server the signed answer. A replay reads
  each cited cell up to that number in that chronicle. A cell keeps one
  chronicle for now, `chronicle` (`CELL_CHRONICLE`); P8 allows more.
- **The time axis is a sequence number, with a day beside it.** The chronicle
  gives each entry a `sequence` and a `recorded_at` when it appends, as P14
  and P29 ask, and a question by day reads up to the last number of that day.
  `recorded_on` still serves as the day of receipt and of making known. A
  moment that counts in law sits in the entry as content (`moment`, from
  `produces.moment`), which agrees with P14.
  The corpus has no time of knowledge: a version carries `valid_from` and
  `publication_date`, and nothing orders the versions as they became known
  (compare P27).
- **One chronicle per cell, named after its keeper.** `packages/cel` keeps one,
  and the open-questions page says the cell "falls short of the paper here"
  (P8). The cell's name is also the actor in `recording_actor`, which treats
  the cell as the organization; SB makes the chronicle what belongs to someone
  (P28). What bounds a chronicle and how a decision reads across two is
  undecided; SB's answers are P18 and P22.
- **A reference to another cell names a cell and an id.** `received` holds
  `from` (a cell) and `id`, but no chronicle or sequence number. In SB a
  chronicle, a sequence number and a part of a recording can be pointed at
  (P29, P30).
- **A reduction is rulework, and a cell declares its answers** (RFC-048,
  Proposed). Declaring a catalogue is "a RegelRecht addition (RFC-022 §4.1). In
  the paper a cell reduces when asked and declares nothing in advance." Only a
  reduction reads a chronicle, and it never calls a reduction of another cell
  (P9). That a reduction is rulework agrees with SB, which expects playback
  logic to be "een regel uit de wet (of uitvoeringsbeleid)" (§5.5, p. 23). The
  difference is who writes it: in RFC-048 the cell, in SB the asker (P19); see
  the settled readings below.
- **The engine groups at derivation and calls the group an `Aggregate`.** A
  projection groups records per key (`projection.per`) and another reduction
  reads those groups (`source.projections`). The grouping happens in the
  reduction, which agrees with P31; the word comes from event sourcing, where
  the aggregate is fixed at recording.
- **`EXECUTOGRAM` is wider than SB's executogram.** It records any fact an
  article requires (RFC-051) and the receipt of a copy (RFC-053). SB keeps
  executogram for fulfilment and calls a receipt an observogram (P16). The
  entry names its cell, not the human, role and party behind it (P17).
- **One question goes to one cell; the engine never merges answers** (RFC-048
  §4). Synthesis happens in the asking article of law or policy (P11).
- **Using another cell's answer needs a legal basis** (RFC-056, Proposed).
  PP only says that parties use the information they need "en daar recht op
  hebben" (PP, *Chronolexografie: adequaat digitaal vastleggen van de
  rechtstoestand*). SB adds that whether someone may use a recording "hangt
  niet van de techniek af maar van de wet" (§3.8, p. 17).
- **A fact may name who establishes it** (RFC-051, Proposed). A cell then
  records it only when the fact names that organization (P7); a fact that names
  no one may be recorded by any cell.
- **Copies between cells** (RFC-053, Draft). The cell that took a decision
  makes a copy; the receiving cell records its receipt as an executogram in its
  own chronicle. The concept page says of a copy: "It never reads the other
  cell's chronicle." Since RFC-061 that holds for copies only, so that sentence
  and RFC-061 now disagree (next item). The receiver trusts the copy; checking
  it at the source is an open question of impact Foundational. RFC-061 explains
  why a decision is copied: the receiving cell "cannot take them again",
  whereas "a fact holds its values outright and can be read where it was
  recorded" (compare P12).
- **A required fact is pending at the cell of the competent authority**
  (RFC-060, RFC-061, Draft). Nobody writes in another cell's chronicle: the
  competent cell records the fact in its own, with the requesting record under
  `received`. Nothing is sent or queued. RFC-061 names the cost: "The requiring
  cell derives its pending facts by reading the competent cell's chronicle".
  RFC-061 does not weigh that read against P6 and P9. `packages/cel` has
  since replaced it with questions (`SphereCell`): the cells ask each other
  which facts a record requires and when one was recorded, and no cell reads
  another's chronicle (concept page, "Asking another cell").

The open questions that touch the papers most directly: a second date for the
moment that counts in law (SB: as content, not as a second axis, P14),
several chronicles per cell (P18, P22), refusals
in the cell (P21), checking a copy
at its source, who fixes the name of an answer (P19), the classes of entry
(P16), and one question to several cells of a category. All are in
`docs/src/content/docs/concepts/chronolexography/open-questions.md`.

### Readings settled on 11 December 2026

Where SB leaves room or the code departs, regelrecht chose these readings for
the cell and RegelHet. The RFC on the cell (from RFC-046, RFC-048 and RFC-056)
and the RFC on exchange between parties (from RFC-060 and RFC-061) are to carry
them. Until then a design follows them, and a departure says why.

- **Refuse only on integrity.** The cell refuses a recording only where it
  would break a safeguard of P29: append only, a sequence number and recording
  time, a signature. Whether someone may write at all is a matter of access
  (§5.3, p. 21). A receipt from outside is always recorded, with what did not
  fit (P16; "een vormvrije brief", §8.2, p. 38). For one's own act a warning in
  advance takes the place of a refusal (P21), and a rule about the state of
  affairs is checked by deriving or by a hook in rulework. "Refuse the form,
  not the content" is not in the paper and is not the reading.
- **The playback logic is the asker's.** A reduction is rulework or policy of
  the asker, published in the corpus; the keeper publishes its types, and its
  cell runs a published reduction once the asker's legal basis is checked
  (P19, p. 23). `answers` stays as a catalog. A cell never runs code that an
  asker sends along.
- **Person, role and party are in the recording, and the cell signs.** Each
  recording names the specific person, the role and the party (P17). For a
  system fact that is the person who started the processing (§4.2, p. 19),
  with the article as its ground. The role is for now the access level
  (`Level` in `packages/regelhet/src/access.rs`); a role from rulework, such as
  a mandate, is issue #2261. The cell signs with its key and so vouches for that
  datum; that the cell's key signs is regelrecht's reading, since SB has the
  human sign from the scriptorium as well (P29, P17). A signature by the human
  follows when the identity building block exists (§8.2, p. 38).
- **A party with a cell is asked through that cell.** One party asks the
  other's cell; the request and its receipt are recorded on both sides, and the
  asker cites the answer as a source (P20, P26). A receipt from a party without
  a cell is recorded as an observation in one's own chronicle, with one's own
  organization as the party (P16). Nobody records under another party's
  `recording_actor`.
- **The sequence number with its recording time is the one axis** (P14;
  §7.5, p. 36). A day such as `recorded_on` is content beside it, and no
  outcome compares dates of different chronicles (P8).

## Checking a design

Ask each question of every step that records or reads. A "yes" on a row that
names a principle means the design departs from the papers; a "yes" on a row
that names a settled reading departs from that reading. That may be fine, but
then an RFC says so. The last rows point to where the papers are silent.

| Question | Principle |
|---|---|
| Does one act of one recorder land in more than one chronicle? (One event recorded by several parties, each in its own chronicle, is P32 and fine.) | P1, P4, P5 |
| Must two records succeed or fail together while they are separate recordings? | P4 |
| Does any part write in a chronicle that someone else keeps? | P5, P7, P28 |
| Does a text, a field or a name treat the cell as the organization, or say that "the system" or "the cell" recorded something? | P17, P28 |
| Does anything reduce, filter or aggregate a chronicle outside the cell that holds it? | P6, P9 |
| Does an outcome depend on the order of records in different chronicles, without a repertorium that someone keeps? | P8, P22 |
| Does an outcome depend on a clock that two chronicles or cells share, such as comparing their dates? | P8, P14; settled: one axis |
| Can a caller supply the sequence number or the recording time, rather than the chronicle assigning them when it appends? | P14, P29 |
| Are chronicles divided per person, per case or per law? | P18 |
| Does a record store a resulting state ("woont op") where it should store who did what? | P2, P3 |
| Does a record fix which object it is about, or a state, when it is recorded, as an aggregate would? | P31 |
| Does one record hold both the receipt of something and the decision on it? | P16 |
| Can a receipt from outside be refused for its content or form, so that it leaves no trace? | P16; settled: refuse only on integrity |
| Does a rule allow only one decision on one receipt? | P16 |
| Does a correction change or remove an existing record, or record a changed world as a correction? | P13, P15 |
| Does a date in law serve as a time axis, rather than as content a reduction picks? | P14 |
| Is a rulework version treated as a lexogram? | P27 |
| Does a record lack the human, the role and the party that made it? | P17; settled: person, role, party |
| Does who acted in which role get lost on the way out of the store: in an export, a copy, or an answer to another server? | P17; settled: person, role, party |
| Does a type of record have optional fields, or a name from the sender's side? | P24 |
| Does a cell combine answers from other cells into its own answer? | P11 |
| Does a cell keep a copy of another cell's fact without recording when and from which version it took it? | P12 |
| Can a reference to a recording in another chronicle fail to identify that recording? | P29, P30 |
| Does an exchange between two parties leave a recording on one side only? | P26, P32; settled: asked through that cell |
| Does the answer to a question rely on facts the answering cell does not hold? | P10 |
| Does a lexostatus come back without what it rests on? | P33 |
| Is a reduction's outcome used as if it were a decision, without a recorded decision? | P23 |
| Does a decision fail to say which answers it used, with their values, from which chronicle, with which reduction version, parameters and last sequence number? | P20 |
| Does the cell refuse a recording for anything other than the safeguards of P29, where citing sources and warning would do? | P21, P29; settled: refuse only on integrity |
| Does the keeper write the playback logic for a question someone else asks? | P19; settled: the asker's |
| Does the asker get to see parts of a record it has no right to, or is a record split to hide them? | P25 |
| Does the design need a notification, a subscription, an intended decision, or a way to hand over a chronicle? | open in the papers; check `open-questions.md` |
| Does it need a copy between cells, or a message other than a question? | partly in SB (P12, P30, §8.2); RFC-053, RFC-061 |

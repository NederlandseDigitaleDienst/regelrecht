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
  on 11 December 2026. It calls itself "het vervolg op ons position paper" and
  gives "een conceptueel ontwerp gericht op toepassing in de praktijk" (§1.5).
  It names RegelRecht as the building block for executing rules (§8.2).

Both are published work. They are frozen in the sense of "Published papers are
frozen" in `AGENTS.md`: nobody adjusts them to match the code. When regelrecht
goes further than a paper, or departs from it, that is recorded in an RFC or on
a docs page. When a new version of either appears, update this skill: the
version lines above, the quotes, and the date you read it.

PP cites by section name, SB by section number and name. Where SB settles
something PP left open, SB is the later word, but PP stays citable as what was
written in 2025.

Longer quotes, all research topics in full, SB's open questions and glossary,
and the excerpts from the second page are in `reference.md` next to this file.

## How to use this

1. Name the step you are designing in one sentence: who records what, in which
   cell, and who reads it later.
2. Run the checklist at the end. Each question points at a principle.
3. Where the design needs something the papers do not cover, look under
   "What the papers leave open" and "Where regelrecht goes further or
   departs". If regelrecht has not decided it yet, check
   `docs/src/content/docs/concepts/chronolexography/open-questions.md` before
   you invent an answer.
4. Quote a paper literally, in Dutch, with the section. Do not paraphrase a
   quote into something the paper does not say.

## Terms

The papers' terms, with the regelrecht name where it differs. The mapping for
PP terms is from RFC-022 §2 and the concept page
`docs/src/content/docs/concepts/chronolexography/index.md`. The SB rows are
this skill's reading of SB against the code on 11 December 2026; "none" means
regelrecht has no counterpart yet.

| Paper | What it is in the paper | In regelrecht |
|---|---|---|
| chronolexogram | PP: an elementary, self-consistent element of recording, one act or decision in time. SB: a recording of an act; that it was made is settled | an entry in the chronicle: a submission, a decision or an executogram (`kind`, `recorded_on`); lexograms are rulework versions, see the next row |
| lexogram | PP: a recording of a (possible, future) change in legislation. SB: a change of a rule or of its status, such as tabled, passed, published | a rulework version; RFC-022 (Draft) calls the corpus "the lexogram store" |
| decretogram | a recording of a concrete decision or beschikking; SB: the recorder vouches for its content | a decision entry (`BESCHIKKING`; `UITSPRAAK` by analogy, since RFC-053 holds that a judgment is not a besluit) |
| observogram | SB only (new there, footnote 8): an observation; the recorder vouches "dat er iets is", such as a received aangifte or payment | no class of its own. A submission (`AANVRAAG`, `BEZWAAR`, `BEROEP`) records a receipt; `EXECUTOGRAM` covers the receipt of a copy (RFC-053) |
| executogram | PP: a recording of actual delivery or settlement. SB: "de nakoming", such as a payment processed on an assessment | `EXECUTOGRAM`: any fact an article `requires` (RFC-051), including receipts that SB would call observograms |
| vastleggingstijd | SB: the moment a recording was written in the chronicle, the chronicle's one axis | `recorded_on`, a day without a time |
| volgnummer | SB: the place of a recording in the order of its chronicle | the position of an entry in the chronicle; its `id` is a UUID v7, not a number |
| chronolexocel, cel | PP: the domain where chronolexograms are made, kept and processed. SB: what is used to keep chronicles and reduce them ("Zoals alle techniek doet een cel strikt genomen zelf niets") | `Cell` in `packages/cel`; a directory with `cel.yaml` |
| chronolexokroniek, kroniek | PP: a function of the cell that keeps chronolexograms on its own time axis. SB: an ordered series of recordings of the one who keeps it | chronicle; a `Cell` holds one |
| scriptorium | SB: the place from which a human writes and signs, as a combination of human, role and party | none; an entry names only its cell (`recording_actor`) |
| castellum | SB: the one point where an organization can be addressed from outside; its cells belong to it | closest is the actor that keeps one or more cells (RFC-022 §2); no term of its own |
| bijhoudingsmodel | SB: the form of what is recorded; a type of act is a name with its properties | what an article declares a record holds: its parameters, `produces`, `requires` |
| chronolexoreductie, reductie | PP: reuse of facts later, inside the cell, into a lexostatus. SB: a mechanical derivation within one chronicle, or over several in the order of a repertorium | a rulework with `regulatory_layer: REDUCTIE` (RFC-046 §7) |
| afspeellogica | SB: what describes how a question is answered by reduction: which types count, how they combine, which time counts, its parameters | a reduction, by `$id` and version |
| gebruiksmodel | SB: the form of what a reduction yields | the outputs of a reduction |
| tijdlijn | SB: a usage model with the state through time | none as such |
| lexostatus | the legal state from the requested perspective, on the facts known in that cell | a named answer of a cell, listed under `answers` in `cel.yaml` |
| chronolexosynthese, synthese | PP: combining several lexostatussen from several cells. SB: combining sources and judging which prevails | what the asking article of law or policy does with the answers (RFC-046 §9) |
| repertorium | SB: a separately kept order over several chronicles, itself recorded in a chronicle | none |
| chronolexosfeer | PP: the set of cells | `sphere`, the cells a cell knows (RFC-061) |
| staatsboekhouding | SB: a shared, recognizable practice for what parties in the rule of law must keep | none |

Neither paper has a term for `competent_authority`. RFC-022 §2 keeps it and the
security context as separate axes beside the cell. SB comes closer to the
second than PP did: the keeper can guarantee with a cell that a recording
"ondertekend is" (§5.2), and identity and access are building blocks of their
own (§8.2).

## Principles

Each rule quotes a paper. P1 to P13 come from PP; where SB confirms, refines or
departs, the paragraph under the rule says so. P14 and up are new in SB.

**P1. One act, one recording.**
"Elke vastlegging gebeurt dus in exact één chronolexogram."
(PP, *Het chronolexogram*)
SB confirms: "Eén vastlegging legt één handeling van de vastlegger vast, met
alles wat in die handeling samen gebeurt." (§3.2 *Eenheid van vastlegging*)

**P2. A recording says who established what, and when.** It is true from the
perspective of the process that made it, and it does not state the world as it
is.
"Geproduceerde feiten zijn dus niet van de vorm “Lotje woont met ingang van 2
april op adres Lindelaan 5” maar van de vorm “Op 3 april heeft de
gemeente-ambtenaar vastgesteld dat diezelfde dag door Lotje aangifte is gedaan
van het feit dat zij per 2 april is verhuisd naar Lindelaan 5”."
(PP, *Het chronolexogram*)
SB confirms with the same example: "de gemeente legt de aangifte vast die zij
ontving, niet de verhuizing zelf." (§3.2) It adds that a recording is the act
of its recorder, not an event in the world.

**P3. Record the act, not the resulting state.**
"In plaats van het vastleggen van resulterende toestanden (na reductie),
registreert chronolexografie de conclusies die in bedrijfsprocessen worden
getrokken." (PP, *Waarom Chronolexografie*, Precieze vastlegging van
ontstaanscontext)
SB: "In plaats van hoe het ervoor staat, houdt chronolexografie daartoe de
handelingen bij waarmee die rechtstoestand is ontstaan." (§3.1 *Bijhouden en
afleiden*)

**P4. Atomic only within one recording.** What must succeed or fail together
is one recording.
"Wat tegelijkertijd ontstaat wordt samen vastgelegd als één chronolexogram.
Dit voorkomt multirealiteit binnen één registratieproces."
(PP, *Waarom Chronolexografie*, Transactionele consistentie)
Neither paper offers a transaction across recordings or cells. PP lets one
recording update several chronicles of its own cell: "Binnen deze cel worden
dan de juiste betreffende kronieken bijgewerkt." (PP, *Totaaloverzicht van de
informatieflow*) SB is narrower: "Wat in één handeling samen gebeurt, staat in
één kroniek." (§5.1 *De kroniek*)

**P5. A recording belongs to exactly one cell, and a chronicle to someone.**
"Elk chronolexogram wordt in een specifiek domein gecreëerd (tot feit gemaakt)
en daar ook opgeslagen." (PP, *Cel & Kroniek*)
SB: "Een kroniek die van niemand is, bestaat niet." Several people may write in
one chronicle only on behalf of its keeper: "Schrijven meerdere mensen in
dezelfde kroniek, dan handelen zij namens wie haar bijhoudt, of is de kroniek
aan hen doorgegeven." (§5.1)

**P6. No processing outside the cell.**
"Op geen enkele wijze is bewerking hiervan buiten de cel mogelijk."
(PP, *Cel & Kroniek*)
SB keeps the reduction in the keeper's cell (P19) but lets the asker write the
playback logic it runs.

**P7. Each actor keeps its own facts in its own cell.**
"Elke actor houdt eigen feiten bij in een eigen cel, wat zorgt voor unieke,
canonieke en contextuele vastlegging."
(PP, *Waarom Chronolexografie*, Onafhankelijke registratie door actoren)
SB rejects a chronicle that everyone writes in: "Een kroniek waarin alle
partijen samen schrijven, lijkt wellicht eenvoudiger. Maar zo’n kroniek is van
wie haar beheert; niemand anders kan dan nog zelfstandig schrijven." (§5.7
*Repertorium*)

**P8. No order across chronicles.** A cell may keep several chronicles, each
with its own time axis.
"Een chronolexocel kan één of meerdere chronolexokronieken beheren" and
"chronolexogrammen binnen een chronolexokroniek kennen een gedefinieerde
ordening, maar die ordening bestaat niet over kronieken heen."
(PP, *Cel & Kroniek*)
SB: "Tussen kronieken bestaat normaal geen gemeenschappelijke volgorde."
(§5.7) Where one is needed, someone keeps it (P22).

**P9. Reduction always happens in the cell that holds the recordings.**
"Reductie vindt altijd plaats ín de cel waar de betreffende chronolexogrammen
zijn vastgelegd, op verzoek van een businessproces dat hiervoor een verzoek
indient bij de betreffende cel." (PP, *Reductie & Lexostatus*)
SB adds that reduction needs a guaranteed order: "reductie is dus alleen
mogelijk als die volgorde gegarandeerd is, zoals binnen een kroniek." (§3.7
*Reductie en synthese*)

**P10. A question to a cell gives a lexostatus.** The answer reflects only
what that cell knows, from the perspective that was asked for.
"De cel zoekt (filtert) vervolgens uit alle vastgelegde chronolexogrammen de
relevante op en combineert deze via een afleidingsproces tot een lexostatus
[...], oftewel de rechtstoestand zoals gezien vanuit een bepaald (namelijk:
het gevraagde) perspectief, op basis van de in die cel bekende feiten."
(PP, *Reductie & Lexostatus*)
SB makes it reproducible: "dezelfde versie van de afspeellogica met dezelfde
parameters, tot en met hetzelfde volgnummer, altijd dezelfde lexostatus,
ongeacht wie het vraagt." (§5.5 *Gebruiksmodel*)

**P11. Synthesis is done by the one who asks.** A cell's answer (its
lexostatus) holds only its own facts; the asking process combines answers from
several cells.
"Waar reductie maximaal de reductie binnen één cel kan bieden, is er vaak meer
analyse nodig." (PP, *Chronolexosfeer & Synthese*) and "Synthese gebeurt bij de
afnemer, niet bij de bron, wat de autonomie van registrerende partijen
waarborgt." (PP, *Waarom Chronolexografie*, Onafhankelijke registratie door
actoren)
SB: "Synthese gebeurt bij wie combineert, niet in de kroniek. Het oordeel is
een handeling van degene die combineert." (§3.7) It holds even when written
out in rules and run automatically.

**P12. Ask the source; a copy is a recording of its own.**
"Er ontstaat geen datadubbeling omdat altijd de bron wordt geraadpleegd."
(PP, *Waarom Chronolexografie*, Onafhankelijke registratie door actoren)
SB allows taking a datum over and says what that is: "Wie een
gegeven overneemt in een eigen administratie, legt daarmee een nieuw gegeven
vast: vanuit zijn perspectief is het zijn eigen vastlegging." Its complaint
about copies today: "Meestal is niet vastgelegd wanneer en uit welke versie is
overgenomen." (§2.4 *Kopieën zonder status*)

**P13. Recordings are never overwritten.** A correction is a new recording.
"Feiten worden nooit verwijderd, ook niet bij correcties."
(PP, *Waarom Chronolexografie*, Historische integriteit en betrouwbaarheid)
SB: "er wordt nooit iets overschreven; alle eerdere vastleggingen blijven
bestaan." (§3.3 *Corrigeren*) It allows one exception PP did not: the law or a
court may order a recording removed. It prefers functional removal: "Meestal
is functioneel verwijderen wenselijker dan vernietigen: de vastlegging blijft
bestaan, maar telt bij het afleiden niet meer mee." (§3.3, footnote 6)

**P14. One time axis: the moment of recording.** Every other date is content,
and the question decides which one counts.
"Eén daarvan is de kernas van de kroniek: het moment waarop de vastlegging in
de kroniek werd geschreven." and "Alle andere momenten, zoals “geldig vanaf”
of een geboortedatum, zijn inhoud; welk moment relevant is bij gebruik, hangt
af van de gebruikscontext en de vraag die daar beantwoord moet worden."
(§3.5 *Eén tijd*) "Een speciale tweede vaste as kent zij niet." (§7.5
*Bitemporaliteit*) The order is the sequence number: "Een vraag naar een
moment wordt vertaald naar het laatste volgnummer tot dat moment." (§3.5)

**P15. A correction is for a slip; a changed world is a new act.**
"Een verschrijving wordt gecorrigeerd met een nieuwe vastlegging die naar de
eerdere verwijst en zegt dat die verkeerd was, eventueel met nieuwe inhoud
erbij." and "Klopte de vastlegging, maar bleek de wereld anders, dan is dat
geen correctie. Er komt dan simpelweg een nieuwe vastlegging bij." (§3.3)

**P16. Record an observation apart from the decision on it.**
"De gemeente die een aangifte van adreswijziging ontvangt, legt vast dat die
binnenkwam, niet dat zij klopt." and "Wie een afgeleide stand wil combineren
met iets wat hij waarneemt, kan die waarneming eerst afzonderlijk vastleggen en
pas daarna het besluit op basis van de combinatie." (§3.4 *Waarnemen en
besluiten*) The classes (observogram, decretogram, lexogram, executogram) help
the conversation but "Die klassen zijn geen essentieel kenmerk van deze typen
vastlegging". (§3.4)

**P17. Recording is the act of a human, in a role, for a party.**
"“Het systeem heeft uw adres gewijzigd” is een fictie: er is altijd aanwijsbaar
wie dat heeft gedaan en op grond waarvan." (§4.2 *Techniek is gereedschap*)
"Voor elke handeling moet hoe dan ook expliciet zijn welke mens in welke rol en
namens wie haar uitvoert." (§5.3 *Scriptorium en castellum*) "Ook bij
geautomatiseerde verwerking moet uit de handtekening een bevoegd mens blijken."
(§8.2 *Technische implementatie*)

**P18. The keeper divides the chronicles, not by person or law.**
"Kronieken worden niet ingedeeld naar de personen of zaken waarover ze gaan:
er is geen kroniek per persoon of per wet." and "Verder kiest wie bijhoudt zelf
hoe hij zijn kronieken indeelt." (§5.1) The example: a municipality keeps
aangiften in a chronicle of their own, for their own retention and access.

**P19. The asker writes the playback logic; the keeper's cell runs it.**
"de afspeellogica wordt in het scriptorium van de gebruiker uit de regels
afgeleid en vervolgens in de cel van de bijhouder uitgevoerd, uiteraard alleen
als de aanvrager daar recht op heeft." (§5.5) This is how SB answers PP's
research question on Consumer Driven Contracts. The writer publishes its types:
"Wie schrijft, publiceert ook de structuurinformatie van de typen handelingen
die hij vastlegt, zodat deze gebruikt kunnen worden om afspeellogica te
ontwerpen." (§5.4 *Bijhoudingsmodel*)

**P20. A decision cites its sources up to a sequence number.**
A decision can state "op welke gegevens het is gebaseerd: welke
lexostatussen, uit welke kroniek, met welke afspeellogica in welke versie, met
welke parameters en tot en met welk volgnummer." (§5.6 *Bronvermelding bij
besluiten*) So a later correction shows which decisions used the wrong datum.

**P21. Source citation instead of refusal in advance.**
"Chronolexografie kiest daarom in plaats van rigide controle op vastleggingen
vooraf voor bronvermelding als borging." and "Maar wie bevoegd is iets vast te
leggen, hoort daartoe zelf te kunnen besluiten." (§5.6) A rule is checked by
deriving, before by the one who decides and after by anyone. A contradiction
calls for a new decision: "herstellen, de regels wijzigen of de
tegenstrijdigheid bewust laten bestaan." SB adds that chronolexography can help
warn in advance against a recording that would lead to an unclear situation.

**P22. An order across chronicles is kept by someone, as a repertorium.**
"Soms is echter toch één volgorde nodig over meerdere kronieken heen. De
oplossing hiervoor is eenvoudig: dan krijgt iemand de verantwoordelijkheid die
volgorde apart bij te houden." (§5.7) Its keeper need not know the content,
records each entry in a chronicle of its own, and "bepaalt de volgorde maar
houdt niemand tegen". "In een repertorium ligt de volgorde vast, niet de
volledigheid". "Zonder repertorium bepaalt elke gebruiker de volgorde zelf."
(§5.7)

**P23. A reduction is not a decision.**
"Een afleiding door middel van reductie is nog geen besluit, hoe precies de
afleiding ook is." (§3.7) Whoever wants an outcome to have effect takes a
decision and records it as an act of their own.

**P24. A type of act has no optional properties, and its name is the
recorder's.**
"Optionele eigenschappen bestaan niet, want afwezigheid kan “niet van
toepassing”, “niet bekend” of “niet vastgelegd” betekenen." and "De naam
beschrijft de handeling vanuit wie haar vastlegt" (§5.4), so
`AangifteAdreswijzigingOntvangen`, not `AangifteAdreswijzigingVerstuurd`.

**P25. Filter at derivation, on the rights of the one who asks.** A recording
is not split to hide part of it.
"Wat hij te zien krijgt, wordt dan bepaald en gefilterd bij het afleiden, op
basis van de rechten van degene die de vraag stelt." (§3.2)

**P26. Chronicles of two parties reconcile.** Each party records the same
event from its own side.
"Kronieken zijn dus op elkaar aan te sluiten, zoals een boekhouder zijn boeken
aansluit op het bankafschrift. Waar ze verschillen, valt dat op." (§3.8
*Aansluiten*)

**P27. The law in force follows from its changes, as known at a moment.**
Each party to legislation records its own lexogram; where a canonical order
across them is needed, a repertorium keeps it.
"Staat de datum van inwerkingtreding in de bekendmaking, dan is de
inwerkingtreding zelf geen handeling: er verstrijkt alleen tijd." (§6.1 *De
geldende wet volgt uit haar wijzigingen*) The example, with W2 adding
retroactive effect: "Welk tarief geldt voor 2026? Gevraagd op 1 mei 2026 is het
antwoord 36%, gevraagd op 1 oktober 2026 is het 38%." (§6.1)

## What the papers leave open

PP calls itself "een eerste minimale uitwerking van het concept
Chronolexografie, waarin veel implicaties en details bewust onbelicht blijven"
(*Verder onderzoek*). It lists seven research topics; the full text of each is
in `reference.md`. What SB does with the ones a cell design runs into most:

- **Notifications and subscriptions.** PP: "Zijn er notificaties of
  abonnementen nodig voor tijdige kennisgeving van veranderingen en hoe
  organiseert een chronolexosfeer zichzelf?" Still open. SB makes
  notifications a building block of their own, beside chronolexography (§8.2).
- **Contradictions and intended decisions.** PP: "Welke strategieën zijn
  effectief voor het detecteren en oplossen van tegenstrijdige
  chronolexogrammen en zijn ‘voorgenomen’ besluiten reeds besluiten?" SB
  answers the first half (P21): a contradiction found by deriving calls for a
  new decision. Intended decisions it does not treat.
- **Reuse in another cell.** PP: "Onderzoek naar patronen waarmee informatie
  uit één cel veilig kan worden hergebruikt in een andere cel, inclusief
  mechanismen voor digitale equivalenten van inschrijving in (openbare)
  registers." SB says what a copy is (P12) and how two chronicles reconcile
  (P26), and lists "hoe gegevens worden overgenomen" as still to be made
  concrete (§8.2).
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
  burger zich kan beroepen" (§3.4), and a copy as the copier's own recording
  (P12). How one party offers something and another receives it stays open
  (§8.2);
- messages between cells other than the request for a lexostatus. Still open;
  SB adds that the government must be able to receive "een vormvrije brief"
  that a citizen writes in his own chronicle (§8.2);
- making a decision known (bekendmaking). SB: "Zoals een wet pas verbindt na
  bekendmaking, treedt ook een besluit pas in werking nadat het is
  bekendgemaakt." What is recorded for it, such as sending the letter, "is een
  keuze in de inrichting" (§6.3);
- one cell writing in the chronicle of another. SB rules it out: a chronicle
  has one keeper, and others write in it only on the keeper's behalf (P5, P7);
- how a reduction or a time axis uses a date in law. SB settles it: the date is
  content, and the playback logic picks it (P14);
- keys, signatures, transport and authorization (RFC-022 §2: "The paper has no
  security model at all"). SB requires a signature that shows a competent
  human (P17) and puts identity and access in building blocks of their own,
  for instance "met een toegangskroniek" (§8.2). It adds that a cell may record
  who requested what, for supervision.

SB opens new questions (§8.3, in full in `reference.md`): whether all chronicles
need one beginning, how cooperation grows bottom up, and how the number of
types of act stays manageable. §8.2 adds handing over a repertorium, a chronicle
or a whole cell when responsibility moves, and keeping recordings, cells and
chronicles addressable across reorganizations.

## Where regelrecht goes further or departs

Only what the RFCs, docs pages and code say. RFC status as in their
frontmatter on 11 December 2026.

- **Cell, competence and security are three axes** (RFC-022 §2, Draft). The
  cell is the paper's containment and autonomy domain "and nothing more";
  `competent_authority` and the security context sit beside it. One actor may
  keep several cells. SB's castellum, which holds cells, is close to that
  actor.
- **Each stage of a decision is its own decretogram** (RFC-022 §1.2, Draft),
  following P1, while elements that arise together stay one decretogram (P4).
- **Recording is an optional layer** in `packages/cel`, and a chronolexogram
  does not repeat the law (RFC-046, Proposed). The chronicle only grows (P13).
  The code still refuses a second decision on one submission and a second
  replacement. RFC-046 §4 (revised December 2026) drops both and has the cell
  refuse only on integrity, as SB asks (P21); a receipt is always recorded,
  with what did not fit. Not built yet. A decision is explained by taking it
  again.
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
  asks, and a question by day reads up to the last number of that day.
  `recorded_on` still serves as the day of receipt and of making known. A
  moment that counts in law sits in the entry as content (`moment`, from
  `produces.moment`), which agrees with P14.
  The corpus has no time of knowledge: a version carries `valid_from` and
  `publication_date`, and nothing orders the versions as they became known
  (compare P27).
- **One chronicle per cell.** `packages/cel` keeps one, and the open-questions
  page says the cell "falls short of the paper here" (P8). What bounds a
  chronicle and how a decision reads across two is undecided; SB's answers are
  P18 and P22.
- **A reduction is rulework, and a cell declares its answers** (built; RFC-046
  §7, Proposed). Only a reduction reads a chronicle, and it never calls a
  reduction of another cell (P9). In the code the cell, not the asker, writes
  the reduction. RFC-046 §7 (revised December 2026) moves it to the asker, as
  SB does (P19): published rulework of the asker, run in the keeper's cell,
  with `answers` kept as a convenience. Not built yet.
- **`EXECUTOGRAM` is wider than SB's executogram.** It records any fact an
  article requires (RFC-051) and the receipt of a copy (RFC-053). SB keeps
  executogram for fulfilment and calls a receipt an observogram (P16). The
  entry names its cell, not the human, role and party behind it (P17);
  RFC-046 §5 asks for all three and a signature by the cell, not built yet.
- **One question goes to one cell; the engine never merges answers** (RFC-046
  §9). Synthesis happens in the asking article of law or policy (P11).
- **Using another cell's answer needs a legal basis** (RFC-046 §9, Proposed).
  PP only says that parties use the information they need "en daar recht op
  hebben" (PP, *Chronolexografie: adequaat digitaal vastleggen van de
  rechtstoestand*). SB adds that whether someone may use a recording "hangt
  niet van de techniek af maar van de wet" (§3.8).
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

## Checking a design

Ask each question of every step that records or reads. A "yes" on a row that
names a principle means the design departs from the papers. That may be fine,
but then an RFC says so. The last rows point to where the papers are silent.

| Question | Principle |
|---|---|
| Does one act land in more than one chronicle, or in more than one cell? | P1, P4, P5 |
| Must two records succeed or fail together while they are separate recordings? | P4 |
| Does any part write in the chronicle of a cell that belongs to another actor? | P5, P6, P7 |
| Does anything reduce, filter or aggregate a chronicle outside the cell that holds it? | P6, P9 |
| Does an outcome depend on the order of records in different chronicles, without a repertorium that someone keeps? | P8, P22 |
| Are chronicles divided per person, per case or per law? | P18 |
| Does a record store a resulting state ("woont op") where it should store who did what? | P2, P3 |
| Does one record hold both the receipt of something and the decision on it? | P16 |
| Does a correction change or remove an existing record, or record a changed world as a correction? | P13, P15 |
| Does a date in law serve as a time axis, rather than as content a reduction picks? | P14 |
| Does a record lack the human, the role and the party that made it? | P17 |
| Does a type of record have optional fields, or a name from the sender's side? | P24 |
| Does a cell combine answers from other cells into its own answer? | P11 |
| Does a cell keep a copy of another cell's fact without recording when and from which version it took it? | P12 |
| Does the answer to a question rely on facts the answering cell does not hold? | P10 |
| Is a reduction's outcome used as if it were a decision, without a recorded decision? | P23 |
| Does a decision fail to say which answers it used, from which chronicle, with which reduction version, parameters and last sequence number? | P20 |
| Does the cell refuse a recording that its recorder is competent to make, where citing sources and warning would do? | P21 |
| Does the asker get to see parts of a record it has no right to, or is a record split to hide them? | P25 |
| Does the design need a notification, a subscription, an intended decision, or a way to hand over a chronicle? | open in the papers; check `open-questions.md` |
| Does it need a copy between cells, or a message other than a question? | partly in SB (P12, §8.2); RFC-053, RFC-061 |

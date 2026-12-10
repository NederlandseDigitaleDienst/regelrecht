---
name: chronolexografie-paper
description: Summary of the Chronolexografie position paper (v2.0.0, 11 December 2025) as rules with literal quotes, so a design can be checked against it before it is built. Use when designing or reviewing a cell, a chronicle (kroniek), a reduction, a lexostatus, how RegelHet stores records or commits them, or an exchange between cells such as a copy (afschrift) or a receipt; and when someone asks "what does the paper say about this?" or "wat zegt de paper hierover?".
---

# The Chronolexografie position paper

Based on **v2.0.0 (11 December 2025)** of
[Chronolexografie: adequaat digitaal vastleggen van de rechtstoestand](https://chronolexografie.nl/position-paper/),
read on 9 December 2026. One section also draws on a second page of the same
site, [Het Informatieverwerkingspatroon van Chronolexografie](https://chronolexografie.nl/informatieverwerkingspatroon/)
(v0.2.0, 12 November 2025), and says so where it does.

The paper is published work, edited by Timen Olthof and Marc van Andel in the
Denktank Achterkant van de Overheid. It is frozen in the sense of "Published
papers are frozen" in `AGENTS.md`: nobody adjusts it to match the code. When
regelrecht goes further than the paper, or departs from it, that is recorded in
an RFC or on a docs page. When a new version of the paper appears, update this
skill: the version line above, the quotes, and the date you read it.

Longer quotes, all research topics in full, and the excerpts from the second
page are in `reference.md` next to this file.

## How to use this

1. Name the step you are designing in one sentence: who records what, in which
   cell, and who reads it later.
2. Run the checklist at the end. Each question points at a principle.
3. Where the design needs something the paper does not cover, look under
   "What the paper leaves open" and "Where regelrecht goes further or
   departs". If regelrecht has not decided it yet, check
   `docs/src/content/docs/concepts/chronolexography/open-questions.md` before
   you invent an answer.
4. Quote the paper literally, in Dutch, with the section name. Do not
   paraphrase a quote into something the paper does not say.

## Terms

The paper's terms, with the regelrecht name where it differs. The mapping is
from RFC-022 §2 and the concept page
`docs/src/content/docs/concepts/chronolexography/index.md`.

| Paper | What it is in the paper | In regelrecht |
|---|---|---|
| chronolexogram | an elementary, self-consistent element of recording: one act or decision in time | an entry in the chronicle: a submission, a decision or an executogram (`kind`, `recorded_on`); lexograms are rulework versions, see the next row |
| lexogram | a recording of a (possible, future) change in legislation | a rulework version; RFC-022 (Draft) calls the corpus "the lexogram store" |
| decretogram | a recording of a concrete decision or beschikking | a decision entry (`BESCHIKKING`; `UITSPRAAK` by analogy, since RFC-053 holds that a judgment is not a besluit) |
| executogram | a recording of actual delivery or settlement | `EXECUTOGRAM`: a fact an article `requires` (RFC-051) |
| chronolexocel, cel | the domain where chronolexograms are made, kept and processed | `Cell` in `packages/cel`; a directory with `cel.yaml` |
| chronolexokroniek, kroniek | a function of the cell that keeps chronolexograms on its own time axis | chronicle; a `Cell` holds one |
| chronolexoreductie, reductie | reuse of facts later, inside the cell, into a lexostatus | a rulework with `regulatory_layer: REDUCTIE` (RFC-048) |
| lexostatus | the legal state from the requested perspective, on the facts known in that cell | a named answer of a cell, listed under `answers` in `cel.yaml` |
| chronolexosynthese, synthese | combining several lexostatussen from several cells | what the asking article of law or policy does with the answers (RFC-048 §4) |
| chronolexosfeer | the set of cells | `sphere`, the cells a cell knows (RFC-061) |

The paper has no term for `competent_authority` or for a security context.
RFC-022 §2 keeps both as separate axes beside the cell.

## Principles

Each rule quotes the paper. The section name is the heading on the page.

**P1. One recording, one chronolexogram.**
"Elke vastlegging gebeurt dus in exact één chronolexogram."
(*Het chronolexogram*)

**P2. A recording says who established what, and when.** It is true from the
perspective of the process that made it, and it does not state the world as it
is.
"Geproduceerde feiten zijn dus niet van de vorm “Lotje woont met ingang van 2
april op adres Lindelaan 5” maar van de vorm “Op 3 april heeft de
gemeente-ambtenaar vastgesteld dat diezelfde dag door Lotje aangifte is gedaan
van het feit dat zij per 2 april is verhuisd naar Lindelaan 5”."
(*Het chronolexogram*)

**P3. Record the conclusion, not the resulting state.**
"In plaats van het vastleggen van resulterende toestanden (na reductie),
registreert chronolexografie de conclusies die in bedrijfsprocessen worden
getrokken." (*Waarom Chronolexografie*, Precieze vastlegging van
ontstaanscontext)

**P4. Atomic only within one chronolexogram.** What must succeed or fail
together is one chronolexogram.
"Wat tegelijkertijd ontstaat wordt samen vastgelegd als één chronolexogram.
Dit voorkomt multirealiteit binnen één registratieproces."
(*Waarom Chronolexografie*, Transactionele consistentie)
The paper offers no transaction across chronolexograms or cells. One recording
may update several chronicles of its own cell: "Binnen deze cel worden dan de
juiste betreffende kronieken bijgewerkt." (*Totaaloverzicht van de
informatieflow*)

**P5. A chronolexogram belongs to exactly one cell.**
"Elk chronolexogram wordt in een specifiek domein gecreëerd (tot feit gemaakt)
en daar ook opgeslagen." (*Cel & Kroniek*)

**P6. No processing outside the cell.**
"Op geen enkele wijze is bewerking hiervan buiten de cel mogelijk."
(*Cel & Kroniek*)

**P7. Each actor keeps its own facts in its own cell.**
"Elke actor houdt eigen feiten bij in een eigen cel, wat zorgt voor unieke,
canonieke en contextuele vastlegging."
(*Waarom Chronolexografie*, Onafhankelijke registratie door actoren)

**P8. No order across chronicles.** A cell may keep several chronicles, each
with its own time axis.
"Een chronolexocel kan één of meerdere chronolexokronieken beheren" and
"chronolexogrammen binnen een chronolexokroniek kennen een gedefinieerde
ordening, maar die ordening bestaat niet over kronieken heen."
(*Cel & Kroniek*)

**P9. Reduction always happens in the cell that holds the chronolexograms.**
"Reductie vindt altijd plaats ín de cel waar de betreffende chronolexogrammen
zijn vastgelegd, op verzoek van een businessproces dat hiervoor een verzoek
indient bij de betreffende cel." (*Reductie & Lexostatus*)

**P10. A question to a cell gives a lexostatus.** The answer reflects only
what that cell knows, from the perspective that was asked for.
"De cel zoekt (filtert) vervolgens uit alle vastgelegde chronolexogrammen de
relevante op en combineert deze via een afleidingsproces tot een lexostatus
[...], oftewel de rechtstoestand zoals gezien vanuit een bepaald (namelijk:
het gevraagde) perspectief, op basis van de in die cel bekende feiten."
(*Reductie & Lexostatus*)

**P11. Synthesis is done by the one who asks.** A cell's answer (its
lexostatus) holds only its own facts; the asking process combines answers from
several cells.
"Waar reductie maximaal de reductie binnen één cel kan bieden, is er vaak meer
analyse nodig." (*Chronolexosfeer & Synthese*) and "Synthese gebeurt bij de
afnemer, niet bij de bron, wat de autonomie van registrerende partijen
waarborgt." (*Waarom Chronolexografie*, Onafhankelijke registratie door
actoren)

**P12. Ask the source; do not keep a copy.**
"Er ontstaat geen datadubbeling omdat altijd de bron wordt geraadpleegd."
(*Waarom Chronolexografie*, Onafhankelijke registratie door actoren)

**P13. Facts are never removed.** A correction is a new recording.
"Feiten worden nooit verwijderd, ook niet bij correcties."
(*Waarom Chronolexografie*, Historische integriteit en betrouwbaarheid)

## What the paper leaves open

The paper calls itself "een eerste minimale uitwerking van het concept
Chronolexografie, waarin veel implicaties en details bewust onbelicht blijven"
(*Verder onderzoek*). It lists seven research topics; the full text of each is
in `reference.md`. The ones a cell design runs into most:

- **Notifications and subscriptions.** "Zijn er notificaties of abonnementen
  nodig voor tijdige kennisgeving van veranderingen en hoe organiseert een
  chronolexosfeer zichzelf?"
- **Contradictions and intended decisions.** "Welke strategieën zijn effectief
  voor het detecteren en oplossen van tegenstrijdige chronolexogrammen en zijn
  ‘voorgenomen’ besluiten reeds besluiten?"
- **Reuse in another cell.** "Onderzoek naar patronen waarmee informatie uit
  één cel veilig kan worden hergebruikt in een andere cel, inclusief
  mechanismen voor digitale equivalenten van inschrijving in (openbare)
  registers."
- **Contracts between cells.** "kunnen Consumer Driven Contracts een geschikte
  methode zijn voor afstemming tussen cellen?"
- **How chronicles are ordered.** "Op welke manier worden chronolexogrammen
  geordend in kronieken en hoe kan het verschil tussen chronolexoreductie en
  chronolexosynthese in de praktijk hanteerbaar worden gemaakt?"
- **Types.** "Is deze indeling exclusief of zijn er andere relevante
  typeringen?"

The paper does not treat these at all, so it cannot settle a design about them:

- copies (afschriften) of a record sent to another cell, and their receipt;
- messages between cells other than the request for a lexostatus (the
  research topic on notifications only asks whether they are needed);
- making a decision known (bekendmaking);
- one cell writing in the chronicle of another (not addressed directly; P5 to
  P7 point against it);
- how a reduction or a time axis uses a date in law. The example under P2
  records one inside the recording ("per 2 april"), beside the day it was
  established, and the paper goes no further;
- keys, signatures, transport and authorization (RFC-022 §2: "The paper has no
  security model at all").

## Where regelrecht goes further or departs

Only what the RFCs and docs pages say. Status as in their frontmatter on 9
December 2026.

- **Cell, competence and security are three axes** (RFC-022 §2, Draft). The
  cell is the paper's containment and autonomy domain "and nothing more";
  `competent_authority` and the security context sit beside it. One actor may
  keep several cells.
- **Each stage of a decision is its own decretogram** (RFC-022 §1.2, Draft),
  following P1, while elements that arise together stay one decretogram (P4).
- **Recording is an optional layer** in `packages/cel`, and a chronolexogram
  does not repeat the law (RFC-046, Proposed). The chronicle only grows (P13).
  RFC-046 adds rules the paper does not have: one submission gets one decision,
  and a decision is replaced at most once ("the Awb has no such rule, and this
  RFC adds it"). A decision is explained by taking it again.
- **One chronicle per cell.** `packages/cel` keeps one, and the open-questions
  page says the cell "falls short of the paper here" (P8). What bounds a
  chronicle and how a decision reads across two is undecided.
- **A reduction is rulework, and a cell declares its answers** (RFC-048,
  Proposed). Declaring a catalogue is "a RegelRecht addition (RFC-022 §4.1). In
  the paper a cell reduces when asked and declares nothing in advance." Only a
  reduction reads a chronicle, and it never calls a reduction of another cell
  (P9).
- **One question goes to one cell; the engine never merges answers** (RFC-048
  §4). Synthesis happens in the asking article of law or policy (P11).
- **Using another cell's answer needs a legal basis** (RFC-056, Proposed).
  The paper only says that parties use the information they need "en daar
  recht op hebben" (*Chronolexografie: adequaat digitaal vastleggen van de
  rechtstoestand*).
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

The open questions that touch the paper most directly: a second date for the
moment that counts in law, several chronicles per cell, checking a copy at its
source, who fixes the name of an answer (the paper's Consumer Driven
Contracts), and one question to several cells of a category. All are in
`docs/src/content/docs/concepts/chronolexography/open-questions.md`.

## Checking a design

Ask each question of every step that records or reads. A "yes" on a row that
names a principle means the design departs from the paper. That may be fine,
but then an RFC says so. The last three rows point to where the paper is
silent.

| Question | Principle |
|---|---|
| Does this step write in more than one cell? (Several chronicles of one cell is allowed.) | P5 |
| Must two records succeed or fail together while they are separate chronolexograms? | P4 |
| Does any part write in the chronicle of a cell that belongs to another actor? | P5, P6, P7 |
| Does anything reduce, filter or aggregate a chronicle outside the cell that holds it? | P6, P9 |
| Does an outcome depend on the order of records in different chronicles, or in different cells? | P8 |
| Does a record store a resulting state ("woont op") where it should store who established what? | P2, P3 |
| Does a correction change or remove an existing record? | P13 |
| Does a cell combine answers from other cells into its own answer? | P11 |
| Does a cell keep a copy of another cell's fact where it could ask that cell? | P12 |
| Does the answer to a question rely on facts the answering cell does not hold? | P10 |
| Does the design need a notification, a subscription, or a rule for contradicting records? | open in the paper; check `open-questions.md` |
| Does it need a copy, a receipt or a bekendmaking? | not in the paper; RFC-053, RFC-061 |
| Does a reduction or an ordering rest on a date in law rather than the moment of recording? | not settled in the paper; open question on a second date |

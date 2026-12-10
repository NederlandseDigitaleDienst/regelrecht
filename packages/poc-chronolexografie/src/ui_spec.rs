//! What the poc reads from the UI spec of a source (`ui_spec.yaml` at the
//! root of the source, the file its manifest names): per field of the
//! application, how the form fills and shows it ([`UiSpec`]), and the views
//! the authority sees beside each of its decisions ([`Weergave`]).
//!
//! A UI spec is a register of elements, each with what a screen shows, asks
//! and fills, and on what grounds. It comes in two forms:
//!
//! - per field: `elements`, each with `fields`, and a field the form
//!   prefills carries `fill: {from: <source>}`;
//! - the older form: `elementen`, each with a map `prefill` from field to
//!   source.
//!
//! In the per-field form a field says more about the application form:
//!
//! - `fill: {from: <source>}`: the form prefills it, and the applicant may
//!   change it;
//! - `fill: {by: system}`: the system fills it and the applicant does not
//!   type it ([`Systeemvulling`]). Without more, the login fills it, with the
//!   claim of that name; with `login: <claim>` the login fills it with that
//!   claim, such as the name. With `from: <source>` the cell computes it, as
//!   a prefill, and `parameters` may give the source what the system knows
//!   of the submission under the names of its parameters
//!   (`{datum_indiening: date}`). With `value` it is that value; with
//!   `submission: date` it is the day the form submits on, with
//!   `submission: requested_decision` the article whose decision the
//!   application asks for (`requests`), and with `submission: login_method`
//!   the means the applicant logged in with ([`Indieningsgegeven`]);
//! - `visibility: hidden`: the form does not show it. It still submits what
//!   fills it. `visibility: shown` on a field the system fills shows it
//!   without letting the applicant change it.
//!
//! What a field says counts over every element, as a prefill does, so an
//! element of another screen that names a field of the application says it
//! for the form too.
//!
//! A field of the per-field form may also carry `answer: {from: <source>,
//! decision: <parameter>}`: the element then shows, beside each decision of
//! the case's cell, what the cell answers for that source, with the id of the
//! decision as the parameter `decision`. The fields of such an element that
//! it asks (`visibility: asked`) are what the authority gives those sources
//! besides, such as a rate of interest no regelwerk holds. Such an element
//! is no part of the application form, so its `visibility` and `by` say
//! nothing about it.
//!
//! A field may also say how a screen names it: `label`, the name of the
//! field on a screen, `help`, a line under it, and `group`, the heading of
//! the group it stands in ([`Veldtekst`]). Those are the texts of the form,
//! which speaks to whoever fills it in. A screen that shows a recorded
//! submission speaks to someone else, or about the past: the applicant's own
//! dossier, the authority's work queue and chronicle. Under `record` a field
//! gives the same three texts for those screens ([`Stuktekst`]); a key it
//! leaves out falls back on the form's. `summary: true` there puts the field
//! among the few such a screen shows first, before the rest of the record;
//! `hidden: true` there leaves it off such a screen, while the record keeps
//! it, as for a technical value or a table the authority fetched itself.
//! `when_true` and `when_false` there name a yes-or-no value in words, such
//! as "aangevraagd" for a card that was asked for, where a bare "ja" would
//! leave the reader to work out what it answers. The same two keys on the
//! field itself name the answers on a form, such as the findings a decider
//! gives ("Onderzoek nodig" rather than "nee"); a record falls back on them. Without them a screen names the
//! field after the regelwerk. They count by field name over every element
//! and every form, so the same field is named the same on the application,
//! the objection and the decision; two elements that name one field
//! differently are refused. The order the fields are named in, over the
//! elements, is the order a screen shows them in ([`UiSpec::volgorde`]); a
//! field the UI spec does not name follows, in the order of the law.
//!
//! A field may name itself differently on one form, or one kind of form
//! (`on_form`, [`Formuliertekst`]): `on_form: {decision: {label: ...}}` for
//! every decision, or with the article of a form as the key for that form
//! alone. The same field may be a statement of the applicant on the
//! application and a finding of the authority on a decision.
//!
//! A yes-or-no of the applicant may carry `widget: checkbox`: the form draws
//! one checkbox for it, also where the law lets it be empty and with a help
//! line under it, unchecked to start with whatever a source prefills, and
//! unchecked it sends no ([`Veldtekst::widget`]). Its label is a statement
//! ("Ik heb een zorgverzekering"). With `widget: choice` the form asks it as
//! a question with the answers yes and no, neither chosen to start with; a
//! third answer, none given, only where the law lets it be empty.
//!
//! A field the form prefills from a source may carry `confirm_prefill`: the
//! applicant confirms the prefill with an unchecked checkbox, or gives the
//! field anew ([`Bevestigvoorinvulling`]). With `checked: true` the checkbox
//! starts checked, and unchecked the fields start with the prefill, to
//! change.
//!
//! A field the applicant types may carry `check`: the form shows, under the
//! field, what a rule says of what the form holds now, as a message that
//! warns but never stops a submission ([`Controle`]). `from` names the rule's
//! output, `<regelwerk>#<article>#<output>`, which the form computes again
//! as the applicant types, as it does what the system fills; `messages`
//! gives per value of that output a `tone` (`success`, `info`, `warning` or
//! `error`) and a `text`, with `{field}` for a value of the form; `pending`
//! is the text while the output has no value yet. A value without a message
//! shows none. A field the system fills or the form hides is no question, so
//! a check on it is refused, as is a source that is no output reference.
//!
//! A field the applicant types may carry `required: true`: the form does not
//! submit without it. That is the screen's own demand, not the law's. A law
//! that lets a field be empty does so because a submission can be incomplete
//! (on paper you can forget the address, and Awb 4:5 says what follows), and
//! the regelwerk keeps that. A screen tells the applicant at once what is
//! missing, so it need not take an incomplete one in. A field the system
//! fills or the form hides has nothing for the applicant to give, so
//! `required` on it is refused. It counts over every element, as `parts` does.
//!
//! A field may carry `display_name: true`: its value names the applicant on
//! a list, such as the work queue ([`UiSpec::weergavenaam`]), where the login
//! does not give the name, as for a name the authority fills from a register.
//! One field at most; without it a screen takes the field the login fills
//! with the name.
//!
//! An element may carry `intro`, the opening sentence of the case's
//! application form, with `{field}` for the value of a field of the form,
//! such as `U vraagt subsidie aan voor {jaar}.` ([`UiSpec::aanhef`]). One
//! text at most over every element; a generic element passes it on to the
//! element that builds on it.
//!
//! An element may carry `decision_flow: direct`: the screen prepares and
//! takes a decision on one screen, with the words of `confirm` as a line
//! above its one button and no dialog ([`UiSpec::besluit_direct`]). Without
//! it, or with `steps`, the screen keeps its pages.
//!
//! An element may carry `confirm`: before a decision is recorded, the screen
//! asks whether the decider is sure, with a summary of what the decision
//! rests on ([`UiSpec::bevestiging`]). `confirm: true` asks it in the
//! screen's own words; `title`, `text` (with `{field}` for a value), `confirm`
//! and `cancel` under it give the question, the line under it and the two
//! buttons. Without it a decision is recorded in one click.
//!
//! A field of the form may carry `visible_when: {field: <name>, equals:
//! <value>}`: the form shows it only while that other field holds that value
//! ([`UiSpec::voorwaarden`]), such as the name on an account only when the
//! account is not the applicant's own. While it does not show, `required`
//! does not hold for it and the form does not send it. A field the system
//! fills or the UI spec hides shows on no condition, so it is refused there.
//!
//! A finding of a decision may carry `ask_when: {field: <name>, equals:
//! <value>}`: the screen on which a decision is taken asks it while that
//! field of the submission decided on holds that value
//! ([`UiSpec::vraag_als`]), such as whether a proof of identity was seen,
//! only for an application that came in on paper. It is for a finding the
//! decision can do without, such as a term with a default on an article the
//! decision reads: the engine misses no judgement on it, so the form would
//! never ask it. While the condition does not hold, the screen neither asks
//! nor sends it. It is a key of its own beside `visible_when`: that one
//! narrows a question of a form on what the same form holds, this one adds
//! a question to a decision on what another record, the submission, holds.
//! A finding the system fills or the UI spec hides is not asked, so the
//! key is refused there, as on a field that also carries `visible_when` and
//! on a condition that names a finding asked on a condition itself. Whether
//! the submission has the field and the decision takes the finding, only
//! the law says: loading a source refuses a case on one that does not
//! ([`crate::kern::vragen_zonder_grond`]).
//!
//! An element may carry `deadline: <outcome>`: the outcome that holds the last
//! day to decide on a submission, such as the end of the term of Awb 4:13
//! ([`UiSpec::uiterste_datum`]). The screen on which a decision is taken names
//! that day and today in its heading, and the page after a submission names it
//! beside the decision still to come. One outcome at most over every element.
//!
//! An element may carry `known_first: true`: the application form shows what
//! is already known (what the system fills and what a source prefills) above
//! its questions, one list per `group` ([`UiSpec::bekend_eerst`]). Without it
//! that list stands under the questions, as before.
//!
//! A field the form prefills from a source may carry `edit_with: [<field>,
//! ...]`: the form shows it and those fields together among what is known,
//! with one button that opens them all as inputs, holding the prefill
//! ([`UiSpec::samen_aanpassen`]). Each must be a field the form prefills from
//! a source and shows as known: not hidden, not confirmed with a checkbox
//! (`confirm_prefill`), not a checkbox itself. A field in two sets is
//! refused.
//!
//! An element may carry `queue_search: true`: the work queue of the back
//! office offers a search field and a filter on the applicant's name and on
//! the status of a row, kept in the address ([`UiSpec::werkvoorraad_zoeken`]).
//! Without it the work queue shows its lists as before.
//!
//! An element may carry `chronicle_filter: true`: the chronicle of the back
//! office offers a search field and a filter on the kind of a record and on
//! the article it rests on, and names that article on each record as a filter
//! ([`UiSpec::kroniek_filter`]).
//!
//! An element may carry `decide_list`: the work queue has a list Te beslissen
//! for whoever decides, with the submissions an employee put before the
//! decider, each to decide on or to send back with a reason
//! ([`Beslislijst`]). With `{sample: <percent>}` the list marks that share of
//! them as in the sample, drawn from the submission's id. Nothing is decided
//! without a person.
//!
//! An element may carry `paper_intake`: an employee enters in the back
//! office an application that came in on paper, on behalf of the applicant
//! and on the day it was received ([`PapierenInvoer`]). With `{field:
//! <field>, value: <value>}` that field of the application holds `value`
//! instead of what the system fills in it otherwise, so the application
//! says by which channel it came in. With `typed: [<field>, ...]` beside
//! those two, the employee may type those fields over from the paper form:
//! fields the system fills otherwise, such as one it derives from a
//! register, which the paper form holds as the applicant wrote it. What the
//! employee types goes in the application instead of what the system would
//! fill; left empty, the system fills it as before. Each must be a field
//! the system fills, and neither the channel's field nor the field the
//! login fills with who applies.
//!
//! An element may carry `assist`: an invulhulp, a row of screens that each
//! ask the inputs of one article and show what the engine makes of them,
//! with the output of one screen as the input of a later one; it records
//! nothing ([`invulhulp`]).
//!
//! An element may carry `notes: true`: employees keep notes beside a
//! submission, with who wrote each and when, seen only by employees
//! ([`UiSpec::notities`]). A note is no fact of the law, and no decision rests
//! on it, so the server keeps notes beside the chronicle, not in it.
//!
//! An element may carry `motivation`: the finding that holds the
//! motivation of a decision (`field`), a standard text per outcome
//! (`templates`, with `{field}` for a value) that the screen puts before what
//! the decider adds, and the outcomes on which the decider must add something
//! (`required_on`), such as a refusal ([`Motivering`]).
//!
//! A message to the citizen is no element of the UI spec. An element with
//! `letter`, the form of before, is refused, so a letter element does not
//! stand unread.
//!
//! An element may also show a table: `table: {rows: {field: <name>}}` (an
//! array of records the submission holds), `{outcome: <name>}` (an array its
//! article gives on the records as they are now) or `{fact:
//! <regelwerk>#<article>#<fact>}` (every record of that fact; with
//! `submission: {<key of a row>: <field of the submission>}` only the records
//! whose key equals that field of the submission, such as the records about
//! the applicant; with `each: <field>` a row per item of the list of records
//! that field of the fact holds, the item's keys as columns beside the
//! record's), with `columns`
//! (the keys of a row, each with a `label`, and `link: true` where a web
//! address in it is a link) and `provenance` (the records of
//! a fact of another cell a row comes from, matched on the keys of `match`),
//! and the element's `role` ([`Tabel`]). A screen shows it beside the
//! submission, with per row where it comes from: which cell, which record,
//! on which day.
//!
//! A column may take its value from another record (`lookup`,
//! [`TableLookup`]).
//!
//! An element of the role `gegevensbeheerder` with a table of the records of
//! a fact may add `edit`: that role keeps those records, the executor's own
//! data, by recording the fact anew ([`gegevensbeheer`]).
//!
//! Beside its elements a UI spec may say where a screen links an article of
//! a regelwerk (`law_links`, at the top of a document): per regelwerk an
//! address with `{law}` and `{article}`, and the surfaces that show the link
//! (`surfaces`: `backoffice`, `burger`; without it the back office alone, as
//! a citizen has no login to an editor) ([`Wetlink`]). A screen then makes
//! the name of such an article a link to that address, such as the article a
//! decision is taken under. A regelwerk the UI spec does not name gets no
//! link, nor does a reference to a regelwerk without an article. In a layered
//! UI spec every layer may name its own; one regelwerk twice is refused.
//!
//! The poc reads only those keys and leaves every other key to the register
//! and its own checks, so a register that grows a key does not stop a case
//! from loading. A source is `<regelwerk>#<article>#<output>`; what it gives
//! the cell computes when the form opens ([`crate::kern::voorinvullen`]).
//!
//! A UI spec that has neither list is refused. If it were read as empty, a
//! renamed key would turn every prefill off without a word. A UI spec that mixes the two
//! forms is refused too.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_yaml_ng::Value;

mod een_lopend;
mod gegevensbeheer;
mod invulhulp;
mod opzoeken;
mod stuktekst;
mod vorm;
pub use een_lopend::{EenLopend, NaBesluit};
pub use gegevensbeheer::{
    Beheertabel, Bevestigen, Document, KNOP_BEVESTIGEN, ROL_GEGEVENSBEHEERDER,
};
pub use invulhulp::{Invulhulp, Invulscherm, Schermsoort};
pub use opzoeken::TableLookup;
pub use vorm::Veldvorm;

/// The part of a UI spec the poc reads, in either form.
#[derive(Debug, Deserialize)]
struct Register {
    elements: Option<Vec<Element>>,
    elementen: Option<Vec<OldElement>>,
    /// Per regelwerk where a screen links an article of it ([`Wetlink`]).
    #[serde(default)]
    law_links: Vec<Wetlink>,
}

/// Where a screen links an article of the regelwerk `law` (`law_links`): the
/// address `url`, in which `{law}` stands for the id of the regelwerk and
/// `{article}` for the number of the article, and the surfaces that show
/// the link. A screen puts both in as one part of a path, encoded as an
/// editor's router does (so `4:13` stays `4:13` and `A 1` becomes `A%201`).
/// Without `surfaces` only the back office links: a citizen has no login to
/// an editor. An unknown key is refused, as in [`Fill`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wetlink {
    pub law: String,
    pub url: String,
    #[serde(default = "alleen_backoffice")]
    pub surfaces: Vec<Oppervlak>,
}

/// A side of the process that shows a link of [`Wetlink`], as the server
/// names its surfaces: the back office or the citizen's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Oppervlak {
    /// The employees of the authority.
    Backoffice,
    /// The applicant: a citizen or an organisation.
    Burger,
}

fn alleen_backoffice() -> Vec<Oppervlak> {
    vec![Oppervlak::Backoffice]
}

/// An element of the per-field form.
#[derive(Debug, Deserialize)]
struct Element {
    id: Option<Value>,
    /// The name of the element, as a view beside a decision is titled.
    element: Option<String>,
    #[serde(default)]
    fields: Vec<Field>,
    /// The key of the older form; present here, it is a mix-up.
    prefill: Option<IgnoredAny>,
    /// The letter element of before; present here, it is refused.
    letter: Option<IgnoredAny>,
    /// Set on an element that shows a table of records ([`Tabel`]).
    table: Option<TableOf>,
    /// Who sees the element, as the register names the role.
    role: Option<String>,
    /// The role of the generic element this one fills in, set when the
    /// layers merge ([`lagen`]): a screen tells the citizen's side by it.
    generic_role: Option<String>,
    /// The generic element this one fills in (`builds_on`); merged before
    /// anything else reads it ([`lagen`]).
    builds_on: Option<String>,
    /// The parts an element adds to its generic element, each with the
    /// fields it shows and the facts whose records it shows beside them.
    #[serde(default)]
    adds: Vec<Add>,
    /// The facts whose records the element shows as a table.
    #[serde(default)]
    facts: Vec<String>,
    /// The opening sentence of the case's application form, with `{field}`
    /// for the value of a field ([`UiSpec::aanhef`]).
    intro: Option<String>,
    /// Whether a decision asks a confirmation before it is recorded, and in
    /// which words ([`UiSpec::bevestiging`]).
    confirm: Option<Value>,
    /// How the screen takes a decision ([`UiSpec::besluit_direct`]):
    /// `direct` for one screen, `steps` or nothing for the pages as before.
    decision_flow: Option<String>,
    /// The standard motivation of a decision per outcome ([`Motivering`]).
    motivation: Option<Motivering>,
    /// The outcome that holds the last day to decide on a submission
    /// ([`UiSpec::uiterste_datum`]).
    deadline: Option<String>,
    /// Whether the work queue offers a search field and filters
    /// ([`UiSpec::werkvoorraad_zoeken`]).
    queue_search: Option<bool>,
    /// Whether the application form shows what is known above its
    /// questions ([`UiSpec::bekend_eerst`]).
    known_first: Option<bool>,
    /// Whether the chronicle offers a search field and filters
    /// ([`UiSpec::kroniek_filter`]).
    chronicle_filter: Option<bool>,
    /// Whether employees keep notes beside a submission
    /// ([`UiSpec::notities`]).
    notes: Option<bool>,
    /// Whether the work queue has a list Te beslissen, and the sample it
    /// marks ([`Beslislijst`]).
    decide_list: Option<Value>,
    /// Whether an employee enters an application received on paper, and
    /// what it says of its channel ([`PapierenInvoer`]).
    paper_intake: Option<Value>,
    /// Whether an applicant has one application at a time, and per which
    /// fields ([`EenLopend`]).
    single_open: Option<Value>,
    /// Per form the text of the row that names the article a record rests
    /// on ([`UiSpec::grondslag`]).
    record_ground: Option<Value>,
    /// A row of screens that helps fill in the inputs of articles, before
    /// anything is recorded ([`Invulhulp`]).
    assist: Option<Value>,
}

/// The route by which an employee enters an application that came in on
/// paper (`paper_intake` on an element): on behalf of the applicant, whom the
/// employee names, on the day it was received. `kanaal` is the field of the
/// application that says by which channel it came in, with the value it then
/// holds (`paper_intake: {field: <field>, value: <value>}`), instead of what
/// the system fills in it otherwise. With `paper_intake: true` the
/// application holds what it would hold otherwise. `overtypt` are the fields
/// the system fills otherwise that the employee may type over from the paper
/// form (`typed`): what the employee gives for one goes in the application,
/// and one left empty the system fills as before.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct PapierenInvoer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kanaal: Option<Kanaalveld>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overtypt: Vec<String>,
}

/// A field of the application with the value it holds when the application
/// came in by a channel other than the screen ([`PapierenInvoer`]).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Kanaalveld {
    pub veld: String,
    pub waarde: serde_json::Value,
}

/// `paper_intake` as the UI spec writes it, in its map form.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PaperIntake {
    field: String,
    value: Value,
    #[serde(default)]
    typed: Vec<String>,
}

/// The list Te beslissen in the work queue (`decide_list` on an element):
/// what an employee put before the decider (a note of the kind
/// `voorgelegd`), to decide on or to send back with a reason (`teruggestuurd`).
/// `steekproef` is the share, in percent, the list marks as in the sample
/// (`decide_list: {sample: <percent>}`); the screen draws it from the
/// submission's id, so a submission stays in or out. A mark is all it is:
/// nothing is decided without a person.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Beslislijst {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steekproef: Option<u8>,
}

/// `decide_list` as the UI spec writes it, in its map form.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DecideList {
    sample: Option<u8>,
}

/// The standard motivation of a decision (`motivation` on an element): the
/// finding that holds the motivation (`field`), per outcome a text the screen
/// puts in it before what the decider adds (`templates`, with `{field}` for a
/// value), and the outcomes on which the decider must add something
/// (`required_on`), such as a refusal (Awb 3:46). An outcome is `toekennen`
/// or `afwijzen` for an application, `besluit` for any other decision, or the
/// name of an output of the decision that is true, such as one that puts an
/// application aside; an output goes before the other three. An unknown key
/// is refused, as in [`Fill`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Motivering {
    pub field: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub templates: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_on: Vec<String>,
    /// The name of the field while a standard motivation applies; without
    /// it, "Aanvullende motivering".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The confirmation a screen asks before it records a decision (`confirm`):
/// its question (`title`), the line under it (`text`, with `{field}` for a
/// value the decision rests on) and its two buttons. A key left out keeps the
/// screen's own words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bevestiging {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The button that records the decision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
    /// The button that goes back without recording anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel: Option<String>,
}

/// A part an element adds (`adds`): its name, its place, the fields of the
/// element in it and the facts whose records it shows beside them. Other
/// keys, such as its `basis`, are left to the register.
#[derive(Debug, Deserialize)]
struct Add {
    part: Option<String>,
    place: Option<String>,
    #[serde(default)]
    fields: Vec<String>,
    #[serde(default)]
    facts: Vec<String>,
}

/// Where the rows of a table element come from (`table.rows`): one of
/// `field` (an array of records held by the submission, as a field or an
/// output), `outcome` (an array the submission's article gives on the
/// records as they are now) or `fact` (every record of a fact,
/// `<regelwerk>#<article>#<fact>`). An unknown key is refused, as in
/// [`Fill`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RowsOf {
    field: Option<String>,
    outcome: Option<String>,
    fact: Option<String>,
    /// With `fact`: the records whose key equals the field of the
    /// submission it names (`{<key of a row>: <field of the submission>}`).
    #[serde(default)]
    submission: BTreeMap<String, String>,
    /// With `fact`: the field of the fact that holds a list of records, a
    /// row per item ([`Tabel::elk`]).
    each: Option<String>,
}

/// A table element (`table`): its rows, its columns, and the records of
/// other cells a row comes from. An unknown key is refused.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TableOf {
    rows: RowsOf,
    #[serde(default)]
    columns: Vec<TableColumn>,
    #[serde(default)]
    provenance: Vec<TableProvenance>,
    group: Option<TableGroup>,
    label: Option<String>,
    help: Option<String>,
}

/// A table of the executor's data shown per group of rows (`group` under
/// `table`, on an element with `edit`): the rows that hold the same values
/// on `by` stand together, with the columns of `columns` once per group, on
/// the left, and the other columns per row beside them.
///
/// ```yaml
/// table:
///   rows: {fact: 'regeling_x#4#koppeling_vastgelegd'}
///   columns: [{name: lid}, {name: naam}, {name: lijst}, {name: gebied}]
///   group: {by: [lid], columns: [lid, naam], first: {lid: 'L-1'}, page: 50}
/// ```
///
/// Without `columns` the group shows the columns named under `by`. `first`
/// puts the group with those values on top; `page` is how many groups show
/// before "Toon meer" (50 without it).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableGroup {
    /// The fields of a row that make its group.
    pub by: Vec<String>,
    /// The columns shown once per group; those of `by` without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// The group that comes first: per field of `by` its value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub first: BTreeMap<String, Scalar>,
    /// How many groups show before the screen asks to show more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}

/// A plain value in the UI spec: a text, a whole number or yes/no.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Number(i64),
    Text(String),
}

impl TableGroup {
    /// Why this grouping cannot be read as one for the table `naam` with
    /// `kolommen`, if so.
    fn controleer(&self, naam: &str, kolommen: &[TableColumn]) -> Result<(), String> {
        let leeg = |v: &[String]| v.iter().any(|s| s.trim().is_empty());
        let dubbel = |v: &[String]| {
            let mut gezien = std::collections::BTreeSet::new();
            v.iter().any(|s| !gezien.insert(s))
        };
        if self.by.is_empty() || leeg(&self.by) || dubbel(&self.by) {
            return Err(format!(
                "the UI spec: the table '{naam}' groups its rows (`group`) on no field, an \
                 empty one or one twice (`by`)"
            ));
        }
        if leeg(&self.columns) || dubbel(&self.columns) {
            return Err(format!(
                "the UI spec: the table '{naam}' names an empty column or one twice under \
                 `group.columns`"
            ));
        }
        let links = if self.columns.is_empty() {
            &self.by
        } else {
            &self.columns
        };
        if let Some(k) = links
            .iter()
            .find(|k| !kolommen.iter().any(|c| &c.name == *k))
        {
            return Err(format!(
                "the UI spec: the table '{naam}' shows '{k}' once per group (`group`), which \
                 is no column of it (`columns`)"
            ));
        }
        if links.len() == kolommen.len() {
            return Err(format!(
                "the UI spec: the table '{naam}' puts every column in the group (`group`); \
                 leave at least one column for the rows"
            ));
        }
        if let Some(k) = self.first.keys().find(|k| !self.by.contains(k)) {
            return Err(format!(
                "the UI spec: the table '{naam}' puts a group first on '{k}' (`group.first`), \
                 which is no field it groups on (`by`)"
            ));
        }
        if self.page == Some(0) {
            return Err(format!(
                "the UI spec: the table '{naam}' shows no group at a time (`group.page: 0`)"
            ));
        }
        Ok(())
    }
}

/// A column of a table element: the key in a row, its heading, and whether
/// a web address in it is a link (`link: true`). Without `link` it is text:
/// a value in a row may come from what an applicant typed, also through a
/// fact a policy recorded from the application, and a link in it would reach
/// an employee as if the case put it there. So mark a column `link` only
/// when none of its sources is a submission, nor a fact a policy records
/// with fields of one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableColumn {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Whether a web address in the column is a link (`link: true`), or the
    /// value itself links to the address another field of the row holds
    /// (`link: {url: <field>}`, [`ColumnLink`]).
    #[serde(default, skip_serializing_if = "ColumnLink::is_off")]
    pub link: ColumnLink,
    /// For a column that holds a list of records: the keys of an item, each
    /// with its `label`, as a cell lists the items one under the other.
    /// Without it a cell lists the values alone, never a key's name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<TableColumn>,
    /// The value comes from another record, not from the row itself
    /// ([`TableLookup`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<TableLookup>,
}

/// What `link` on a column says: yes or no, for a web address the column
/// itself holds; or where the address is that its value links to.
///
/// ```yaml
/// columns:
///   - {name: bron, link: true}
///   - {name: lijst, label: Lijst, link: {url: bron_url, title: bron_omschrijving}}
/// ```
///
/// With `url` the value of the column is the text of the link, and the
/// address is what the field `url` of the same row holds: a field of the
/// fact of the rows, which need not be a column. `title` names the field
/// that says what the address leads to. Only a table of the records of a
/// fact has such a column. A screen links only an `http(s)` address.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(untagged)]
pub enum ColumnLink {
    Flag(bool),
    To(LinkTo),
}

/// The fields of a row that hold the address a column links to and what
/// that address leads to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkTo {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Default for ColumnLink {
    fn default() -> Self {
        Self::Flag(false)
    }
}

impl ColumnLink {
    /// Whether the column says nothing of links.
    pub fn is_off(&self) -> bool {
        *self == Self::Flag(false)
    }

    /// Where the address is the value links to, if the column says so.
    pub fn to(&self) -> Option<&LinkTo> {
        match self {
            Self::To(to) => Some(to),
            Self::Flag(_) => None,
        }
    }
}

/// Where a row of a table comes from besides the record that holds it: the
/// records of `fact` whose fields equal the row on the keys of `match`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableProvenance {
    pub fact: String,
    #[serde(rename = "match", default)]
    pub on: Vec<String>,
}

/// A field of an element; the poc reads only how the form fills and shows
/// it. A field without a name is left to the register, unless it says what
/// fills it (`from`, `value` or `submission`).
#[derive(Debug, Deserialize)]
struct Field {
    name: Option<String>,
    fill: Option<Fill>,
    visibility: Option<String>,
    answer: Option<Answer>,
    label: Option<String>,
    help: Option<String>,
    group: Option<String>,
    when_true: Option<String>,
    when_false: Option<String>,
    record: Option<Record>,
    parts: Option<Vec<Part>>,
    /// How many lines a text field shows ([`Veldtekst::lines`]).
    lines: Option<u8>,
    #[serde(default)]
    required: bool,
    editable: Option<bool>,
    to_build: Option<IgnoredAny>,
    /// Whether the field's value names the applicant on a list, such as the
    /// work queue ([`UiSpec::weergavenaam`]).
    #[serde(default)]
    display_name: bool,
    /// The form shows the field only while another field holds a value
    /// ([`Voorwaarde`]).
    visible_when: Option<Voorwaarde>,
    /// The screen on which a decision is taken asks the finding while a
    /// field of the submission holds a value ([`UiSpec::vraag_als`]).
    ask_when: Option<Voorwaarde>,
    /// Texts of the field on one form or one kind of form, over its own
    /// ([`Formuliertekst`]).
    on_form: Option<BTreeMap<String, Formuliertekst>>,
    /// The input a form draws for the field ([`Veldtekst::widget`]).
    widget: Option<String>,
    /// The applicant confirms the prefill of the field with a checkbox
    /// ([`Bevestigvoorinvulling`]).
    confirm_prefill: Option<Bevestigvoorinvulling>,
    /// What a rule says of the field's value, under it on the form
    /// ([`Controle`]).
    check: Option<Controle>,
    /// The prefilled fields the applicant changes together with this one
    /// ([`UiSpec::samen_aanpassen`]).
    edit_with: Option<Vec<String>>,
    /// The shape of the field's value, such as `iban` ([`Veldvorm`]).
    format: Option<String>,
}

/// A check of a field the applicant types (`check`): the form computes the
/// output `from` (`<regelwerk>#<article>#<output>`) on what it holds now,
/// as it computes what the system fills, and once the field has a value it
/// shows under it the message `messages` gives for that output's value
/// ([`Controlemelding`]). While the output has no value, it shows `pending`,
/// if given. A value without a message shows nothing. The message never
/// stops a submission: the rule may be wrong, or the applicant may know
/// better, and the decision is the authority's. A key of `messages` is the
/// value as text: `true`, `false`, a number or a string. An unknown key is
/// refused, as in [`Fill`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Controle {
    pub from: String,
    #[serde(deserialize_with = "meldingen")]
    pub messages: BTreeMap<String, Controlemelding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<String>,
}

/// The message a check shows for one value of its output: how it sounds
/// (`tone`) and what it says (`text`, with `{field}` for a value of the
/// form). An unknown key is refused, as in [`Fill`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Controlemelding {
    pub tone: Toon,
    pub text: String,
}

/// How a message of a check sounds: it went well, it says something, it
/// warns, or it says something is wrong. None of them stops a submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Toon {
    Success,
    Info,
    Warning,
    Error,
}

/// The `messages` of a check, by the value as text: a key in YAML may be a
/// yes or no or a number, as an output may be.
fn meldingen<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, Controlemelding>, D::Error> {
    use serde::de::Error as _;
    let mut uit = BTreeMap::new();
    for (sleutel, melding) in serde_yaml_ng::Mapping::deserialize(d)? {
        let waarde = match sleutel {
            Value::String(s) => s,
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            other => {
                return Err(D::Error::custom(format!(
                    "a key of `messages` is a value of the output: a yes or no, a number or a \
                     text, not {other:?}"
                )));
            }
        };
        let melding = Controlemelding::deserialize(melding).map_err(D::Error::custom)?;
        uit.insert(waarde, melding);
    }
    Ok(uit)
}

/// How the applicant confirms what a source prefilled (`confirm_prefill` on
/// a prefilled field): the form shows the prefilled value in the text of an
/// unchecked checkbox (`label`, with `{field}` for a value of the form) and
/// a line under it (`help`). Checked, the form sends the prefill of the field
/// and of the fields confirmed with it (`with`, such as the name on an
/// account with its number). Unchecked, those fields are inputs that start
/// empty, and the field itself is required: the applicant gives it anew.
/// The checkbox itself goes in the submission as the field `as`, where the
/// law asks one of that name, so the chronicle records the confirmation;
/// such a field is best hidden from the form. With `checked: true` the
/// checkbox starts checked, so the prefill holds unless the applicant says
/// otherwise; unchecked, the fields are inputs that start with the prefill,
/// to change, and the field itself stays required. Without a prefill there
/// is no checkbox either way. An unknown key is refused, as in [`Fill`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bevestigvoorinvulling {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
    pub als: Option<String>,
    /// The checkbox starts checked (`checked: true`): the prefill holds
    /// until the applicant unchecks it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
}

/// How one form, or one kind of form, names a field where that differs from
/// every other (`on_form`): the same field may be a statement of the
/// applicant on the application and a finding of the authority on a
/// decision. The key is a form, `<regelwerk>#<article>` (the article of a
/// submission or of a decision), or a kind of form: `application` (every
/// form a party submits) or `decision` (every decision the authority takes).
/// The form's own key goes before its kind, and both before the field's own
/// texts; a screen that shows a recorded submission keeps its `record`
/// texts. An unknown key is refused, as in [`Fill`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Formuliertekst {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_true: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_false: Option<String>,
}

/// When the form shows a field (`visible_when`): while the field `field` of
/// the same form holds `equals`. A field the form does not show is no
/// question, so `required` does not hold for it then, and the form does not
/// send what it held. An unknown key is refused, as in [`Fill`].
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Voorwaarde {
    pub field: String,
    pub equals: serde_json::Value,
}

/// The texts of a field on a screen that shows a recorded submission. An
/// unknown key is refused, as in [`Fill`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    label: Option<String>,
    help: Option<String>,
    group: Option<String>,
    #[serde(default)]
    summary: bool,
    when_true: Option<String>,
    when_false: Option<String>,
    /// Leave the field out where a screen shows a recorded submission
    /// ([`Stuktekst::hidden`]).
    #[serde(default)]
    hidden: bool,
    /// The text in the place of the field's value ([`Stuktekst::text`]).
    text: Option<String>,
    /// Per form the text that goes over `text` there
    /// ([`Stuktekst::on_form`]).
    on_form: Option<BTreeMap<String, stuktekst::OpFormulier>>,
}

/// One input of a field the applicant answers in parts: the law asks one
/// value, the screen asks it in pieces. An unknown key is refused, as in
/// [`Fill`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    name: Option<String>,
    label: Option<String>,
    help: Option<String>,
    autocomplete: Option<String>,
    keyboard: Option<String>,
    width: Option<String>,
}

/// What a field of a view beside a decision shows: the answer of the case's
/// cell for `from`, with the id of the decision as the parameter
/// `decision`. An unknown key is refused, as in [`Fill`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    from: String,
    decision: String,
}

/// What the poc reads from a UI spec: how the application form fills and
/// shows its fields, and the views beside a decision.
#[derive(Debug, Default, Clone)]
pub struct UiSpec {
    /// Per field of the application, the source the form prefills it from.
    pub prefill: BTreeMap<String, String>,
    /// Per field of the application the system fills, how.
    pub systeem: BTreeMap<String, Systeemvulling>,
    /// The fields of the application the form does not show.
    pub verborgen: BTreeSet<String>,
    /// The elements that show answers beside each decision of the case's cell.
    pub weergaven: Vec<Weergave>,
    /// Per field, how a screen names it, where the UI spec says so.
    pub teksten: BTreeMap<String, Veldtekst>,
    /// The fields in the order the UI spec names them, each once: the order
    /// a screen shows them in.
    pub volgorde: Vec<String>,
    /// Per field that the screen asks in parts, those parts in order.
    pub delen: BTreeMap<String, Vec<Velddeel>>,
    /// The fields the form does not submit without (`required`).
    pub verplicht: BTreeSet<String>,
    /// The tables a screen shows beside a submission ([`Tabel`]), in the
    /// order of the UI spec.
    pub tabellen: Vec<Tabel>,
    /// Every element as the UI spec has it after the layers are merged
    /// ([`Overzicht`]): who sees it, its fields and its parts.
    pub elementen: Vec<Overzicht>,
    /// The field whose value names the applicant on a list, such as the work
    /// queue (`display_name: true`). Without it a screen takes the field the
    /// login fills with the name, if any.
    pub weergavenaam: Option<String>,
    /// The opening sentence of the case's application form (`intro` on an
    /// element), with `{field}` for the value of a field of the form. Without
    /// it, or when a field it names has no value yet, the form says what the
    /// case is and whom it is asked from.
    pub aanhef: Option<String>,
    /// The confirmation a decision asks before it is recorded (`confirm` on
    /// an element), with the words the UI spec gives it. Without it the
    /// decision is recorded in one click, as before.
    pub bevestiging: Option<Bevestiging>,
    /// Whether a decision is prepared and taken on one screen
    /// (`decision_flow: direct` on an element): the outcome, the findings
    /// still to answer, what the system fills and one button, with the
    /// words of `confirm` as a line above that button and no dialog. Without
    /// it the screen keeps its pages.
    pub besluit_direct: bool,
    /// Per field the form shows only on a condition, that condition
    /// (`visible_when`). A field without one shows as before.
    pub voorwaarden: BTreeMap<String, Voorwaarde>,
    /// Per finding the screen on which a decision is taken asks only on a
    /// condition, that condition on the fields of the submission decided on
    /// (`ask_when`). Without it that screen asks what it asked before.
    pub vraag_als: BTreeMap<String, Voorwaarde>,
    /// The standard motivation of a decision per outcome (`motivation` on an
    /// element). Without it the motivation is the decider's alone, as before.
    pub motivering: Option<Motivering>,
    /// The outcome that holds the last day to decide on a submission
    /// (`deadline` on an element), such as the end of the term of Awb 4:13:
    /// the screen on which a decision is taken names that day and today in
    /// its heading. Without it the heading names neither, as before.
    pub uiterste_datum: Option<String>,
    /// Whether the work queue of the back office offers a search field and a
    /// filter on the applicant's name and on the status of a row
    /// (`queue_search: true` on an element). Without it the lists show as
    /// before.
    pub werkvoorraad_zoeken: bool,
    /// Whether the application form shows what is already known above its
    /// questions (`known_first: true` on an element). Without it that stands
    /// under the questions, as before.
    pub bekend_eerst: bool,
    /// Per prefilled field the applicant changes together with others, those
    /// others (`edit_with`): the form shows them together among what is
    /// known, with one button that opens them all. Without it each prefilled
    /// field has a button of its own, as before.
    pub samen_aanpassen: BTreeMap<String, Vec<String>>,
    /// Whether the chronicle of the back office offers a search field and a
    /// filter on the kind of a record and on the article it rests on
    /// (`chronicle_filter: true` on an element). Without it the chronicle
    /// lists every record, as before.
    pub kroniek_filter: bool,
    /// Whether employees keep notes beside a submission (`notes: true` on an
    /// element): soft notes, with who wrote each and when, which no decision
    /// rests on and no citizen sees. Without it there are none, as before.
    pub notities: bool,
    /// The list Te beslissen in the work queue (`decide_list` on an
    /// element). Without it the work queue has no such list, as before.
    pub beslislijst: Option<Beslislijst>,
    /// The route by which an employee enters an application received on
    /// paper (`paper_intake` on an element). Without it there is none, as
    /// before.
    pub papieren_invoer: Option<PapierenInvoer>,
    /// Per prefilled field whose prefill the applicant confirms with a
    /// checkbox, how (`confirm_prefill`). Without it a prefill shows as
    /// known, and the applicant may change it, as before.
    pub bevestig_voorinvulling: BTreeMap<String, Bevestigvoorinvulling>,
    /// Per field the applicant types that a rule checks, how (`check`).
    /// Without it the form shows no message under a field, as before.
    pub controles: BTreeMap<String, Controle>,
    /// Per regelwerk where a screen links an article of it (`law_links`), in
    /// the order of the UI spec. A regelwerk it does not name gets no link,
    /// as before.
    pub wetlinks: Vec<Wetlink>,
    /// The tables of the executor's data that the role `gegevensbeheerder`
    /// keeps (`edit` on an element, [`Beheertabel`]). Without it there are
    /// none, as before.
    pub gegevensbeheer: Vec<Beheertabel>,
    /// Whether an applicant has one application at a time, and per which
    /// fields (`single_open` on an element). Without it an applicant applies
    /// as often as they like, as before.
    pub een_lopend: Option<EenLopend>,
    /// Per field the applicant types, the shape its value has (`format`).
    /// Without it a field takes any text, as before.
    pub veldvorm: BTreeMap<String, Veldvorm>,
    /// Per form, the article of a record (`<regelwerk>#<article>`), the
    /// text of the row that names what the record rests on (`record_ground`
    /// on an element), in the syntax of [`Stuktekst::text`]. Without it
    /// that row names the article of the record, as before.
    pub grondslag: BTreeMap<String, String>,
    /// The invulhulpen of the UI spec (`assist` on an element), in the order
    /// of their elements ([`Invulhulp`]).
    pub invulhulpen: Vec<Invulhulp>,
}

/// An element of the UI spec as a screen lists it per role: its id, its name,
/// the role that sees it, the generic element it fills in, its fields (each
/// with what the UI spec says of how it is shown and filled) and the parts it
/// adds.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Overzicht {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bouwt_op: Option<String>,
    /// The role of the generic element it fills in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rol_generiek: Option<String>,
    pub velden: Vec<Overzichtveld>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub delen: Vec<Overzichtdeel>,
}

/// A field of an [`Overzicht`].
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Overzichtveld {
    pub naam: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zichtbaarheid: Option<String>,
    /// `editable` of the UI spec: whether the user may change it here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wijzigbaar: Option<bool>,
    /// Whether the system fills it (`by: system`), prefills it (`from`
    /// alone) or neither.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vulling: Option<String>,
    /// Set when the model does not carry the name yet (`to_build`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub te_bouwen: bool,
}

/// A part an element adds, in an [`Overzicht`].
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Overzichtdeel {
    pub naam: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plek: Option<String>,
    pub velden: Vec<String>,
    pub feiten: Vec<String>,
}

/// An element that shows a table (`table` in the UI spec): rows of records,
/// a column per key, and per row where it comes from. The rows come from an
/// array the submission holds (`veld`), from an array its article gives
/// (`uitkomst`), or from every record of a fact (`feit`); `herkomst` names
/// the records of other cells a row comes from, matched on keys of the row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Tabel {
    /// The element's id, or its name: how a screen asks for it.
    pub naam: String,
    /// The element's name in the register.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// Who sees it, as the register names the role.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rol: Option<String>,
    /// The role of the generic element its element fills in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rol_generiek: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub veld: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uitkomst: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feit: Option<String>,
    pub kolommen: Vec<TableColumn>,
    /// With `feit`: the field of the fact that holds a list of records
    /// (`rows.each`). Each item is a row of its own, its keys columns beside
    /// those of the record; the record's own values stand in the first row of
    /// its items. Loading a source refuses a field that is no list of the fact.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elk: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub herkomst: Vec<TableProvenance>,
    /// With `feit`: only the records whose key equals the field of the
    /// submission it names (`rows.submission`), key of a row to field.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub bij_indiening: BTreeMap<String, String>,
    /// The rows stand per group, in the panel that keeps them (`group`,
    /// [`TableGroup`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groep: Option<TableGroup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

/// How a screen names a field (`label`), what it says under it (`help`) and
/// the heading of the group it stands in (`group`), where the UI spec gives
/// them; a screen falls back on the field's name in the regelwerk.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Veldtekst {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The answer `true` in words on a form, such as "onderzoek achterwege".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_true: Option<String>,
    /// The answer `false` in words on a form, such as "onderzoek nodig".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_false: Option<String>,
    /// The texts on a screen that shows a recorded submission, where they differ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<Stuktekst>,
    /// How many lines a text field shows when empty: a field for a few
    /// sentences, such as the content of a letter, says so before anyone
    /// types. Without it the field is one line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<u8>,
    /// Set on a field whose value is an article, `<regelwerk>#<article>`, as
    /// for the decision an application asks for (`fill: {by: system,
    /// submission: requested_decision}`): a screen names it as an article,
    /// such as "Wet X artikel 12", not as the id. Derived from the fill, not
    /// written in the UI spec.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub names_article: bool,
    /// Per form, or kind of form, the texts that go over these there
    /// (`on_form`, [`Formuliertekst`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub on_form: BTreeMap<String, Formuliertekst>,
    /// The input the form of a party draws for the field (`widget`), where
    /// the UI spec chooses it: `checkbox` makes a yes-or-no one checkbox,
    /// also when the law lets it be empty and with a help line under it. It
    /// starts unchecked, also where a source prefills it, and unchecked sends
    /// no. `choice` asks it as yes or no, with neither chosen to start with.
    /// A finding of the authority keeps its three answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<String>,
}

/// How a screen that shows a recorded submission names a field, where that
/// differs from the form: the dossier, the work queue and the chronicle speak
/// about the submission, not to the one filling it in.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Stuktekst {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Whether the screen shows the field first, among the few that say what
    /// the submission is about.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub summary: bool,
    /// The value `true` in words, such as "aangevraagd".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_true: Option<String>,
    /// The value `false` in words, such as "niet aangevraagd".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_false: Option<String>,
    /// Whether a screen that shows a recorded submission leaves the field
    /// out (`record.hidden`): the record keeps it, as the law asks, but it
    /// says nothing a reader of the overview needs, such as a technical
    /// value or a table the authority fetched itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The text a screen that shows a recorded submission puts in the place
    /// of the field's value (`record.text`), with `{field}` for a value of
    /// the record and `{<regelwerk>#<article>}` or
    /// `{<regelwerk>#<article>|words}` for an article, which links where
    /// the UI spec links its regelwerk. Without it the screen shows the
    /// value, as before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Per form, the article of the record shown (`<regelwerk>#<article>`),
    /// the text that goes over `text` there (`record.on_form`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub on_form: BTreeMap<String, String>,
}

/// One input of a field the screen asks in parts. The law asks one value, so
/// the form joins what the applicant types here, in this order, with a comma
/// between: an address is one value of the law and three questions on screen.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Velddeel {
    pub naam: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// The browser's autofill hint, such as `postal-code`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autocomplete: Option<String>,
    /// The on-screen keyboard a phone raises, such as `numeric`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keyboard: Option<String>,
    /// How wide the input is, as a CSS length: a field as wide as what it takes,
    /// such as a postcode, says what goes in it before anyone types.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
}

/// How the system fills a field of the application (`fill: {by: system}`).
/// The applicant does not type it, and what fills it goes over what a
/// scenario or the case's example gives.
#[derive(Debug, Clone, PartialEq)]
pub enum Systeemvulling {
    /// The login, with the claim of the field's name; without a login, or
    /// without such a claim, nothing.
    Inloggen,
    /// The login, with the claim this names (`login`), such as the name of
    /// who logged in; without such a claim, nothing.
    Inlogclaim(String),
    /// What the cell answers for a source, `<regelwerk>#<article>#<output>`,
    /// on what the form holds, as it prefills a field (`from`), and on what
    /// the system knows of the submission (`parameters`).
    Bron {
        bron: String,
        /// Per parameter of the source, what of the submission it takes.
        parameters: BTreeMap<String, Indieningsgegeven>,
    },
    /// This value (`value`).
    Waarde(serde_json::Value),
    /// What the system knows of the submission itself (`submission`).
    Indiening(Indieningsgegeven),
}

/// What the system knows of a submission it sends, apart from what is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Indieningsgegeven {
    /// The day it submits on (`date`).
    Datum,
    /// The article whose decision the application asks for, as the law
    /// says it (`requested_decision`; `requests`, RFC-045 §1).
    GevraagdBesluit,
    /// The means the applicant logged in with to submit it
    /// (`login_method`), such as `DigiD`; empty when the system knows of no
    /// login, as for a form without one.
    Inlogmiddel,
    /// The id of the record the submission refers to (`referred_record`),
    /// such as the decision that granted what an application for a
    /// duplicate is about; empty for a submission that refers to none.
    Verwezen,
}

impl Indieningsgegeven {
    /// The name a UI spec gives it.
    pub fn naam(self) -> &'static str {
        match self {
            Self::Datum => "date",
            Self::GevraagdBesluit => "requested_decision",
            Self::Inlogmiddel => "login_method",
            Self::Verwezen => "referred_record",
        }
    }

    /// The datum a UI spec names `naam`, if it is one.
    fn lees(naam: &str) -> Option<Self> {
        [
            Self::Datum,
            Self::GevraagdBesluit,
            Self::Inlogmiddel,
            Self::Verwezen,
        ]
        .into_iter()
        .find(|g| g.naam() == naam)
    }
}

/// An element that shows, beside each decision of the case's cell, what the
/// cell answers about it: such as what is still to be paid on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Weergave {
    /// The element's name, or its id.
    pub naam: String,
    pub antwoorden: Vec<Antwoord>,
    /// The fields the element asks: what the authority gives the sources
    /// besides the decision.
    pub gevraagd: Vec<String>,
}

/// One field of a [`Weergave`]: the answer for `bron`
/// (`<regelwerk>#<article>#<output>`), with the id of the decision as the
/// parameter `besluit`.
#[derive(Debug, Clone, PartialEq)]
pub struct Antwoord {
    pub veld: String,
    pub bron: String,
    pub besluit: String,
}

/// How a field is filled: from a source (`from`), or by the system (`by:
/// system`), which may name what it fills the field with (`from`, `value` or
/// `submission`). An unknown key is refused, so that a misspelt `from` does
/// not drop a prefill.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fill {
    from: Option<String>,
    by: Option<Value>,
    /// Absent is `None`; `value: null` is `Some(Null)`, an empty value.
    #[serde(default, deserialize_with = "aanwezig")]
    value: Option<Value>,
    submission: Option<String>,
    /// The claim of the login that fills the field.
    login: Option<String>,
    /// Per parameter of the source `from`, what of the submission it takes.
    parameters: Option<BTreeMap<String, String>>,
}

/// A key that is present, `null` included: serde reads a `null` into an
/// `Option` as absent, and `value: null` is a value.
fn aanwezig<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

/// An element of the older form.
#[derive(Debug, Deserialize)]
struct OldElement {
    id: Option<Value>,
    #[serde(default)]
    prefill: BTreeMap<String, String>,
    /// The key of the per-field form; present here, it is a mix-up.
    fields: Option<IgnoredAny>,
}

/// What one element says of the fields of the application form, with the
/// name it goes by in a message.
#[derive(Default)]
struct ElementVelden {
    name: String,
    /// Per prefilled field its source.
    sources: Vec<(String, String)>,
    /// Per field the system fills, how.
    systeem: Vec<(String, Systeemvulling)>,
    /// The fields it hides.
    verborgen: Vec<String>,
    /// The fields it asks (`visibility: asked`).
    gevraagd: Vec<String>,
}

/// Per field the source the form prefills it from, over every element of the
/// UI spec `tekst` ([`lees`]).
///
/// # Errors
///
/// As [`lees`].
#[cfg(test)]
pub fn prefill(tekst: &str) -> Result<BTreeMap<String, String>, String> {
    lees(tekst).map(|spec| spec.prefill)
}

/// What the poc reads from the UI spec `tekst`: per field how the form fills
/// and shows it, over every element (two elements may name the same source
/// for a field, as the form and the sheet that edits a field do), and the
/// views beside a decision.
///
/// # Errors
///
/// The text when it is no UI spec; a UI spec with neither `elements` nor
/// `elementen`, or with both; an element of one form that carries the key of
/// the other; a `fill` with an unknown key, with neither `from` nor `by`,
/// with `value` or `submission` but no `by: system`, with more than one of
/// `from`, `value` and `submission` under `by: system`, or with a
/// `submission` other than `date` or `requested_decision`; a field with both
/// `fill` and `answer`, or an `answer` without a `name`; a source that is no
/// `<regelwerk>#<article>#<output>`; a field two elements prefill from
/// different sources, that one element prefills and another fills by the
/// system, that two elements fill by the system differently, or that one
/// element asks while it or another hides it or fills it by the system. A
/// `by` other than `system` is no error: the field is left to the register.
pub fn lees(tekst: &str) -> Result<UiSpec, String> {
    let gelaagd = lagen(tekst)?;
    let gegevensbeheer = gegevensbeheer::lees(&gelaagd)?;
    let register: Register =
        serde_yaml_ng::from_value(gelaagd).map_err(|e| format!("the UI spec: {e}"))?;
    let elementen = register
        .elements
        .as_deref()
        .map(overzicht)
        .unwrap_or_default();
    let teksten = register
        .elements
        .as_deref()
        .map(teksten)
        .transpose()?
        .unwrap_or_default();
    let volgorde = register
        .elements
        .as_deref()
        .map(volgorde)
        .unwrap_or_default();
    let delen = register
        .elements
        .as_deref()
        .map(delen)
        .transpose()?
        .unwrap_or_default();
    let verplicht = register
        .elements
        .as_deref()
        .map(verplicht)
        .transpose()?
        .unwrap_or_default();
    let tabellen = register
        .elements
        .as_deref()
        .map(tabellen)
        .transpose()?
        .unwrap_or_default();
    if let Some(t) = tabellen
        .iter()
        .find(|t| t.groep.is_some() && !gegevensbeheer.iter().any(|b| b.tabel == t.naam))
    {
        return Err(format!(
            "the UI spec: the table '{}' groups its rows (`group`), which only a table of the \
             executor's data does (`edit`)",
            t.naam
        ));
    }
    let weergavenaam = register
        .elements
        .as_deref()
        .map(weergavenaam)
        .transpose()?
        .flatten();
    let aanhef = register
        .elements
        .as_deref()
        .map(|es| eenmalig(es, "intro", |e, _| Ok(e.intro.clone())))
        .transpose()?
        .flatten();
    let voorwaarden = register
        .elements
        .as_deref()
        .map(voorwaarden)
        .transpose()?
        .unwrap_or_default();
    let vraag_als = register
        .elements
        .as_deref()
        .map(vraag_als)
        .transpose()?
        .unwrap_or_default();
    let motivering = register
        .elements
        .as_deref()
        .map(|es| {
            eenmalig(es, "motivation", |e, naam| match &e.motivation {
                Some(m) if m.field.is_empty() => Err(format!(
                    "the UI spec: `motivation` of {naam} names no `field` to hold it"
                )),
                m => Ok(m.clone()),
            })
        })
        .transpose()?
        .flatten();
    let bevestig_voorinvulling = register
        .elements
        .as_deref()
        .map(bevestigingen)
        .transpose()?
        .unwrap_or_default();
    let controles = register
        .elements
        .as_deref()
        .map(controles)
        .transpose()?
        .unwrap_or_default();
    let uiterste_datum = register
        .elements
        .as_deref()
        .map(|es| {
            eenmalig(es, "deadline", |e, _| {
                Ok(e.deadline.clone().filter(|d| !d.is_empty()))
            })
        })
        .transpose()?
        .flatten();
    let werkvoorraad_zoeken = aan(register.elements.as_deref(), "queue_search", |e| {
        e.queue_search
    })?;
    let bekend_eerst = aan(register.elements.as_deref(), "known_first", |e| {
        e.known_first
    })?;
    let samen_aanpassen = register
        .elements
        .as_deref()
        .map(samen_aanpassen)
        .transpose()?
        .unwrap_or_default();
    let beslislijst = register
        .elements
        .as_deref()
        .map(|es| {
            eenmalig(es, "decide_list", |e, naam| match &e.decide_list {
                None | Some(Value::Bool(false)) => Ok(None),
                Some(Value::Bool(true)) => Ok(Some(Beslislijst::default())),
                Some(v) => {
                    let lijst: DecideList =
                        serde_yaml_ng::from_value(v.clone()).map_err(|fout| {
                            format!(
                                "the UI spec: `decide_list` of {naam} is `true`, `false` or a map \
                             with `sample`, a percentage: {fout}"
                            )
                        })?;
                    if lijst.sample.is_some_and(|p| p > 100) {
                        return Err(format!(
                            "the UI spec: the `sample` of `decide_list` of {naam} is a \
                             percentage, 0 to 100"
                        ));
                    }
                    Ok(Some(Beslislijst {
                        steekproef: lijst.sample,
                    }))
                }
            })
        })
        .transpose()?
        .flatten();
    let papieren_invoer = register
        .elements
        .as_deref()
        .map(|es| eenmalig(es, "paper_intake", papieren_invoer))
        .transpose()?
        .flatten();
    let een_lopend = register
        .elements
        .as_deref()
        .map(|es| eenmalig(es, "single_open", een_lopend::lees))
        .transpose()?
        .flatten();
    let grondslag = register
        .elements
        .as_deref()
        .map(stuktekst::grondslag)
        .transpose()?
        .unwrap_or_default();
    let stukwaarden = register
        .elements
        .as_deref()
        .map(stuktekst::per_veld)
        .transpose()?
        .unwrap_or_default();
    let veldvorm = register
        .elements
        .as_deref()
        .map(vorm::per_veld)
        .transpose()?
        .unwrap_or_default();
    let kroniek_filter = aan(register.elements.as_deref(), "chronicle_filter", |e| {
        e.chronicle_filter
    })?;
    let notities = aan(register.elements.as_deref(), "notes", |e| e.notes)?;
    let bevestiging = register
        .elements
        .as_deref()
        .map(|es| {
            eenmalig(es, "confirm", |e, naam| match &e.confirm {
                None | Some(Value::Bool(false)) => Ok(None),
                Some(Value::Bool(true)) => Ok(Some(Bevestiging::default())),
                Some(v) => serde_yaml_ng::from_value(v.clone())
                    .map(Some)
                    .map_err(|fout| {
                        format!(
                            "the UI spec: `confirm` of {naam} is `true`, `false` or a map with \
                         `title`, `text`, `confirm` and `cancel`: {fout}"
                        )
                    }),
            })
        })
        .transpose()?
        .flatten();
    let besluit_direct = register
        .elements
        .as_deref()
        .map(|es| {
            eenmalig(es, "decision_flow", |e, naam| {
                match e.decision_flow.as_deref() {
                    None => Ok(None),
                    Some("direct") => Ok(Some(true)),
                    Some("steps") => Ok(Some(false)),
                    Some(anders) => Err(format!(
                        "the UI spec: `decision_flow` of {naam} is '{anders}'; it is `direct` \
                         (one screen) or `steps` (the pages, as without it)"
                    )),
                }
            })
        })
        .transpose()?
        .flatten()
        .unwrap_or(false);
    if let Some((i, e)) = register
        .elements
        .iter()
        .flatten()
        .enumerate()
        .find(|(_, e)| e.letter.is_some())
    {
        return Err(format!(
            "the UI spec: {} shows a record as a letter; a message to the citizen is no \
             element of the UI spec",
            element_name(e.id.as_ref(), i)
        ));
    }
    let wetlinks = wetlinks(register.law_links)?;
    let invulhulpen = register
        .elements
        .as_deref()
        .map(invulhulp::lees)
        .transpose()?
        .unwrap_or_default();
    let (elements, weergaven) = match (register.elements, register.elementen) {
        (Some(elements), None) => per_field(elements)?,
        (None, Some(elementen)) => (older_form(elementen)?, Vec::new()),
        (Some(_), Some(_)) => {
            return Err("the UI spec has both `elements` and `elementen`; keep one form".into());
        }
        (None, None) => {
            return Err(
                "the UI spec has no `elements` (nor the older `elementen`), \
                 so it would prefill nothing"
                    .into(),
            );
        }
    };
    let (systeem, verborgen) = formulier(&elements)?;
    let mut teksten = teksten;
    for (veld, waarde) in stukwaarden {
        let record = teksten
            .entry(veld)
            .or_default()
            .record
            .get_or_insert_default();
        record.text = waarde.text;
        record.on_form = waarde.on_form;
    }
    for (veld, vulling) in &systeem {
        if *vulling == Systeemvulling::Indiening(Indieningsgegeven::GevraagdBesluit) {
            teksten.entry(veld.clone()).or_default().names_article = true;
        }
    }
    let prefill = merge(elements)?;
    if let Some(veld) = prefill.keys().find(|v| systeem.contains_key(*v)) {
        return Err(format!(
            "the UI spec both prefills '{veld}' and fills it by the system"
        ));
    }
    if let Some(veld) = delen.keys().find(|v| systeem.contains_key(*v)) {
        return Err(format!(
            "the UI spec asks '{veld}' in parts and fills it by the system"
        ));
    }
    if let Some(veld) = delen.keys().find(|v| verborgen.contains(*v)) {
        return Err(format!("the UI spec asks '{veld}' in parts and hides it"));
    }
    if let Some(veld) = verplicht.iter().find(|v| systeem.contains_key(*v)) {
        return Err(format!(
            "the UI spec requires '{veld}' and fills it by the system; \
             the applicant cannot give what the system fills"
        ));
    }
    if let Some(veld) = verplicht.iter().find(|v| verborgen.contains(*v)) {
        return Err(format!(
            "the UI spec requires '{veld}' and hides it; \
             the applicant cannot give what the form does not show"
        ));
    }
    if let Some(veld) = voorwaarden.keys().find(|v| systeem.contains_key(*v)) {
        return Err(format!(
            "the UI spec shows '{veld}' on a condition and fills it by the system; \
             only a question of the form shows on a condition"
        ));
    }
    if let Some(veld) = voorwaarden.keys().find(|v| verborgen.contains(*v)) {
        return Err(format!(
            "the UI spec shows '{veld}' on a condition and hides it; keep one"
        ));
    }
    if let Some(veld) = vraag_als
        .keys()
        .find(|v| systeem.contains_key(*v) || verborgen.contains(*v))
    {
        return Err(format!(
            "the UI spec asks '{veld}' on a condition (`ask_when`) and fills it by the system \
             or hides it; the screen of a decision asks neither"
        ));
    }
    if let Some(veld) = vraag_als.keys().find(|v| voorwaarden.contains_key(*v)) {
        return Err(format!(
            "the UI spec gives '{veld}' both `visible_when` and `ask_when`; a question of a \
             form shows on a condition, a finding of a decision is asked on one"
        ));
    }
    if let Some((veld, v)) = vraag_als
        .iter()
        .find(|(_, v)| vraag_als.contains_key(&v.field))
    {
        return Err(format!(
            "the UI spec asks '{veld}' on a condition on '{}' (`ask_when`), a finding asked on \
             a condition itself; name a field of the submission the decision is taken on",
            v.field
        ));
    }
    if let Some(invoer) = &papieren_invoer {
        for veld in &invoer.overtypt {
            match systeem.get(veld) {
                None => {
                    return Err(format!(
                        "the UI spec lets an employee type '{veld}' over from paper (`typed` of \
                         `paper_intake`), but the system does not fill it; the form asks it \
                         already"
                    ));
                }
                Some(Systeemvulling::Inloggen) => {
                    return Err(format!(
                        "the UI spec lets an employee type '{veld}' over from paper (`typed` of \
                         `paper_intake`), the field the login fills with who applies; the \
                         employee gives that above the form"
                    ));
                }
                Some(_) => {}
            }
        }
    }
    for (veld, b) in &bevestig_voorinvulling {
        for v in std::iter::once(veld).chain(&b.with) {
            if !prefill.contains_key(v) || verborgen.contains(v) {
                return Err(format!(
                    "the UI spec confirms the prefill of '{v}' (`confirm_prefill` of '{veld}'), \
                     but the form does not prefill it from a source (`fill: {{from}}`) and show it"
                ));
            }
        }
        if let Some(als) = &b.als
            && (als == veld
                || b.with.contains(als)
                || prefill.contains_key(als)
                || systeem.contains_key(als))
        {
            return Err(format!(
                "the UI spec sends the confirmation of '{veld}' as '{als}', a field the form \
                 fills otherwise; name a field of its own"
            ));
        }
    }
    for (veld, met) in &samen_aanpassen {
        for v in std::iter::once(veld).chain(met) {
            let bevestigd = bevestig_voorinvulling
                .iter()
                .any(|(b, x)| b == v || x.with.contains(v));
            let vinkje = teksten.get(v).and_then(|t| t.widget.as_deref()) == Some("checkbox");
            if !prefill.contains_key(v) || verborgen.contains(v) || bevestigd || vinkje {
                return Err(format!(
                    "the UI spec changes '{v}' together with '{veld}' (`edit_with`), but the form \
                     does not show it as a prefill to change: name a field it prefills from a \
                     source (`fill: {{from}}`), shows, and does not confirm with a checkbox"
                ));
            }
        }
    }
    if let Some(veld) = controles
        .keys()
        .find(|v| systeem.contains_key(*v) || verborgen.contains(*v))
    {
        return Err(format!(
            "the UI spec checks '{veld}' (`check`) and fills it by the system or hides it; \
             only a question of the form carries a check"
        ));
    }
    for (veld, vorm) in &veldvorm {
        let vinkje = teksten.get(veld).and_then(|t| t.widget.as_deref()) == Some("checkbox")
            || bevestig_voorinvulling
                .values()
                .any(|b| b.als.as_deref() == Some(veld));
        // An amount in euros is still shown where the system fills it or the
        // form hides it.
        let waarom = if vorm.is_tekst() && systeem.contains_key(veld) {
            "fills it by the system"
        } else if vorm.is_tekst() && verborgen.contains(veld) {
            "hides it"
        } else if vinkje {
            "asks it as a checkbox"
        } else if delen.contains_key(veld) {
            "asks it in parts"
        } else {
            continue;
        };
        return Err(format!(
            "the UI spec gives '{veld}' a `format` and {waarom}; only a field the applicant              types as one text has a shape to check"
        ));
    }
    Ok(UiSpec {
        prefill,
        systeem,
        verborgen,
        weergaven,
        teksten,
        volgorde,
        delen,
        verplicht,
        tabellen,
        elementen,
        weergavenaam,
        aanhef,
        bevestiging,
        besluit_direct,
        voorwaarden,
        vraag_als,
        motivering,
        uiterste_datum,
        werkvoorraad_zoeken,
        bekend_eerst,
        samen_aanpassen,
        kroniek_filter,
        notities,
        beslislijst,
        papieren_invoer,
        bevestig_voorinvulling,
        controles,
        wetlinks,
        gegevensbeheer,
        een_lopend,
        veldvorm,
        grondslag,
        invulhulpen,
    })
}

/// The links to articles of a UI spec (`law_links`, [`Wetlink`]), checked: a
/// link names a regelwerk, its address is a web address that says where the
/// article goes (`{article}`) and holds no other placeholder than `{law}`,
/// it shows on at least one surface, and no regelwerk has two.
fn wetlinks(links: Vec<Wetlink>) -> Result<Vec<Wetlink>, String> {
    let mut gezien = BTreeSet::new();
    for l in &links {
        if l.law.trim().is_empty() {
            return Err("the UI spec: a link of `law_links` names no `law`".into());
        }
        let wet = &l.law;
        if !(l.url.starts_with("https://") || l.url.starts_with("http://")) {
            return Err(format!(
                "the UI spec: the link of '{wet}' in `law_links` is no web address \
                 (http:// or https://): '{}'",
                l.url
            ));
        }
        if !l.url.contains("{article}") {
            return Err(format!(
                "the UI spec: the link of '{wet}' in `law_links` does not say where the \
                 article goes; put `{{article}}` in its `url`"
            ));
        }
        let mut rest = l.url.as_str();
        while let Some(begin) = rest.find('{') {
            let na = &rest[begin..];
            let einde = na.find('}').map_or(na.len(), |e| e + 1);
            let plek = &na[..einde];
            if plek != "{law}" && plek != "{article}" {
                return Err(format!(
                    "the UI spec: the link of '{wet}' in `law_links` has '{plek}'; \
                     an address knows only `{{law}}` and `{{article}}`"
                ));
            }
            rest = &na[einde..];
        }
        if l.surfaces.is_empty() {
            return Err(format!(
                "the UI spec: the link of '{wet}' in `law_links` shows on no surface; \
                 leave `surfaces` out for the back office, or leave the regelwerk out"
            ));
        }
        if !gezien.insert(wet.as_str()) {
            return Err(format!(
                "the UI spec names '{wet}' twice in `law_links`; one link per regelwerk"
            ));
        }
    }
    Ok(links)
}

/// Whether some element turns the screen key `sleutel` on (`<key>: true`).
/// `false` on an element turns nothing off that another turns on.
fn aan(
    elements: Option<&[Element]>,
    sleutel: &str,
    van: impl Fn(&Element) -> Option<bool>,
) -> Result<bool, String> {
    let Some(elements) = elements else {
        return Ok(false);
    };
    Ok(eenmalig(elements, sleutel, |e, _| Ok(van(e).filter(|b| *b)))?.unwrap_or(false))
}

/// Per field the confirmation of its prefill (`confirm_prefill`), over every
/// element. A confirmation on a field without a name, with an empty `label`,
/// that also confirms the field itself or a field another confirmation names,
/// and two different ones for one field, are refused.
fn bevestigingen(elements: &[Element]) -> Result<BTreeMap<String, Bevestigvoorinvulling>, String> {
    let mut uit: BTreeMap<String, (Bevestigvoorinvulling, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(b) = &field.confirm_prefill else {
                continue;
            };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `confirm_prefill` to a field without a `name`"
                ));
            };
            if b.label.trim().is_empty() || b.with.iter().any(|w| w == veld) {
                return Err(format!(
                    "the UI spec: {naam} confirms the prefill of '{veld}' without a `label`, \
                     or with '{veld}' among `with`"
                ));
            }
            match uit.get(veld) {
                Some((eerder, door)) if eerder != b => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} confirm the prefill of '{veld}' differently"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (b.clone(), naam.clone()));
                }
            }
        }
    }
    let mut gezien: BTreeSet<&str> = BTreeSet::new();
    for (veld, (b, _)) in &uit {
        for v in std::iter::once(veld).chain(&b.with) {
            if !gezien.insert(v) {
                return Err(format!(
                    "the UI spec confirms the prefill of '{v}' twice; one checkbox per field"
                ));
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (b, _))| (v, b)).collect())
}

/// Per field the fields the applicant changes together with it (`edit_with`),
/// over every element. A set on a field without a name, an empty set, a set
/// that names the field itself, two different sets for one field, and a
/// field in two sets are refused.
fn samen_aanpassen(elements: &[Element]) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut uit: BTreeMap<String, (Vec<String>, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(met) = &field.edit_with else {
                continue;
            };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `edit_with` to a field without a `name`"
                ));
            };
            if met.is_empty() || met.iter().any(|m| m == veld || m.trim().is_empty()) {
                return Err(format!(
                    "the UI spec: {naam} changes '{veld}' together with no other field, or with \
                     itself (`edit_with`)"
                ));
            }
            match uit.get(veld) {
                Some((eerder, door)) if eerder != met => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} change '{veld}' together with different \
                         fields (`edit_with`)"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (met.clone(), naam.clone()));
                }
            }
        }
    }
    let mut gezien: BTreeSet<&str> = BTreeSet::new();
    for (veld, (met, _)) in &uit {
        for v in std::iter::once(veld).chain(met) {
            if !gezien.insert(v) {
                return Err(format!(
                    "the UI spec changes '{v}' in two sets (`edit_with`); one set per field"
                ));
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (m, _))| (v, m)).collect())
}

/// Per field the check of its value (`check`, [`Controle`]), over every
/// element. A check on a field without a name, with a source that is no
/// `<regelwerk>#<article>#<output>`, without messages, or with an empty text,
/// and two different ones for one field, are refused.
fn controles(elements: &[Element]) -> Result<BTreeMap<String, Controle>, String> {
    let mut uit: BTreeMap<String, (Controle, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(c) = &field.check else {
                continue;
            };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `check` to a field without a `name`"
                ));
            };
            if !regelrecht_law_model::is_fact_reference(&c.from) {
                return Err(format!(
                    "the UI spec: {naam} checks '{veld}' with '{}', which is no \
                     <regelwerk>#<article>#<output>",
                    c.from
                ));
            }
            if c.messages.is_empty() {
                return Err(format!(
                    "the UI spec: {naam} checks '{veld}' without `messages`; give a message \
                     per value of the output that says something"
                ));
            }
            if let Some(w) = c
                .messages
                .iter()
                .find(|(_, m)| m.text.trim().is_empty())
                .map(|(w, _)| w)
            {
                return Err(format!(
                    "the UI spec: {naam} checks '{veld}' with an empty `text` for '{w}'"
                ));
            }
            if c.pending.as_deref().is_some_and(|p| p.trim().is_empty()) {
                return Err(format!(
                    "the UI spec: {naam} checks '{veld}' with an empty `pending`; leave it out \
                     for no message"
                ));
            }
            match uit.get(veld) {
                Some((eerder, door)) if eerder != c => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} check '{veld}' differently"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (c.clone(), naam.clone()));
                }
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (c, _))| (v, c)).collect())
}

/// The UI spec in `tekst` as one register: every YAML document in it (a
/// layered UI spec is the generic layer, then the layer of one executor, as
/// separate documents), and every element that fills in another
/// (`builds_on`) merged with it. The merged element takes the generic
/// element's fields and outcomes by name (its own keys of a field go over the
/// generic ones, a field of its own follows them) and every other key it does
/// not give itself, such as the pattern and the parts; the generic element
/// itself then drops out. A generic element nobody fills in stays as it is.
/// The links to articles of every layer (`law_links`) go along, in the order
/// of the layers. One document without `builds_on` reads as before.
fn lagen(tekst: &str) -> Result<Value, String> {
    use serde::Deserialize as _;
    let mut documenten = Vec::new();
    for doc in serde_yaml_ng::Deserializer::from_str(tekst) {
        let v = Value::deserialize(doc).map_err(|e| format!("the UI spec: {e}"))?;
        if !v.is_null() {
            documenten.push(v);
        }
    }
    if documenten.len() == 1 {
        let enige = documenten.remove(0);
        let bouwt = enige
            .get("elements")
            .and_then(Value::as_sequence)
            .is_some_and(|es| es.iter().any(|e| e.get("builds_on").is_some()));
        if !bouwt {
            return Ok(enige);
        }
        documenten.push(enige);
    }
    let mut elementen: Vec<Value> = Vec::new();
    let mut oud = None;
    // The links to articles of every layer, in the order of the layers.
    let mut links: Vec<Value> = Vec::new();
    for doc in documenten {
        if let Some(es) = doc.get("elements").and_then(Value::as_sequence) {
            elementen.extend(es.iter().cloned());
        }
        if let Some(o) = doc.get("elementen") {
            oud = Some(o.clone());
        }
        match doc.get("law_links") {
            None | Some(Value::Null) => {}
            Some(Value::Sequence(ls)) => links.extend(ls.iter().cloned()),
            Some(_) => return Err("the UI spec: `law_links` is a list".into()),
        }
    }
    let mut m = serde_yaml_ng::Mapping::new();
    if !links.is_empty() {
        m.insert("law_links".into(), Value::Sequence(links));
    }
    if let Some(oud) = oud {
        if !elementen.is_empty() {
            return Err("the UI spec has both `elements` and `elementen`; keep one form".into());
        }
        m.insert("elementen".into(), oud);
        return Ok(Value::Mapping(m));
    }
    let id = |e: &Value| e.get("id").and_then(Value::as_str).map(str::to_string);
    let opgebouwd: BTreeSet<String> = elementen
        .iter()
        .filter_map(|e| e.get("builds_on").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    let generiek: BTreeMap<String, Value> = elementen
        .iter()
        .filter_map(|e| {
            id(e)
                .filter(|i| opgebouwd.contains(i))
                .map(|i| (i, e.clone()))
        })
        .collect();
    let mut uit = Vec::new();
    for e in &elementen {
        let eigen = id(e);
        let bouwt_op = e.get("builds_on").and_then(Value::as_str);
        if eigen.as_ref().is_some_and(|i| opgebouwd.contains(i)) && bouwt_op.is_none() {
            continue;
        }
        match bouwt_op.and_then(|g| generiek.get(g)) {
            Some(g) => uit.push(samengevoegd(g, e)),
            None => uit.push(e.clone()),
        }
    }
    m.insert("elements".into(), Value::Sequence(uit));
    Ok(Value::Mapping(m))
}

/// The element `eigen` merged with the generic element `g` it builds on
/// ([`lagen`]).
fn samengevoegd(g: &Value, eigen: &Value) -> Value {
    let (Some(g), Some(e)) = (g.as_mapping(), eigen.as_mapping()) else {
        return eigen.clone();
    };
    let mut uit = e.clone();
    if let Some(rol) = g.get("role") {
        uit.insert("generic_role".into(), rol.clone());
    }
    for (k, v) in g {
        let sleutel = k.as_str().unwrap_or_default();
        if ["id", "element", "text"].contains(&sleutel) {
            continue;
        }
        if ["fields", "outcomes"].contains(&sleutel) {
            uit.insert(k.clone(), per_naam(v, e.get(k)));
        } else if !uit.contains_key(k) {
            uit.insert(k.clone(), v.clone());
        }
    }
    Value::Mapping(uit)
}

/// Two lists of entries with a `name`, the second refining the first by name.
fn per_naam(eerst: &Value, dan: Option<&Value>) -> Value {
    let mut uit: Vec<Value> = eerst.as_sequence().cloned().unwrap_or_default();
    for d in dan.and_then(Value::as_sequence).into_iter().flatten() {
        let naam = d.get("name");
        match uit
            .iter_mut()
            .find(|u| naam.is_some() && u.get("name") == naam)
        {
            Some(u) => {
                if let (Some(u), Some(d)) = (u.as_mapping_mut(), d.as_mapping()) {
                    for (k, v) in d {
                        u.insert(k.clone(), v.clone());
                    }
                }
            }
            None => uit.push(d.clone()),
        }
    }
    Value::Sequence(uit)
}

/// Every element as a screen lists it per role ([`Overzicht`]).
fn overzicht(elements: &[Element]) -> Vec<Overzicht> {
    elements
        .iter()
        .enumerate()
        .map(|(i, e)| Overzicht {
            id: element_name(e.id.as_ref(), i),
            element: e.element.clone(),
            rol: e.role.clone(),
            bouwt_op: e.builds_on.clone(),
            rol_generiek: e.generic_role.clone(),
            velden: e
                .fields
                .iter()
                .filter_map(|f| {
                    Some(Overzichtveld {
                        naam: f.name.clone()?,
                        zichtbaarheid: f.visibility.clone(),
                        wijzigbaar: f.editable,
                        vulling: f.fill.as_ref().map(|v| {
                            if v.by.is_some() {
                                "systeem"
                            } else {
                                "voorinvulling"
                            }
                            .to_string()
                        }),
                        te_bouwen: f.to_build.is_some(),
                    })
                })
                .collect(),
            delen: e
                .adds
                .iter()
                .map(|a| Overzichtdeel {
                    naam: a.part.clone().unwrap_or_default(),
                    plek: a.place.clone(),
                    velden: a.fields.clone(),
                    feiten: a.facts.clone(),
                })
                .collect(),
        })
        .collect()
}

/// The tables of `elements`: every element with `table`. A table whose rows
/// name not exactly one source, a fact that is no
/// `<regelwerk>#<article>#<fact>`, and two tables of one name are refused.
fn tabellen(elements: &[Element]) -> Result<Vec<Tabel>, String> {
    let mut uit: Vec<Tabel> = Vec::new();
    for (i, element) in elements.iter().enumerate() {
        let Some(table) = &element.table else {
            uit.extend(afgeleid(element, i));
            continue;
        };
        let naam = element_name(element.id.as_ref(), i);
        let rows = &table.rows;
        let bronnen = [&rows.field, &rows.outcome, &rows.fact]
            .iter()
            .filter(|b| b.as_deref().is_some_and(|b| !b.is_empty()))
            .count();
        if bronnen != 1 {
            return Err(format!(
                "the UI spec: the table '{naam}' takes its rows from {bronnen} sources; \
                 name one of `field`, `outcome` and `fact`"
            ));
        }
        let feiten = rows
            .fact
            .iter()
            .chain(table.provenance.iter().map(|h| &h.fact));
        for feit in feiten {
            if feit.split('#').count() != 3 || feit.split('#').any(str::is_empty) {
                return Err(format!(
                    "the UI spec: the table '{naam}' names the fact '{feit}', which is no \
                     <regelwerk>#<article>#<fact>"
                ));
            }
        }
        if rows.each.is_some() && rows.fact.is_none() {
            return Err(format!(
                "the UI spec: the table '{naam}' makes a row per item (`each`), which only a \
                 table of the records of a `fact` does"
            ));
        }
        if rows.each.as_deref().is_some_and(|e| e.trim().is_empty()) {
            return Err(format!(
                "the UI spec: the table '{naam}' has an empty `each`; name the field of the \
                 fact that holds the list"
            ));
        }
        if !rows.submission.is_empty() && rows.fact.is_none() {
            return Err(format!(
                "the UI spec: the table '{naam}' matches its rows on the submission \
                 (`submission`), which only a table of the records of a `fact` does"
            ));
        }
        if let Some((sleutel, veld)) = rows
            .submission
            .iter()
            .find(|(s, v)| s.trim().is_empty() || v.trim().is_empty())
        {
            return Err(format!(
                "the UI spec: the table '{naam}' matches '{sleutel}' on '{veld}' (`submission`); \
                 name a key of a row and a field of the submission"
            ));
        }
        if uit.iter().any(|t| t.naam == naam) {
            return Err(format!(
                "the UI spec: two tables are called '{naam}'; give each its own id"
            ));
        }
        opzoeken::in_tabel(&naam, &table.columns, rows.fact.is_some())?;
        koppelingen(&naam, &table.columns, rows.fact.is_some())?;
        if let Some(groep) = &table.group {
            groep.controleer(&naam, &table.columns)?;
        }
        uit.push(Tabel {
            naam,
            element: element.element.clone(),
            rol: element.role.clone(),
            rol_generiek: element.generic_role.clone(),
            veld: rows.field.clone(),
            uitkomst: rows.outcome.clone(),
            feit: rows.fact.clone(),
            kolommen: table.columns.clone(),
            elk: rows.each.clone(),
            herkomst: table.provenance.clone(),
            bij_indiening: rows.submission.clone(),
            groep: table.group.clone(),
            label: table.label.clone(),
            help: table.help.clone(),
        });
    }
    Ok(uit)
}

/// Check the columns of the table `naam` whose value links to an address in
/// another field (`link: {url}`): only in a table of the records of a fact
/// (`uit_feit`), on a column of the table itself, with a field named.
fn koppelingen(naam: &str, kolommen: &[TableColumn], uit_feit: bool) -> Result<(), String> {
    for k in kolommen {
        if let Some(inner) = k.columns.iter().find(|c| c.link.to().is_some()) {
            return Err(format!(
                "the UI spec: the table '{naam}' links '{}', a key of an item of '{}', to a \
                 field (`link.url`); only a column of the table itself does",
                inner.name, k.name
            ));
        }
        let Some(to) = k.link.to() else { continue };
        if !uit_feit {
            return Err(format!(
                "the UI spec: the table '{naam}' links the column '{}' to a field of the row \
                 (`link.url`), which only a table of the records of a `fact` does",
                k.name
            ));
        }
        if to.url.trim().is_empty() || to.title.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(format!(
                "the UI spec: the column '{}' of the table '{naam}' names an empty field under \
                 `link`; name the field of the row that holds the address (`url`)",
                k.name
            ));
        }
    }
    Ok(())
}

/// The tables an element without `table` implies ([`Tabel`]): per part it
/// adds that names both fields and facts, a table per field (its rows the
/// array the submission holds there) with those facts as the provenance of a
/// row, matched on the keys a row and a record share; and per fact the
/// element names itself, a table of the records of that fact that belong to
/// the submission.
fn afgeleid(element: &Element, i: usize) -> Vec<Tabel> {
    let id = element_name(element.id.as_ref(), i);
    let basis = |naam: String, part: Option<&str>| Tabel {
        naam,
        element: part.map(str::to_string).or_else(|| element.element.clone()),
        rol: element.role.clone(),
        rol_generiek: element.generic_role.clone(),
        veld: None,
        uitkomst: None,
        feit: None,
        kolommen: Vec::new(),
        elk: None,
        herkomst: Vec::new(),
        bij_indiening: BTreeMap::new(),
        groep: None,
        label: None,
        help: None,
    };
    let mut uit = Vec::new();
    for a in element
        .adds
        .iter()
        .filter(|a| !a.fields.is_empty() && !a.facts.is_empty())
    {
        for veld in &a.fields {
            let mut t = basis(format!("{id}.{veld}"), a.part.as_deref());
            t.veld = Some(veld.clone());
            t.herkomst = a
                .facts
                .iter()
                .map(|f| TableProvenance {
                    fact: f.clone(),
                    on: Vec::new(),
                })
                .collect();
            uit.push(t);
        }
    }
    for feit in &element.facts {
        let mut t = basis(format!("{id}.{feit}"), None);
        t.feit = Some(feit.clone());
        uit.push(t);
    }
    uit
}

/// The field whose value names the applicant (`display_name: true`), over
/// every element. A field without a name and two different fields are
/// refused: a list shows one name per row.
fn weergavenaam(elements: &[Element]) -> Result<Option<String>, String> {
    let mut uit: Option<(String, String)> = None;
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in element.fields.iter().filter(|f| f.display_name) {
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} marks a field without a `name` as `display_name`"
                ));
            };
            match &uit {
                Some((eerder, door)) if eerder != veld => {
                    return Err(format!(
                        "the UI spec: {door} marks '{eerder}' as `display_name` and {naam} \
                         marks '{veld}'; a list names the applicant by one field"
                    ));
                }
                Some(_) => {}
                None => uit = Some((veld.to_owned(), naam.clone())),
            }
        }
    }
    Ok(uit.map(|(veld, _)| veld))
}

/// What the elements give under the element key `sleutel` (`van`, with the
/// element's name for a message), which at most one value may have: a screen
/// shows one. Two elements that give different
/// values are refused, as two labels of one field are; an empty value counts
/// as none.
/// What the element `e`, named `naam`, says of `paper_intake`: `true`,
/// `false`, or a map with the `field` that says by which channel the
/// application came in and the `value` it then holds, a text, a number or a
/// boolean.
fn papieren_invoer(e: &Element, naam: &str) -> Result<Option<PapierenInvoer>, String> {
    let v = match &e.paper_intake {
        None | Some(Value::Bool(false)) => return Ok(None),
        Some(Value::Bool(true)) => return Ok(Some(PapierenInvoer::default())),
        Some(v) => v,
    };
    let invoer: PaperIntake = serde_yaml_ng::from_value(v.clone()).map_err(|fout| {
        format!(
            "the UI spec: `paper_intake` of {naam} is `true`, `false` or a map with \
             `field`, `value` and `typed`: {fout}"
        )
    })?;
    let veld = invoer.field.trim();
    if veld.is_empty() {
        return Err(format!(
            "the UI spec: `paper_intake` of {naam} names no `field`"
        ));
    }
    if !matches!(
        invoer.value,
        Value::String(_) | Value::Number(_) | Value::Bool(_)
    ) {
        return Err(format!(
            "the UI spec: the `value` of `paper_intake` of {naam} is a text, a number or \
             a boolean"
        ));
    }
    let waarde = serde_json::to_value(&invoer.value)
        .map_err(|fout| format!("the UI spec: the `value` of `paper_intake` of {naam}: {fout}"))?;
    let mut overtypt: Vec<String> = Vec::new();
    for getypt in &invoer.typed {
        let getypt = getypt.trim();
        if getypt.is_empty() || overtypt.iter().any(|v| v == getypt) {
            return Err(format!(
                "the UI spec: `typed` of `paper_intake` of {naam} names a field twice, or none"
            ));
        }
        if getypt == veld {
            return Err(format!(
                "the UI spec: `typed` of `paper_intake` of {naam} names '{veld}', the field \
                 that says the application came in on paper; the system fills it"
            ));
        }
        overtypt.push(getypt.to_string());
    }
    Ok(Some(PapierenInvoer {
        kanaal: Some(Kanaalveld {
            veld: veld.to_string(),
            waarde,
        }),
        overtypt,
    }))
}

fn eenmalig<T: PartialEq>(
    elements: &[Element],
    sleutel: &str,
    van: impl Fn(&Element, &str) -> Result<Option<T>, String>,
) -> Result<Option<T>, String> {
    let mut uit: Option<(T, String)> = None;
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        let Some(waarde) = van(element, &naam)? else {
            continue;
        };
        match &uit {
            Some((eerder, door)) if *eerder != waarde => {
                return Err(format!(
                    "the UI spec: {door} and {naam} give different `{sleutel}`; keep one"
                ));
            }
            Some(_) => {}
            None => uit = Some((waarde, naam)),
        }
    }
    Ok(uit.map(|(w, _)| w))
}

/// Per field the condition on which the form shows it (`visible_when`), over
/// every element. A condition on a field without a name, on the field itself
/// or on no field, and two elements that give one field different
/// conditions, are refused.
fn voorwaarden(elements: &[Element]) -> Result<BTreeMap<String, Voorwaarde>, String> {
    per_veld_op_voorwaarde(elements, "visible_when", "shows", |f| {
        f.visible_when.as_ref()
    })
}

/// Per finding the condition on which the screen of a decision asks it
/// (`ask_when`), over every element, refused as [`voorwaarden`] refuses.
fn vraag_als(elements: &[Element]) -> Result<BTreeMap<String, Voorwaarde>, String> {
    per_veld_op_voorwaarde(elements, "ask_when", "asks", |f| f.ask_when.as_ref())
}

/// Per field the condition the elements give it under `sleutel` (`van`), for
/// [`voorwaarden`] and [`vraag_als`]; `doet` is what a screen does with the
/// field on it, for a message.
fn per_veld_op_voorwaarde(
    elements: &[Element],
    sleutel: &str,
    doet: &str,
    van: impl Fn(&Field) -> Option<&Voorwaarde>,
) -> Result<BTreeMap<String, Voorwaarde>, String> {
    let mut uit: BTreeMap<String, (Voorwaarde, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(voorwaarde) = van(field) else {
                continue;
            };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `{sleutel}` to a field without a `name`"
                ));
            };
            if voorwaarde.field.is_empty() || voorwaarde.field == veld {
                return Err(format!(
                    "the UI spec: {naam} {doet} '{veld}' on a condition on '{}'; \
                     name another field of the form",
                    voorwaarde.field
                ));
            }
            match uit.get(veld) {
                Some((eerder, door)) if eerder != voorwaarde => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} {doet} '{veld}' on different conditions"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (voorwaarde.clone(), naam.clone()));
                }
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (w, _))| (v, w)).collect())
}

/// The fields an element requires (`required: true`), over every element.
fn verplicht(elements: &[Element]) -> Result<BTreeSet<String>, String> {
    let mut uit = BTreeSet::new();
    for (i, element) in elements.iter().enumerate() {
        for field in element.fields.iter().filter(|f| f.required) {
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {} requires a field without a `name`",
                    element_name(element.id.as_ref(), i)
                ));
            };
            uit.insert(veld.to_owned());
        }
    }
    Ok(uit)
}

/// Per field that an element asks in parts, those parts in order. Two
/// elements that give one field different parts are refused, as they are for
/// a `label`.
fn delen(elements: &[Element]) -> Result<BTreeMap<String, Vec<Velddeel>>, String> {
    let mut uit: BTreeMap<String, (Vec<Velddeel>, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(parts) = &field.parts else { continue };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `parts` to a field without a `name`"
                ));
            };
            if parts.is_empty() {
                return Err(format!(
                    "the UI spec: {naam} gives '{veld}' an empty `parts`; leave it out, \
                     or name the inputs the applicant answers it in"
                ));
            }
            if field.fill.is_some() {
                return Err(format!(
                    "the UI spec: {naam} gives '{veld}' `parts` and fills it; the applicant \
                     does not type what the system fills"
                ));
            }
            if field.visibility.as_deref() == Some("hidden") {
                return Err(format!(
                    "the UI spec: {naam} gives '{veld}' `parts` and hides it; a field that is \
                     not on the form has no inputs"
                ));
            }
            let mut gezien: BTreeSet<&str> = BTreeSet::new();
            let mut deze = Vec::with_capacity(parts.len());
            for part in parts {
                let Some(deel) = part.name.as_deref().filter(|d| !d.is_empty()) else {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' a part without a `name`"
                    ));
                };
                if !gezien.insert(deel) {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' the part '{deel}' twice"
                    ));
                }
                deze.push(Velddeel {
                    naam: deel.to_owned(),
                    label: part.label.clone(),
                    help: part.help.clone(),
                    autocomplete: part.autocomplete.clone(),
                    keyboard: part.keyboard.clone(),
                    width: part.width.clone(),
                });
            }
            match uit.get(veld) {
                Some((eerder, door)) if *eerder != deze => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} give '{veld}' different `parts`"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (deze, naam.clone()));
                }
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (d, _))| (v, d)).collect())
}

/// The names of the fields of `elements`, each once, in the order they are
/// named.
fn volgorde(elements: &[Element]) -> Vec<String> {
    let mut gezien = BTreeSet::new();
    elements
        .iter()
        .flat_map(|e| &e.fields)
        .filter_map(|f| f.name.as_deref().filter(|n| !n.is_empty()))
        .filter(|n| gezien.insert(*n))
        .map(str::to_string)
        .collect()
}

/// Per field the `label`, `help` and `group` the elements give it, and
/// whether one of them puts it in the summary of a record. Two elements that
/// give one field a different label, help or group are refused.
fn teksten(elements: &[Element]) -> Result<BTreeMap<String, Veldtekst>, String> {
    // Per field and per key (`label`, `help`, `group`, and each of them under
    // `record`): the text, and the element that gave it.
    let mut gegeven: BTreeMap<(String, &'static str), (String, String)> = BTreeMap::new();
    let mut samenvatting: BTreeSet<String> = BTreeSet::new();
    let mut weggelaten: BTreeSet<String> = BTreeSet::new();
    // Per field the number of lines, and the element that gave it.
    let mut regels: BTreeMap<String, (u8, String)> = BTreeMap::new();
    // Per field the input the form draws, and the element that gave it.
    let mut invoer: BTreeMap<String, (String, String)> = BTreeMap::new();
    // Per field and form the texts there, and the element that gave them.
    let mut per_formulier: BTreeMap<(String, String), (Formuliertekst, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let record = field.record.as_ref();
            let teksten = [
                ("label", field.label.as_ref()),
                ("help", field.help.as_ref()),
                ("group", field.group.as_ref()),
                ("when_true", field.when_true.as_ref()),
                ("when_false", field.when_false.as_ref()),
                ("record.label", record.and_then(|r| r.label.as_ref())),
                ("record.help", record.and_then(|r| r.help.as_ref())),
                ("record.group", record.and_then(|r| r.group.as_ref())),
                (
                    "record.when_true",
                    record.and_then(|r| r.when_true.as_ref()),
                ),
                (
                    "record.when_false",
                    record.and_then(|r| r.when_false.as_ref()),
                ),
            ];
            let in_samenvatting = record.is_some_and(|r| r.summary);
            let weg = record.is_some_and(|r| r.hidden);
            if teksten.iter().all(|(_, t)| t.is_none())
                && !in_samenvatting
                && !weg
                && field.lines.is_none()
                && field.on_form.is_none()
                && field.widget.is_none()
            {
                continue;
            }
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives a `label`, `help`, `group`, `when_true`, `when_false`, `record` or `lines` to a field without a `name`"
                ));
            };
            if in_samenvatting {
                samenvatting.insert(veld.to_string());
            }
            if weg {
                weggelaten.insert(veld.to_string());
            }
            if let Some(w) = &field.widget {
                if w != "checkbox" && w != "choice" {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' `widget: {w}`; the form knows `checkbox` and `choice`"
                    ));
                }
                match invoer.get(veld) {
                    Some((eerder, door)) if eerder != w => {
                        return Err(format!(
                            "the UI spec: {door} and {naam} give '{veld}' a different `widget`"
                        ));
                    }
                    Some(_) => {}
                    None => {
                        invoer.insert(veld.to_string(), (w.clone(), naam.clone()));
                    }
                }
            }
            for (formulier, tekst) in field.on_form.iter().flatten() {
                let artikel = formulier
                    .split_once('#')
                    .is_some_and(|(r, a)| !r.is_empty() && !a.is_empty() && !a.contains('#'));
                if !artikel && formulier != "application" && formulier != "decision" {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' texts `on_form` '{formulier}'; name a \
                         form as <regelwerk>#<article>, or `application` or `decision`"
                    ));
                }
                let sleutel = (veld.to_string(), formulier.clone());
                match per_formulier.get(&sleutel) {
                    Some((eerder, door)) if eerder != tekst => {
                        return Err(format!(
                            "the UI spec: {door} and {naam} give '{veld}' different texts \
                             `on_form` '{formulier}'"
                        ));
                    }
                    Some(_) => {}
                    None => {
                        per_formulier.insert(sleutel, (tekst.clone(), naam.clone()));
                    }
                }
            }
            if let Some(n) = field.lines {
                if n < 2 {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' `lines: {n}`; a field without `lines` is one line already"
                    ));
                }
                match regels.get(veld) {
                    Some((eerder, door)) if *eerder != n => {
                        return Err(format!(
                            "the UI spec: {door} and {naam} give '{veld}' a different `lines`"
                        ));
                    }
                    Some(_) => {}
                    None => {
                        regels.insert(veld.to_string(), (n, naam.clone()));
                    }
                }
            }
            for (wat, tekst) in teksten {
                let Some(tekst) = tekst else { continue };
                match gegeven.get(&(veld.to_string(), wat)) {
                    Some((eerder, door)) if eerder != tekst => {
                        return Err(format!(
                            "the UI spec: {door} and {naam} give '{veld}' a different `{wat}`"
                        ));
                    }
                    Some(_) => {}
                    None => {
                        gegeven.insert((veld.to_string(), wat), (tekst.clone(), naam.clone()));
                    }
                }
            }
        }
    }
    let mut uit: BTreeMap<String, Veldtekst> = BTreeMap::new();
    for ((veld, wat), (tekst, _)) in gegeven {
        let t = uit.entry(veld).or_default();
        match wat {
            "label" => t.label = Some(tekst),
            "help" => t.help = Some(tekst),
            "group" => t.group = Some(tekst),
            "when_true" => t.when_true = Some(tekst),
            "when_false" => t.when_false = Some(tekst),
            "record.label" => t.record.get_or_insert_default().label = Some(tekst),
            "record.help" => t.record.get_or_insert_default().help = Some(tekst),
            "record.when_true" => t.record.get_or_insert_default().when_true = Some(tekst),
            "record.when_false" => t.record.get_or_insert_default().when_false = Some(tekst),
            _ => t.record.get_or_insert_default().group = Some(tekst),
        }
    }
    for veld in samenvatting {
        uit.entry(veld)
            .or_default()
            .record
            .get_or_insert_default()
            .summary = true;
    }
    for (veld, (w, _)) in invoer {
        uit.entry(veld).or_default().widget = Some(w);
    }
    for ((veld, formulier), (tekst, _)) in per_formulier {
        uit.entry(veld)
            .or_default()
            .on_form
            .insert(formulier, tekst);
    }
    for veld in weggelaten {
        uit.entry(veld)
            .or_default()
            .record
            .get_or_insert_default()
            .hidden = true;
    }
    for (veld, (n, _)) in regels {
        uit.entry(veld).or_default().lines = Some(n);
    }
    Ok(uit)
}

/// The prefill and the rest of the application form of the elements of the
/// per-field form, and the views beside a decision among them.
fn per_field(elements: Vec<Element>) -> Result<(Vec<ElementVelden>, Vec<Weergave>), String> {
    let mut uit = Vec::new();
    let mut weergaven = Vec::new();
    for (i, element) in elements.into_iter().enumerate() {
        let name = element_name(element.id.as_ref(), i);
        let weergave = weergave(&name, element.element.as_deref(), &element.fields)?;
        let is_weergave = weergave.is_some();
        if let Some(weergave) = weergave {
            if weergaven.iter().any(|w: &Weergave| w.naam == weergave.naam) {
                return Err(format!(
                    "the UI spec: two elements show answers beside a decision as '{}'; \
                     give each its own name",
                    weergave.naam
                ));
            }
            weergaven.push(weergave);
        }
        if element.prefill.is_some() {
            return Err(format!(
                "the UI spec: {name} has `prefill`, a key of the older form; \
                 in `elements` a field says `fill: {{from: ...}}`"
            ));
        }
        let mut velden = ElementVelden {
            name,
            ..ElementVelden::default()
        };
        for field in element.fields {
            lees_veld(&mut velden, field, is_weergave)?;
        }
        uit.push(velden);
    }
    Ok((uit, weergaven))
}

/// Add what `field` says of the application form to `velden`. A field of an
/// element that shows answers beside a decision (`weergave`) says nothing of
/// it, apart from a prefill.
fn lees_veld(velden: &mut ElementVelden, field: Field, weergave: bool) -> Result<(), String> {
    let name = velden.name.clone();
    let veld = field.name.unwrap_or_default();
    if !weergave && !veld.is_empty() {
        match field.visibility.as_deref() {
            Some("hidden") => velden.verborgen.push(veld.clone()),
            Some("asked") => velden.gevraagd.push(veld.clone()),
            _ => {}
        }
    }
    let Some(fill) = field.fill else {
        return Ok(());
    };
    let systeem = match &fill.by {
        None => false,
        Some(Value::String(by)) if by == "system" => true,
        // Filled by something the poc does not know: left to the register,
        // as an unknown key is.
        Some(_) => return Ok(()),
    };
    let vult = fill.from.is_some()
        || fill.value.is_some()
        || fill.submission.is_some()
        || fill.login.is_some();
    if veld.is_empty() && (vult || !systeem) {
        return Err(format!(
            "the UI spec: {name} fills a field without a `name`"
        ));
    }
    if !systeem {
        if fill.value.is_some()
            || fill.submission.is_some()
            || fill.login.is_some()
            || fill.parameters.is_some()
        {
            return Err(format!(
                "the UI spec: {name} gives '{veld}' a `value`, `submission`, `login` or \
                 `parameters` without `by: system`"
            ));
        }
        let Some(from) = fill.from else {
            return Err(format!(
                "the UI spec: {name} fills '{veld}' with neither `from` nor `by`"
            ));
        };
        velden.sources.push((veld, from));
        return Ok(());
    }
    if veld.is_empty() {
        return Ok(());
    }
    // Read in a view beside a decision too, so that a misspelling there is
    // refused as well; only the form uses it.
    let vulling = systeemvulling(&name, &veld, fill)?;
    if weergave {
        return Ok(());
    }
    if field.visibility.as_deref() == Some("asked") {
        return Err(format!(
            "the UI spec: {name} asks '{veld}' and fills it by the system; the applicant \
             does not type what the system fills"
        ));
    }
    velden.systeem.push((veld, vulling));
    Ok(())
}

/// How the system fills `veld` by `fill`, a `fill` with `by: system`.
fn systeemvulling(name: &str, veld: &str, fill: Fill) -> Result<Systeemvulling, String> {
    if fill.parameters.is_some() && fill.from.is_none() {
        return Err(format!(
            "the UI spec: {name} gives '{veld}' `parameters` without a source (`from`)"
        ));
    }
    match (fill.from, fill.value, fill.submission, fill.login) {
        (None, None, None, None) => Ok(Systeemvulling::Inloggen),
        (None, None, None, Some(claim)) if !claim.is_empty() => {
            Ok(Systeemvulling::Inlogclaim(claim))
        }
        (None, None, None, Some(_)) => Err(format!(
            "the UI spec: {name} fills '{veld}' from the login with an empty `login`"
        )),
        (Some(from), None, None, None) => {
            if !regelrecht_law_model::is_fact_reference(&from) {
                return Err(format!(
                    "the UI spec: {name} fills '{veld}' from '{from}', which is no \
                     <regelwerk>#<article>#<output>"
                ));
            }
            let parameters = fill
                .parameters
                .unwrap_or_default()
                .into_iter()
                .map(|(parameter, gegeven)| {
                    indieningsgegeven(name, veld, &gegeven).map(|g| (parameter, g))
                })
                .collect::<Result<_, _>>()?;
            Ok(Systeemvulling::Bron {
                bron: from,
                parameters,
            })
        }
        (None, Some(value), None, None) => serde_json::to_value(&value)
            .map(Systeemvulling::Waarde)
            .map_err(|e| {
                format!("the UI spec: {name} fills '{veld}' with a value JSON cannot hold: {e}")
            }),
        (None, None, Some(gegeven), None) => {
            indieningsgegeven(name, veld, &gegeven).map(Systeemvulling::Indiening)
        }
        _ => Err(format!(
            "the UI spec: {name} fills '{veld}' by the system with more than one of \
             `from`, `value`, `submission` and `login`"
        )),
    }
}

/// What of the submission `gegeven` names, as `veld` of the element `name`
/// takes it.
fn indieningsgegeven(name: &str, veld: &str, gegeven: &str) -> Result<Indieningsgegeven, String> {
    Indieningsgegeven::lees(gegeven).ok_or_else(|| {
        format!(
            "the UI spec: {name} fills '{veld}' with `{gegeven}` of the submission; \
             the system knows `date`, `requested_decision` and `login_method`"
        )
    })
}

/// Per field the system fills, how, and the fields the form hides, over
/// every element. Two elements that fill a field by the system fill it the
/// same way, and no element asks a field another hides.
fn formulier(
    elements: &[ElementVelden],
) -> Result<(BTreeMap<String, Systeemvulling>, BTreeSet<String>), String> {
    let mut systeem: BTreeMap<String, (Systeemvulling, &str)> = BTreeMap::new();
    for element in elements {
        for (veld, vulling) in &element.systeem {
            match systeem.get(veld) {
                Some((eerder, door)) if eerder != vulling => {
                    return Err(format!(
                        "the UI spec: {door} and {} fill '{veld}' by the system in different ways",
                        element.name
                    ));
                }
                Some(_) => {}
                None => {
                    systeem.insert(veld.clone(), (vulling.clone(), &element.name));
                }
            }
        }
    }
    let verborgen: BTreeSet<String> = elements
        .iter()
        .flat_map(|e| e.verborgen.iter().cloned())
        .collect();
    for element in elements {
        if let Some(veld) = element.gevraagd.iter().find(|v| verborgen.contains(*v)) {
            return Err(format!(
                "the UI spec: {} asks '{veld}', which another element hides",
                element.name
            ));
        }
        if let Some(veld) = element.gevraagd.iter().find(|v| systeem.contains_key(*v)) {
            return Err(format!(
                "the UI spec: {} asks '{veld}', which the system fills",
                element.name
            ));
        }
    }
    let systeem = systeem.into_iter().map(|(v, (s, _))| (v, s)).collect();
    Ok((systeem, verborgen))
}

/// The view beside a decision that the element `name` (titled `titel`) makes
/// of its `fields`, or none when no field carries an `answer`.
fn weergave(name: &str, titel: Option<&str>, fields: &[Field]) -> Result<Option<Weergave>, String> {
    let mut antwoorden = Vec::new();
    for field in fields {
        let Some(answer) = &field.answer else {
            continue;
        };
        let veld = field.name.as_deref().unwrap_or_default();
        if veld.is_empty() {
            return Err(format!(
                "the UI spec: {name} shows an answer for a field without a `name`"
            ));
        }
        if field.fill.is_some() {
            return Err(format!(
                "the UI spec: {name} both fills '{veld}' and shows it as an answer; keep one"
            ));
        }
        if !regelrecht_law_model::is_fact_reference(&answer.from) {
            return Err(format!(
                "the UI spec: {name} shows '{veld}' from '{}', which is no \
                 <regelwerk>#<article>#<output>",
                answer.from
            ));
        }
        if answer.decision.is_empty() {
            return Err(format!(
                "the UI spec: {name} shows '{veld}' without the parameter that takes the decision"
            ));
        }
        antwoorden.push(Antwoord {
            veld: veld.to_string(),
            bron: answer.from.clone(),
            besluit: answer.decision.clone(),
        });
    }
    if antwoorden.is_empty() {
        return Ok(None);
    }
    let gevraagd = fields
        .iter()
        .filter(|f| {
            f.answer.is_none() && f.fill.is_none() && f.visibility.as_deref() == Some("asked")
        })
        .filter_map(|f| f.name.clone())
        .collect();
    Ok(Some(Weergave {
        naam: titel.map_or_else(|| name.to_string(), str::to_string),
        antwoorden,
        gevraagd,
    }))
}

/// The prefill of the elements of the older form.
fn older_form(elementen: Vec<OldElement>) -> Result<Vec<ElementVelden>, String> {
    let mut uit = Vec::new();
    for (i, element) in elementen.into_iter().enumerate() {
        let name = element_name(element.id.as_ref(), i);
        if element.fields.is_some() {
            return Err(format!(
                "the UI spec: {name} has `fields`, a key of the per-field form; \
                 put it under `elements`"
            ));
        }
        uit.push(ElementVelden {
            name,
            sources: element.prefill.into_iter().collect(),
            ..ElementVelden::default()
        });
    }
    Ok(uit)
}

/// The name of element `i` in a message: its id, whatever form that has.
fn element_name(id: Option<&Value>, i: usize) -> String {
    match id {
        Some(Value::String(id)) => id.clone(),
        Some(id) => serde_yaml_ng::to_string(id)
            .map(|t| t.trim().to_string())
            .unwrap_or_else(|_| format!("element {}", i + 1)),
        None => format!("element {}", i + 1),
    }
}

/// Every element's prefill as one map, checking each source and that no two
/// elements prefill a field from different sources.
fn merge(elements: Vec<ElementVelden>) -> Result<BTreeMap<String, String>, String> {
    let mut uit: BTreeMap<String, (String, String)> = BTreeMap::new();
    for element in elements {
        let naam = element.name;
        for (veld, bron) in element.sources {
            if !regelrecht_law_model::is_fact_reference(&bron) {
                return Err(format!(
                    "the UI spec: {naam} prefills '{veld}' from '{bron}', which is no \
                     <regelwerk>#<article>#<output>"
                ));
            }
            match uit.get(&veld) {
                Some((eerder, door)) if *eerder != bron => {
                    return Err(format!(
                        "the UI spec: {door} prefills '{veld}' from '{eerder}', {naam} from \
                         '{bron}'"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld, (bron, naam.clone()));
                }
            }
        }
    }
    Ok(uit
        .into_iter()
        .map(|(veld, (bron, _))| (veld, bron))
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_column_links_web_addresses_only_when_it_says_so() {
        let kolom: TableColumn =
            serde_yaml_ng::from_str("{name: bron, label: Bron, link: true}").unwrap();
        assert_eq!(kolom.link, ColumnLink::Flag(true));
        assert_eq!(
            serde_json::to_value(&kolom).unwrap(),
            serde_json::json!({ "name": "bron", "label": "Bron", "link": true })
        );
        let kolom: TableColumn = serde_yaml_ng::from_str("{name: bron}").unwrap();
        assert!(kolom.link.is_off());
        // Without it the column leaves the key out, as before.
        assert_eq!(
            serde_json::to_value(&kolom).unwrap(),
            serde_json::json!({ "name": "bron" })
        );
    }

    /// A generic layer and the layer of one executor that fills it in, as two
    /// documents: the elements merge, and the tables follow from the parts.
    const GELAAGD: &str = r#"
status: concept
elements:
  - id: G1
    element: aanvraag
    role: aanvrager
    pattern: {name: form}
    fields:
      - {name: naam_aanvrager}
      - {name: adres_aanvrager}
  - id: G2
    element: ontvangst
    role: aanvrager
    fields: [{name: datum_ontvangst}]
---
elements:
  - id: E1
    element: aanvraagformulier
    builds_on: G1
    role: deelnemer
    basis: {policy: [{article: '3'}]}
    fields:
      - name: naam_aanvrager
        visibility: asked
        editable: true
        fill: {from: 'register#2#naam'}
        fill_as: suggestion
      - {name: plaatsen, visibility: shown, editable: false, fill: {by: system, from: 'regeling#4#plaatsen_per_wijk'}}
      - {name: nog_te_bouwen, to_build: {kind: outcome, article: 'regeling#4', reason: 'later'}}
    adds:
      - {part: plaatsen_per_wijk, place: gegevens, fields: [plaatsen], facts: ['telling#3#telling_ontvangen']}
    outcomes: [{name: aanvraag_volledig}]
  - id: E2
    element: telling_per_wijk
    role: behandelaar
    facts: ['telling#3#telling_ontvangen']
"#;

    #[test]
    fn a_column_may_link_its_value_to_the_address_in_another_field_of_the_row() {
        let tabel = |rows: &str, kolom: &str| {
            format!("elements:\n  - {{id: T, table: {{rows: {rows}, columns: [{kolom}]}}}}\n")
        };
        const FEIT: &str = "{fact: 'regeling_x#4#koppeling_voorgesteld'}";
        let s = lees(&tabel(
            FEIT,
            "{name: lijst, link: {url: bron_url, title: bron_omschrijving}}, {name: gebied, link: {url: bron_url}}",
        ))
        .unwrap();
        let to = s.tabellen[0].kolommen[0].link.to().unwrap();
        assert_eq!(to.url, "bron_url");
        assert_eq!(to.title.as_deref(), Some("bron_omschrijving"));
        // A screen gets it as the UI spec writes it.
        let json = serde_json::to_value(&s.tabellen[0].kolommen).unwrap();
        assert_eq!(
            json[0]["link"],
            serde_json::json!({"url": "bron_url", "title": "bron_omschrijving"})
        );
        assert_eq!(json[1]["link"], serde_json::json!({"url": "bron_url"}));
        let refused = [
            // No field, an empty one, an empty title, an unknown key, another value.
            tabel(FEIT, "{name: lijst, link: {title: bron_omschrijving}}"),
            tabel(FEIT, "{name: lijst, link: {url: ''}}"),
            tabel(FEIT, "{name: lijst, link: {url: bron_url, title: ''}}"),
            tabel(FEIT, "{name: lijst, link: {url: bron_url, target: nieuw}}"),
            tabel(FEIT, "{name: lijst, link: bron_url}"),
            // A table whose rows are no records of a fact, and a key of an item.
            tabel("{field: lijsten}", "{name: lijst, link: {url: bron_url}}"),
            tabel(
                FEIT,
                "{name: lijsten, columns: [{name: lijst, link: {url: bron_url}}]}",
            ),
        ];
        for spec in refused {
            assert!(lees(&spec).is_err(), "{spec}");
        }
    }
    #[test]
    fn a_table_of_a_fact_may_keep_to_the_records_of_the_submission() {
        let spec = lees(
            "elements: [{id: T, table: {rows: {fact: 'r#5#gekoppeld', submission: {nummer: nummer_opgegeven}}}}]",
        )
        .unwrap();
        assert_eq!(
            spec.tabellen[0].bij_indiening,
            BTreeMap::from([("nummer".to_string(), "nummer_opgegeven".to_string())])
        );
        let e =
            lees("elements: [{id: T, table: {rows: {field: f, submission: {a: b}}}}]").unwrap_err();
        assert!(e.contains("only a table of the records of a `fact`"), "{e}");
        let e = lees("elements: [{id: T, table: {rows: {fact: 'r#5#g', submission: {a: ''}}}}]")
            .unwrap_err();
        assert!(e.contains("name a key of a row and a field"), "{e}");
    }

    #[test]
    fn a_layered_ui_spec_merges_an_element_with_the_one_it_builds_on() {
        let spec = lees(GELAAGD).unwrap();
        let ids: Vec<&str> = spec.elementen.iter().map(|e| e.id.as_str()).collect();
        // G1 is filled in by E1 and drops out; G2 nobody fills in, so it stays.
        assert_eq!(ids, ["G2", "E1", "E2"]);
        let e1 = &spec.elementen[1];
        assert_eq!(e1.rol.as_deref(), Some("deelnemer"));
        assert_eq!(e1.bouwt_op.as_deref(), Some("G1"));
        assert_eq!(e1.rol_generiek.as_deref(), Some("aanvrager"));
        let velden: Vec<&str> = e1.velden.iter().map(|v| v.naam.as_str()).collect();
        assert_eq!(
            velden,
            [
                "naam_aanvrager",
                "adres_aanvrager",
                "plaatsen",
                "nog_te_bouwen"
            ]
        );
        assert_eq!(e1.velden[0].vulling.as_deref(), Some("voorinvulling"));
        assert_eq!(e1.velden[0].wijzigbaar, Some(true));
        assert!(e1.velden[3].te_bouwen);
        // The prefill and the system fill read as before.
        assert_eq!(spec.prefill["naam_aanvrager"], "register#2#naam");
        assert!(spec.systeem.contains_key("plaatsen"));
        assert_eq!(e1.delen[0].feiten, ["telling#3#telling_ontvangen"]);
    }

    #[test]
    fn a_part_with_fields_and_facts_and_an_element_with_facts_are_tables() {
        let spec = lees(GELAAGD).unwrap();
        let namen: Vec<&str> = spec.tabellen.iter().map(|t| t.naam.as_str()).collect();
        assert_eq!(namen, ["E1.plaatsen", "E2.telling#3#telling_ontvangen"]);
        let veld = &spec.tabellen[0];
        assert_eq!(veld.veld.as_deref(), Some("plaatsen"));
        assert_eq!(veld.rol.as_deref(), Some("deelnemer"));
        assert_eq!(
            veld.rol_generiek.as_deref(),
            Some("aanvrager"),
            "the role of the generic element tells the side"
        );
        assert_eq!(veld.herkomst[0].fact, "telling#3#telling_ontvangen");
        assert!(
            veld.herkomst[0].on.is_empty(),
            "matched on the keys a row and a record share"
        );
        let feit = &spec.tabellen[1];
        assert_eq!(feit.feit.as_deref(), Some("telling#3#telling_ontvangen"));
        assert_eq!(feit.rol.as_deref(), Some("behandelaar"));
    }

    #[test]
    fn one_document_without_builds_on_reads_as_before() {
        let een = "elements:\n  - id: UI1\n    fields:\n      - {name: a, fill: {from: 'r#1#a'}}\n";
        let spec = lees(een).unwrap();
        assert_eq!(spec.prefill["a"], "r#1#a");
        assert_eq!(spec.elementen.len(), 1);
        assert!(spec.tabellen.is_empty());
    }

    #[test]
    fn every_element_adds_its_fields_and_other_keys_are_left_alone() {
        let tekst = "
status: concept
elementen:
  - id: UI1
    regel: {beleid: [{artikel: '6'}]}
    prefill:
      naam: 'r#5h#naam'
      zetels: 'r#5g#zetels'
    nog_te_bouwen:
      - {naam: x, soort: parameter, artikel: 'r#6', reden: later}
  - id: UI5
    prefill:
      naam: 'r#5h#naam'
  - id: UI2
";
        let uit = prefill(tekst).unwrap();
        assert_eq!(
            uit,
            BTreeMap::from([
                ("naam".to_string(), "r#5h#naam".to_string()),
                ("zetels".to_string(), "r#5g#zetels".to_string()),
            ])
        );
    }

    #[test]
    fn the_per_field_form_reads_fill_from_and_leaves_other_keys_alone() {
        let tekst = "
status: concept
layer: example
elements:
  - id: UI1
    builds_on: G1
    basis: {policy: [{article: '6'}]}
    fields:
      - {name: jaar, visibility: asked, editable: true}
      - name: naam
        visibility: asked
        editable: true
        fill: {from: 'r#5h#naam'}
        basis: {law: [{regulation: w, article: '2'}]}
      - {name: kanaal, visibility: hidden, fill: {by: system}}
      - {name: bedrag, to_build: {kind: outcome, article: 'r#6', reason: later}}
    outcomes: [{name: volledig}]
  - id: UI5
    fields:
      - {name: naam, fill: {from: 'r#5h#naam'}}
      - {name: zetels, fill: {from: 'r#5g#zetels'}}
  - id: UI2
";
        let uit = prefill(tekst).unwrap();
        assert_eq!(
            uit,
            BTreeMap::from([
                ("naam".to_string(), "r#5h#naam".to_string()),
                ("zetels".to_string(), "r#5g#zetels".to_string()),
            ])
        );
    }

    #[test]
    fn both_forms_give_the_same_prefill() {
        let oud = "elementen: [{id: UI1, prefill: {naam: 'r#5h#naam'}}]";
        let nieuw = "elements: [{id: UI1, fields: [{name: naam, fill: {from: 'r#5h#naam'}}]}]";
        assert_eq!(prefill(oud).unwrap(), prefill(nieuw).unwrap());
    }

    #[test]
    fn an_element_with_a_number_for_its_id_is_named_by_it() {
        let e = prefill("elementen: [{id: 5, prefill: {naam: 'r#5h'}}]").unwrap_err();
        assert!(e.contains("5 prefills 'naam'"), "{e}");
        let e = prefill("elements: [{id: 5, fields: [{name: naam, fill: {from: 'r#5h'}}]}]")
            .unwrap_err();
        assert!(e.contains("5 prefills 'naam'"), "{e}");
    }

    #[test]
    fn a_spec_without_either_list_is_refused_not_read_as_empty() {
        let e = prefill("status: concept").unwrap_err();
        assert!(e.contains("no `elements`"), "{e}");
        // A misspelt list is no list.
        let e = prefill("element: [{id: UI1}]").unwrap_err();
        assert!(e.contains("no `elements`"), "{e}");
    }

    #[test]
    fn an_empty_list_prefills_nothing() {
        assert!(prefill("elements: []").unwrap().is_empty());
        assert!(prefill("elementen: []").unwrap().is_empty());
    }

    #[test]
    fn a_spec_that_mixes_the_forms_is_refused() {
        let e = prefill("elements: []\nelementen: []").unwrap_err();
        assert!(e.contains("both"), "{e}");
        let e = prefill("elements: [{id: UI1, prefill: {naam: 'r#5h#naam'}}]").unwrap_err();
        assert!(e.contains("UI1 has `prefill`"), "{e}");
        let e = prefill("elementen: [{id: UI1, fields: []}]").unwrap_err();
        assert!(e.contains("UI1 has `fields`"), "{e}");
    }

    #[test]
    fn a_fill_with_a_misspelt_or_no_key_is_refused() {
        let e = prefill("elements: [{id: UI1, fields: [{name: naam, fill: {form: 'r#5h#naam'}}]}]")
            .unwrap_err();
        assert!(e.contains("unknown field `form`"), "{e}");
        let e = prefill("elements: [{id: UI1, fields: [{name: naam, fill: {}}]}]").unwrap_err();
        assert!(e.contains("neither `from` nor `by`"), "{e}");
    }

    #[test]
    fn the_system_fills_from_the_login_a_source_a_value_or_the_submission() {
        let tekst = "
elements:
  - id: UI1
    fields:
      - {name: naam, visibility: asked, editable: true, fill: {from: 'r#5h#naam'}}
      - {name: nummer, visibility: shown, fill: {by: system}}
      - {name: elektronisch, visibility: hidden, fill: {by: system, from: 'r#6#langs_portaal'}}
      - {name: kanaal, visibility: hidden, fill: {by: system, value: portaal}}
      - {name: dagtekening, visibility: shown, fill: {by: system, submission: date}}
      - {name: gevraagd, visibility: shown, fill: {by: system, submission: requested_decision}}
      - {name: termijn, visibility: hidden}
";
        let spec = lees(tekst).unwrap();
        // A field the system fills is no prefill: the applicant does not change it.
        assert_eq!(
            spec.prefill,
            BTreeMap::from([("naam".to_string(), "r#5h#naam".to_string())])
        );
        assert_eq!(
            spec.systeem,
            BTreeMap::from([
                ("nummer".to_string(), Systeemvulling::Inloggen),
                (
                    "elektronisch".to_string(),
                    Systeemvulling::Bron {
                        bron: "r#6#langs_portaal".into(),
                        parameters: BTreeMap::new(),
                    }
                ),
                (
                    "kanaal".to_string(),
                    Systeemvulling::Waarde(serde_json::json!("portaal"))
                ),
                (
                    "dagtekening".to_string(),
                    Systeemvulling::Indiening(Indieningsgegeven::Datum)
                ),
                (
                    "gevraagd".to_string(),
                    Systeemvulling::Indiening(Indieningsgegeven::GevraagdBesluit)
                ),
            ])
        );
        assert_eq!(
            spec.verborgen,
            BTreeSet::from([
                "elektronisch".to_string(),
                "kanaal".to_string(),
                "termijn".to_string()
            ])
        );
    }

    #[test]
    fn the_system_fills_from_a_claim_of_the_login_and_a_source_on_the_submission() {
        let spec = lees(
            "elements:
              - id: UI1
                fields:
                  - {name: naam, visibility: shown, fill: {by: system, login: naam}}
                  - {name: middel, visibility: hidden, fill: {by: system, submission: login_method}}
                  - name: dagtekening
                    visibility: shown
                    fill:
                      by: system
                      from: 'b#9#dagtekening'
                      parameters: {datum_indiening: date, middel: login_method}",
        )
        .unwrap();
        assert_eq!(
            spec.systeem,
            BTreeMap::from([
                (
                    "dagtekening".to_string(),
                    Systeemvulling::Bron {
                        bron: "b#9#dagtekening".into(),
                        parameters: BTreeMap::from([
                            ("datum_indiening".to_string(), Indieningsgegeven::Datum),
                            ("middel".to_string(), Indieningsgegeven::Inlogmiddel),
                        ]),
                    }
                ),
                (
                    "middel".to_string(),
                    Systeemvulling::Indiening(Indieningsgegeven::Inlogmiddel)
                ),
                (
                    "naam".to_string(),
                    Systeemvulling::Inlogclaim("naam".into())
                ),
            ])
        );
        assert_eq!(Indieningsgegeven::Inlogmiddel.naam(), "login_method");
    }

    #[test]
    fn the_order_and_the_groups_of_the_fields_come_from_the_ui_spec() {
        let spec = lees(
            "elements:
              - id: UI1
                fields:
                  - {name: b, group: Uw gegevens}
                  - {name: a, group: Uw gegevens}
                  - {name: c}
              - id: UI2
                fields:
                  - {name: a}
                  - {name: d, group: Overig}",
        )
        .unwrap();
        assert_eq!(spec.volgorde, ["b", "a", "c", "d"]);
        assert_eq!(spec.teksten["a"].group.as_deref(), Some("Uw gegevens"));
        assert_eq!(spec.teksten["d"].group.as_deref(), Some("Overig"));
        assert!(!spec.teksten.contains_key("c"));
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, group: Een}]},
                        {id: UI2, fields: [{name: x, group: Twee}]}]",
        )
        .unwrap_err();
        assert!(
            e.contains("UI1 and UI2 give 'x' a different `group`"),
            "{e}"
        );
        assert!(lees("elementen: []").unwrap().volgorde.is_empty());
    }

    #[test]
    fn a_system_fill_that_does_not_read_is_refused() {
        let fout = |fill: &str| {
            lees(&format!(
                "elements: [{{id: UI1, fields: [{{name: x, fill: {fill}}}]}}]"
            ))
            .unwrap_err()
        };
        let e = fout("{by: system, from: 'r#6#a', value: 1}");
        assert!(e.contains("more than one of"), "{e}");
        let e = fout("{by: system, from: 'r#6'}");
        assert!(e.contains("which is no <regelwerk>"), "{e}");
        let e = fout("{by: system, submission: dag}");
        assert!(e.contains("`dag` of the submission"), "{e}");
        let e = fout("{value: portaal}");
        assert!(e.contains("without `by: system`"), "{e}");
        let e = fout("{login: naam}");
        assert!(e.contains("without `by: system`"), "{e}");
        let e = fout("{from: 'r#6#a', parameters: {d: date}}");
        assert!(e.contains("without `by: system`"), "{e}");
        let e = fout("{by: system, parameters: {d: date}}");
        assert!(e.contains("`parameters` without a source"), "{e}");
        let e = fout("{by: system, from: 'r#6#a', parameters: {d: dag}}");
        assert!(e.contains("`dag` of the submission"), "{e}");
        let e = fout("{by: system, login: naam, value: 1}");
        assert!(e.contains("more than one of"), "{e}");
        let e = fout("{by: system, login: ''}");
        assert!(e.contains("empty `login`"), "{e}");
        // A `by` the poc does not know is left to the register.
        assert!(lees("elements: [{id: UI1, fields: [{name: x, fill: {by: user}}]}]").is_ok());
        // `value: null` is an empty value, not the login.
        let spec =
            lees("elements: [{id: UI1, fields: [{name: x, fill: {by: system, value: null}}]}]")
                .unwrap();
        assert_eq!(
            spec.systeem["x"],
            Systeemvulling::Waarde(serde_json::Value::Null)
        );
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, visibility: asked, fill: {by: system}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("UI1 asks 'x' and fills it by the system"), "{e}");
        // A view beside a decision is no form, but a misspelling there is refused all the same.
        let e = lees(
            "elements: [{id: UI8, fields: [{name: s, answer: {from: 'b#2#s', decision: d}},
                                          {name: x, fill: {by: system, submission: dag}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("`dag` of the submission"), "{e}");
    }

    #[test]
    fn two_elements_that_disagree_on_a_field_of_the_form_are_refused() {
        let twee = |a: &str, b: &str| {
            lees(&format!(
                "elements: [{{id: UI1, fields: [{a}]}}, {{id: UI5, fields: [{b}]}}]"
            ))
            .unwrap_err()
        };
        let e = twee(
            "{name: x, fill: {by: system, value: 1}}",
            "{name: x, fill: {by: system, value: 2}}",
        );
        assert!(
            e.contains("UI1 and UI5 fill 'x' by the system in different ways"),
            "{e}"
        );
        let e = twee(
            "{name: x, fill: {by: system}}",
            "{name: x, fill: {from: 'r#5#x'}}",
        );
        assert!(
            e.contains("both prefills 'x' and fills it by the system"),
            "{e}"
        );
        let e = twee(
            "{name: x, fill: {by: system}}",
            "{name: x, visibility: asked}",
        );
        assert!(e.contains("UI5 asks 'x', which the system fills"), "{e}");
        let e = twee(
            "{name: x, visibility: hidden}",
            "{name: x, visibility: asked}",
        );
        assert!(
            e.contains("UI5 asks 'x', which another element hides"),
            "{e}"
        );
        // The same fill twice, as the form and the sheet that edits it, is one.
        let spec = lees(
            "elements: [{id: UI1, fields: [{name: x, fill: {by: system}}]},
                        {id: UI5, fields: [{name: x, fill: {by: system}}]}]",
        )
        .unwrap();
        assert_eq!(spec.systeem.len(), 1);
    }

    #[test]
    fn a_view_beside_a_decision_says_nothing_of_the_application_form() {
        let spec = lees(
            "elements: [{id: UI8, fields: [
                {name: s, answer: {from: 'b#2#s', decision: d}},
                {name: x, visibility: hidden, fill: {by: system}}]},
              {id: UI1, fields: [{name: x, visibility: asked}]}]",
        )
        .unwrap();
        assert!(spec.systeem.is_empty() && spec.verborgen.is_empty());
    }

    #[test]
    fn a_field_without_a_name_counts_only_when_it_is_prefilled() {
        let tekst = "elements: [{id: UI1, fields: [{to_build: {kind: outcome}}, {fill: {by: {kind: system}}}]}]";
        assert!(prefill(tekst).unwrap().is_empty());
        let e =
            prefill("elements: [{id: UI1, fields: [{fill: {from: 'r#5h#naam'}}]}]").unwrap_err();
        assert!(e.contains("UI1 fills a field without a `name`"), "{e}");
        let e = prefill("elements: [{id: UI1, fields: [{fill: {}}]}]").unwrap_err();
        assert!(e.contains("UI1 fills a field without a `name`"), "{e}");
    }

    #[test]
    fn a_field_may_say_how_a_screen_names_it_over_every_element() {
        let spec = lees(
            "elements:
              - id: UI1
                fields:
                  - {name: naam, label: Uw naam, fill: {from: 'r#5h#naam'}}
                  - {name: kenteken, help: Zoals op het kentekenbewijs}
              - id: UI2
                fields:
                  - {name: naam, help: Zoals in uw paspoort}
                  - {name: zonder}",
        )
        .unwrap();
        assert_eq!(
            spec.teksten,
            BTreeMap::from([
                (
                    "kenteken".to_string(),
                    Veldtekst {
                        label: None,
                        help: Some("Zoals op het kentekenbewijs".into()),
                        group: None,
                        record: None,
                        ..Veldtekst::default()
                    }
                ),
                (
                    "naam".to_string(),
                    Veldtekst {
                        label: Some("Uw naam".into()),
                        help: Some("Zoals in uw paspoort".into()),
                        group: None,
                        record: None,
                        ..Veldtekst::default()
                    }
                ),
            ])
        );
        // The older form has no fields, so no texts.
        assert!(lees("elementen: []").unwrap().teksten.is_empty());
    }

    #[test]
    fn a_field_may_say_how_many_lines_it_shows() {
        let spec = lees(
            "elements:
              - id: UI1
                fields: [{name: inhoud, lines: 6}]
              - id: UI2
                fields: [{name: inhoud, label: Inhoud, lines: 6}]",
        )
        .unwrap();
        let t = &spec.teksten["inhoud"];
        assert_eq!(t.lines, Some(6));
        assert_eq!(t.label.as_deref(), Some("Inhoud"));
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, lines: 3}]},
                        {id: UI2, fields: [{name: x, lines: 4}]}]",
        )
        .unwrap_err();
        assert!(
            e.contains("UI1 and UI2 give 'x' a different `lines`"),
            "{e}"
        );
        let e = lees("elements: [{id: UI1, fields: [{name: x, lines: 1}]}]").unwrap_err();
        assert!(e.contains("UI1 gives 'x' `lines: 1`"), "{e}");
    }

    #[test]
    fn two_elements_that_name_a_field_differently_are_refused() {
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, label: Een}]},
                        {id: UI2, fields: [{name: x, label: Twee}]}]",
        )
        .unwrap_err();
        assert!(
            e.contains("UI1 and UI2 give 'x' a different `label`"),
            "{e}"
        );
        // The element named is the one that gave the label, not one that gave only help.
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, help: Hulp}]},
                        {id: UI2, fields: [{name: x, label: Een}]},
                        {id: UI3, fields: [{name: x, label: Twee}]}]",
        )
        .unwrap_err();
        assert!(
            e.contains("UI2 and UI3 give 'x' a different `label`"),
            "{e}"
        );
        let e = lees("elements: [{id: UI1, fields: [{label: Een}]}]").unwrap_err();
        assert!(
            e.contains(
                "UI1 gives a `label`, `help`, `group`, `when_true`, `when_false`, `record` or `lines` to a field without a `name`"
            ),
            "{e}"
        );
        // The same text twice is one.
        let spec = lees(
            "elements: [{id: UI1, fields: [{name: x, label: Een}]},
                        {id: UI2, fields: [{name: x, label: Een}]}]",
        )
        .unwrap();
        assert_eq!(spec.teksten["x"].label.as_deref(), Some("Een"));
    }

    #[test]
    fn a_field_names_itself_otherwise_where_a_submission_is_shown() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - name: x
        group: Vraag de kaart aan als
        label: Bestuurder
        record: {group: Gevraagde kaart, label: Kaart als bestuurder}
      - {name: y, label: Naam}
",
        )
        .unwrap();
        let x = &spec.teksten["x"];
        assert_eq!(x.label.as_deref(), Some("Bestuurder"));
        let record = x.record.as_ref().unwrap();
        assert_eq!(record.label.as_deref(), Some("Kaart als bestuurder"));
        assert_eq!(record.group.as_deref(), Some("Gevraagde kaart"));
        // What `record` leaves out, the screen takes from the form.
        assert_eq!(record.help, None);
        assert!(!record.summary);
        assert_eq!(spec.teksten["y"].record, None);
        // A field in the summary of a record says so, also without a text of its own there.
        let spec =
            lees("elements: [{id: UI1, fields: [{name: x, record: {summary: true}}, {name: y}]}]")
                .unwrap();
        assert!(spec.teksten["x"].record.as_ref().unwrap().summary);
        assert!(!spec.teksten.contains_key("y"));
        // A yes-or-no value has its own words on such a screen.
        let spec = lees(
            "elements: [{id: UI1, fields: [{name: x, record: {when_true: Aangevraagd, when_false: Niet aangevraagd}}]}]",
        )
        .unwrap();
        let record = spec.teksten["x"].record.as_ref().unwrap();
        assert_eq!(record.when_true.as_deref(), Some("Aangevraagd"));
        assert_eq!(record.when_false.as_deref(), Some("Niet aangevraagd"));
        // And on a form, on the field itself; two elements that word it differently are refused.
        let spec = lees(
            "elements: [{id: UI1, fields: [{name: x, when_true: Achterwege, when_false: Nodig}]}]",
        )
        .unwrap();
        assert_eq!(spec.teksten["x"].when_true.as_deref(), Some("Achterwege"));
        assert_eq!(spec.teksten["x"].when_false.as_deref(), Some("Nodig"));
        assert!(spec.teksten["x"].record.is_none());
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, when_true: Een}]},
                        {id: UI2, fields: [{name: x, when_true: Twee}]}]",
        )
        .unwrap_err();
        assert!(e.contains("`when_true`"), "{e}");
        // Two elements that name one field differently on such a screen are refused.
        let e = lees(
            "elements: [{id: UI1, fields: [{name: x, record: {label: Een}}]},
                        {id: UI2, fields: [{name: x, record: {label: Twee}}]}]",
        )
        .unwrap_err();
        assert!(
            e.contains("UI1 and UI2 give 'x' a different `record.label`"),
            "{e}"
        );
        let e =
            lees("elements: [{id: UI1, fields: [{name: x, record: {titel: Een}}]}]").unwrap_err();
        assert!(e.contains("titel"), "{e}");
        let e = lees("elements: [{id: UI1, fields: [{record: {label: Een}}]}]").unwrap_err();
        assert!(
            e.contains("`record` or `lines` to a field without a `name`"),
            "{e}"
        );
    }

    #[test]
    fn a_field_the_screen_asks_in_parts_names_its_inputs() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - name: adres
        label: Adres
        parts:
          - {name: straat_huisnummer, label: Straat en huisnummer, autocomplete: street-address}
          - {name: postcode, label: Postcode, autocomplete: postal-code, keyboard: text, width: 12ch}
",
        )
        .unwrap();
        let delen = &spec.delen["adres"];
        assert_eq!(delen.len(), 2);
        assert_eq!(delen[0].naam, "straat_huisnummer");
        assert_eq!(delen[0].autocomplete.as_deref(), Some("street-address"));
        assert_eq!(delen[1].keyboard.as_deref(), Some("text"));
        assert_eq!(delen[1].width.as_deref(), Some("12ch"));
        // The field itself stays one field of the law; only the screen splits it.
        assert_eq!(spec.volgorde, ["adres"]);
        assert_eq!(spec.teksten["adres"].label.as_deref(), Some("Adres"));
    }

    #[test]
    fn parts_on_a_field_the_applicant_does_not_type_are_refused() {
        let gevuld = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: adres, fill: {by: system}, parts: [{name: postcode}]}
",
        )
        .unwrap_err();
        assert!(
            gevuld.contains("gives 'adres' `parts` and fills it"),
            "{gevuld}"
        );
        let verborgen = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: adres, visibility: hidden, parts: [{name: postcode}]}
",
        )
        .unwrap_err();
        assert!(
            verborgen.contains("gives 'adres' `parts` and hides it"),
            "{verborgen}"
        );
        let naamloos =
            lees("elements: [{id: UI1, fields: [{parts: [{name: postcode}]}]}]").unwrap_err();
        assert!(
            naamloos.contains("`parts` to a field without a `name`"),
            "{naamloos}"
        );
        let dubbel = lees(
            "elements: [{id: UI1, fields: [{name: adres, parts: [{name: postcode}, {name: postcode}]}]}]",
        )
        .unwrap_err();
        assert!(dubbel.contains("the part 'postcode' twice"), "{dubbel}");
    }

    #[test]
    fn a_field_the_form_requires_is_named_whatever_the_law_lets_be_empty() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: adres, required: true, parts: [{name: postcode}]}
      - {name: telefoon}
  - id: UI2
    fields:
      - {name: naam, required: true}
",
        )
        .unwrap();
        assert_eq!(
            spec.verplicht
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["adres", "naam"]
        );
    }

    #[test]
    fn a_required_field_the_applicant_does_not_give_is_refused() {
        let gevuld = lees(
            "elements: [{id: UI1, fields: [{name: naam, required: true, fill: {by: system}}]}]",
        )
        .unwrap_err();
        assert!(
            gevuld.contains("requires 'naam' and fills it by the system"),
            "{gevuld}"
        );
        // Required in one element, filled by the system in another: still refused.
        let elders = lees(
            "elements: [{id: UI1, fields: [{name: naam, required: true}]},
                        {id: UI2, fields: [{name: naam, fill: {by: system}}]}]",
        )
        .unwrap_err();
        assert!(elders.contains("requires 'naam'"), "{elders}");
        let verborgen = lees(
            "elements: [{id: UI1, fields: [{name: naam, required: true, visibility: hidden}]}]",
        )
        .unwrap_err();
        assert!(
            verborgen.contains("requires 'naam' and hides it"),
            "{verborgen}"
        );
        let naamloos = lees("elements: [{id: UI1, fields: [{required: true}]}]").unwrap_err();
        assert!(
            naamloos.contains("requires a field without a `name`"),
            "{naamloos}"
        );
    }

    #[test]
    fn two_sources_for_one_field_are_refused() {
        let tekst = "
elementen:
  - {id: UI1, prefill: {naam: 'r#5h#naam'}}
  - {id: UI5, prefill: {naam: 'r#5#naam'}}
";
        let e = prefill(tekst).unwrap_err();
        assert!(
            e.contains("UI1 prefills 'naam' from 'r#5h#naam', UI5 from 'r#5#naam'"),
            "{e}"
        );
        let tekst = "
elements:
  - {id: UI1, fields: [{name: naam, fill: {from: 'r#5h#naam'}}]}
  - {id: UI5, fields: [{name: naam, fill: {from: 'r#5#naam'}}]}
";
        let e = prefill(tekst).unwrap_err();
        assert!(
            e.contains("UI1 prefills 'naam' from 'r#5h#naam', UI5 from 'r#5#naam'"),
            "{e}"
        );
    }

    #[test]
    fn a_source_that_is_no_output_reference_is_refused() {
        let e = prefill("elementen: [{prefill: {naam: 'r#5h'}}]").unwrap_err();
        assert!(e.contains("element 1 prefills 'naam' from 'r#5h'"), "{e}");
        assert!(prefill("elementen: 3").is_err());
    }

    #[test]
    fn an_element_with_answers_is_a_view_beside_a_decision() {
        let tekst = "
elements:
  - id: UI1
    fields: [{name: naam, fill: {from: 'r#5h#naam'}}]
  - id: UI8
    element: stand van de betaling
    role: behandelaar
    fields:
      - {name: rente, visibility: asked}
      - {name: saldo, visibility: shown, answer: {from: 'b#2#saldo', decision: besluit}}
      - {name: kanaal, visibility: asked, fill: {by: system}}
      - {name: geen, visibility: hidden}
";
        let spec = lees(tekst).unwrap();
        assert_eq!(spec.prefill.len(), 1);
        assert_eq!(
            spec.weergaven,
            vec![Weergave {
                naam: "stand van de betaling".into(),
                antwoorden: vec![Antwoord {
                    veld: "saldo".into(),
                    bron: "b#2#saldo".into(),
                    besluit: "besluit".into(),
                }],
                gevraagd: vec!["rente".into()],
            }]
        );
        // Without a name of its own the view goes by its id.
        let spec = lees(
            "elements: [{id: UI9, fields: [{name: s, answer: {from: 'b#2#s', decision: d}}]}]",
        )
        .unwrap();
        assert_eq!(spec.weergaven[0].naam, "UI9");
    }

    #[test]
    fn an_answer_that_does_not_read_is_refused() {
        let e = lees(
            "elements: [{id: UI8, fields: [{name: s, answer: {form: 'b#2#s', decision: d}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("unknown field `form`"), "{e}");
        let e =
            lees("elements: [{id: UI8, fields: [{name: s, answer: {from: 'b#2', decision: d}}]}]")
                .unwrap_err();
        assert!(e.contains("UI8 shows 's' from 'b#2'"), "{e}");
        let e = lees(
            "elements: [{id: UI8, fields: [{name: s, fill: {by: system}, answer: {from: 'b#2#s', decision: d}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("both fills 's'"), "{e}");
        let e = lees("elements: [{id: UI8, fields: [{answer: {from: 'b#2#s', decision: d}}]}]")
            .unwrap_err();
        assert!(e.contains("without a `name`"), "{e}");
        let e = lees(
            "elements: [{id: UI8, fields: [{name: s, answer: {from: 'b#2#s', decision: ''}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("without the parameter"), "{e}");
        let twee = "elements: [{id: A, element: x, fields: [{name: s, answer: {from: 'b#2#s', decision: d}}]},
                               {id: B, element: x, fields: [{name: t, answer: {from: 'b#2#t', decision: d}}]}]";
        assert!(lees(twee).unwrap_err().contains("two elements"));
    }

    #[test]
    fn a_record_may_leave_a_field_off_its_overview() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: kanaal, record: {hidden: true}}
      - {name: bijlagen, label: Bijlagen, record: {group: Bijlagen, hidden: true}}
      - {name: naam, label: Naam}
",
        )
        .unwrap();
        let weg = |veld: &str| spec.teksten[veld].record.as_ref().is_some_and(|r| r.hidden);
        assert!(weg("kanaal"));
        assert!(weg("bijlagen"));
        assert_eq!(spec.teksten["bijlagen"].label.as_deref(), Some("Bijlagen"));
        assert!(!weg("naam"));
        // Without the key nothing changes: the overview shows every field, as before.
        let json = serde_json::to_value(&spec.teksten["naam"]).unwrap();
        assert_eq!(json, serde_json::json!({"label": "Naam"}));
        let e =
            lees("elements: [{id: UI1, fields: [{name: a, record: {hide: true}}]}]").unwrap_err();
        assert!(e.contains("unknown field `hide`"), "{e}");
    }

    #[test]
    fn a_field_filled_with_the_requested_decision_names_an_article() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: gevraagde_beschikking, fill: {by: system, submission: requested_decision}, label: Gevraagd besluit}
      - {name: dagtekening, fill: {by: system, submission: date}}
",
        )
        .unwrap();
        assert!(spec.teksten["gevraagde_beschikking"].names_article);
        assert_eq!(
            spec.teksten["gevraagde_beschikking"].label.as_deref(),
            Some("Gevraagd besluit")
        );
        assert!(!spec.teksten.contains_key("dagtekening"));
    }

    #[test]
    fn an_element_may_offer_a_search_in_the_work_queue() {
        assert!(!lees("elements: [{id: UI1}]").unwrap().werkvoorraad_zoeken);
        let spec =
            lees("elements: [{id: A, queue_search: false}, {id: B, queue_search: true}]").unwrap();
        assert!(spec.werkvoorraad_zoeken);
        let e = lees("elements: [{id: A, queue_search: ja}]").unwrap_err();
        assert!(e.contains("boolean"), "{e}");
    }

    #[test]
    fn an_element_may_give_the_decider_a_list_with_a_sample() {
        assert_eq!(lees("elements: [{id: UI1}]").unwrap().beslislijst, None);
        assert_eq!(
            lees("elements: [{id: A, decide_list: true}]")
                .unwrap()
                .beslislijst,
            Some(Beslislijst { steekproef: None })
        );
        assert_eq!(
            lees("elements: [{id: A, decide_list: {sample: 10}}, {id: B, decide_list: false}]")
                .unwrap()
                .beslislijst,
            Some(Beslislijst {
                steekproef: Some(10)
            })
        );
        for fout in [
            "elements: [{id: A, decide_list: {sample: 120}}]",
            "elements: [{id: A, decide_list: {rate: 0.1}}]",
            "elements: [{id: A, decide_list: {sample: 10}}, {id: B, decide_list: {sample: 20}}]",
        ] {
            assert!(lees(fout).is_err(), "{fout}");
        }
    }

    #[test]
    fn an_element_may_let_an_employee_enter_an_application_received_on_paper() {
        assert_eq!(lees("elements: [{id: UI1}]").unwrap().papieren_invoer, None);
        assert_eq!(
            lees("elements: [{id: A, paper_intake: true}]")
                .unwrap()
                .papieren_invoer,
            Some(PapierenInvoer::default())
        );
        assert_eq!(
            lees(
                "elements: [{id: A, paper_intake: {field: kanaal, value: papier}}, \
                 {id: B, paper_intake: false}]"
            )
            .unwrap()
            .papieren_invoer,
            Some(PapierenInvoer {
                kanaal: Some(Kanaalveld {
                    veld: "kanaal".into(),
                    waarde: serde_json::json!("papier"),
                }),
                overtypt: Vec::new(),
            })
        );
        for fout in [
            "elements: [{id: A, paper_intake: {field: kanaal}}]",
            "elements: [{id: A, paper_intake: {value: papier}}]",
            "elements: [{id: A, paper_intake: {field: ' ', value: papier}}]",
            "elements: [{id: A, paper_intake: {field: kanaal, value: [papier]}}]",
            "elements: [{id: A, paper_intake: {field: kanaal, value: papier, via: post}}]",
            "elements: [{id: A, paper_intake: yes please}]",
            "elements: [{id: A, paper_intake: {field: kanaal, value: papier}}, \
             {id: B, paper_intake: {field: kanaal, value: post}}]",
        ] {
            assert!(lees(fout).is_err(), "{fout}");
        }
    }

    #[test]
    fn an_element_may_hold_an_applicant_to_one_application_at_a_time() {
        assert_eq!(lees("elements: [{id: UI1}]").unwrap().een_lopend, None);
        assert_eq!(
            lees("elements: [{id: A, single_open: true}, {id: B, single_open: false}]")
                .unwrap()
                .een_lopend,
            Some(EenLopend::default())
        );
        let regel = lees(
            "elements: [{id: A, single_open: {per: [tijdvak, soort], after_decision: refuse, \
             message: 'Al aangevraagd voor {tijdvak}.'}}]",
        )
        .unwrap()
        .een_lopend
        .unwrap();
        assert_eq!(regel.per, ["tijdvak", "soort"]);
        assert_eq!(regel.na_besluit, NaBesluit::Refuse);
        assert_eq!(
            serde_json::to_value(&regel).unwrap(),
            serde_json::json!({
                "per": ["tijdvak", "soort"],
                "na_besluit": "refuse",
                "melding": "Al aangevraagd voor {tijdvak}.",
            })
        );
        // Without `after_decision` a decided application stands in nobody's way.
        let regel = lees("elements: [{id: A, single_open: {per: [tijdvak]}}]")
            .unwrap()
            .een_lopend
            .unwrap();
        assert_eq!(regel.na_besluit, NaBesluit::Allow);
        assert_eq!(
            serde_json::to_value(&regel).unwrap(),
            serde_json::json!({ "per": ["tijdvak"], "na_besluit": "allow" })
        );
        // Without `per` in a map: every application of the applicant, with the other keys.
        assert!(
            lees("elements: [{id: A, single_open: {after_decision: refuse}}]")
                .unwrap()
                .een_lopend
                .unwrap()
                .per
                .is_empty()
        );
        for fout in [
            "elements: [{id: A, single_open: {per: []}}]",
            "elements: [{id: A, single_open: {per: [' ']}}]",
            "elements: [{id: A, single_open: {per: [tijdvak, tijdvak]}}]",
            "elements: [{id: A, single_open: {per: tijdvak}}]",
            "elements: [{id: A, single_open: {per: [tijdvak], until: besluit}}]",
            "elements: [{id: A, single_open: {per: [tijdvak], after_decision: maybe}}]",
            "elements: [{id: A, single_open: {per: [tijdvak], message: ' '}}]",
            "elements: [{id: A, single_open: yes please}]",
            "elements: [{id: A, single_open: {per: [tijdvak]}}, \
             {id: B, single_open: {per: [soort]}}]",
        ] {
            assert!(lees(fout).is_err(), "{fout}");
        }
    }

    #[test]
    fn a_field_may_say_the_shape_of_its_value() {
        assert!(
            lees("elements: [{id: UI1, fields: [{name: rekening}]}]")
                .unwrap()
                .veldvorm
                .is_empty()
        );
        let spec = lees(
            "elements: [{id: UI1, fields: [{name: rekening, format: iban, required: true}, \
             {name: contact, format: email}]}, {id: UI2, fields: [{name: rekening, format: iban}]}]",
        )
        .unwrap();
        assert_eq!(
            spec.veldvorm,
            BTreeMap::from([
                ("contact".to_string(), Veldvorm::Email),
                ("rekening".to_string(), Veldvorm::Iban),
            ])
        );
        for (fout, waarom) in [
            (
                "elements: [{id: UI1, fields: [{name: woonplaats, format: postcode}]}]",
                "which is none of: email, iban",
            ),
            (
                "elements: [{id: UI1, fields: [{format: iban}]}]",
                "a field without a `name`",
            ),
            (
                "elements: [{id: UI1, fields: [{name: rekening, format: iban}]}, \
                 {id: UI2, fields: [{name: rekening, format: email}]}]",
                "different `format`",
            ),
            (
                "elements: [{id: UI1, fields: [{name: rekening, format: iban, fill: {by: system}}]}]",
                "fills it by the system",
            ),
            (
                "elements: [{id: UI1, fields: [{name: rekening, format: iban}]}, \
                 {id: UI2, fields: [{name: rekening, fill: {by: system, value: x}}]}]",
                "fills it by the system",
            ),
            (
                "elements: [{id: UI1, fields: [{name: rekening, format: iban, visibility: hidden}]}]",
                "hides it",
            ),
            (
                "elements: [{id: UI1, fields: [{name: akkoord, format: email, widget: checkbox}]}]",
                "asks it as a checkbox",
            ),
            (
                "elements: [{id: UI1, fields: [{name: rekening, format: iban, \
                 parts: [{name: land}, {name: nummer}]}]}]",
                "asks it in parts",
            ),
        ] {
            let e = lees(fout).unwrap_err();
            assert!(e.contains(waarom), "{fout}: {e}");
        }
    }

    #[test]
    fn a_record_may_say_its_ground_and_the_value_of_a_field_in_words() {
        let zonder =
            lees("elements: [{id: UI1, fields: [{name: gevraagd, record: {label: G}}]}]").unwrap();
        assert!(zonder.grondslag.is_empty());
        assert_eq!(
            zonder.teksten["gevraagd"].record.as_ref().unwrap().text,
            None
        );
        let spec = lees(
            "
elements:
  - id: UI1
    record_ground:
      'regeling_x#3': '{regeling_x#3} jo. {regeling_x#5|5} en {regeling_x#6|6}'
    fields:
      - name: gevraagd
        record:
          text: 'Bijdrage over {tijdvak} ({regeling_x#3})'
          on_form:
            'regeling_x#4': {text: 'Aanvulling over {tijdvak}'}
  - id: UI2
    record_ground: {'regeling_x#4': '{regeling_x#4} jo. {regeling_x#8|artikel 8}'}
    fields:
      - {name: gevraagd, record: {text: 'Bijdrage over {tijdvak} ({regeling_x#3})'}}
",
        )
        .unwrap();
        assert_eq!(
            spec.grondslag,
            BTreeMap::from([
                (
                    "regeling_x#3".to_string(),
                    "{regeling_x#3} jo. {regeling_x#5|5} en {regeling_x#6|6}".to_string()
                ),
                (
                    "regeling_x#4".to_string(),
                    "{regeling_x#4} jo. {regeling_x#8|artikel 8}".to_string()
                ),
            ])
        );
        assert_eq!(
            serde_json::to_value(&spec.teksten["gevraagd"]).unwrap(),
            serde_json::json!({ "record": {
                "text": "Bijdrage over {tijdvak} ({regeling_x#3})",
                "on_form": { "regeling_x#4": "Aanvulling over {tijdvak}" },
            } })
        );
        for (fout, waarom) in [
            (
                "elements: [{id: A, record_ground: Tekst}]",
                "a map of a form",
            ),
            ("elements: [{id: A, record_ground: {}}]", "names no form"),
            (
                "elements: [{id: A, record_ground: {application: Tekst}}]",
                "no <regelwerk>#<article>",
            ),
            (
                "elements: [{id: A, record_ground: {'regeling_x#3': ' '}}]",
                "is empty",
            ),
            (
                "elements: [{id: A, record_ground: {'regeling_x#3': '{geen artikel#3}'}}]",
                "no <regelwerk>#<article>",
            ),
            (
                "elements: [{id: A, record_ground: {'regeling_x#3': Een}}, \
                 {id: B, record_ground: {'regeling_x#3': Twee}}]",
                "different `record_ground`",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, record: {text: ''}}]}]",
                "is empty",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, record: {text: 'Over {tijdvak'}}]}]",
                "without its",
            ),
            (
                "elements: [{id: A, fields: [{record: {text: Tekst}}]}]",
                "a field without a `name`",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, record: {tekst: Tekst}}]}]",
                "unknown field",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, \
                 record: {on_form: {'regeling_x#4': {text: T, label: L}}}}]}]",
                "unknown field",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, \
                 record: {on_form: {decision: {text: T}}}}]}]",
                "no <regelwerk>#<article>",
            ),
            (
                "elements: [{id: A, fields: [{name: gevraagd, record: {text: Een}}]}, \
                 {id: B, fields: [{name: gevraagd, record: {text: Twee}}]}]",
                "a different text on a record",
            ),
        ] {
            let e = lees(fout).unwrap_err();
            assert!(e.contains(waarom), "{fout}: {e}");
        }
    }

    #[test]
    fn an_element_may_offer_a_filter_in_the_chronicle() {
        assert!(!lees("elements: [{id: UI1}]").unwrap().kroniek_filter);
        assert!(
            lees("elements: [{id: A, chronicle_filter: true}]")
                .unwrap()
                .kroniek_filter
        );
    }

    #[test]
    fn an_element_may_let_employees_keep_notes() {
        assert!(!lees("elements: [{id: UI1}]").unwrap().notities);
        assert!(lees("elements: [{id: A, notes: true}]").unwrap().notities);
        assert!(lees("elements: [{id: A, notes: nee}]").is_err());
    }

    #[test]
    fn an_element_may_name_the_outcome_that_holds_the_last_day_to_decide() {
        let spec = lees(
            "
elements:
  - {id: AWB8, deadline: beslistermijn_einddatum, fields: [{name: beslistermijn_einddatum}]}
  - {id: UI12, deadline: beslistermijn_einddatum}
",
        )
        .unwrap();
        assert_eq!(
            spec.uiterste_datum.as_deref(),
            Some("beslistermijn_einddatum")
        );
        assert_eq!(lees("elements: [{id: UI1}]").unwrap().uiterste_datum, None);
        let e = lees("elements: [{id: A, deadline: x}, {id: B, deadline: y}]").unwrap_err();
        assert!(e.contains("different `deadline`"), "{e}");
    }

    #[test]
    fn a_field_may_name_itself_differently_on_a_form_or_a_kind_of_form() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - name: bereikbaar
        label: Ik ben elektronisch bereikbaar
        on_form:
          decision: {label: Elektronisch bereikbaar verklaard, when_false: Niet verklaard}
          'awb#7:11': {label: Bereikbaar bij het bezwaar}
  - id: UI12
    fields:
      - {name: bereikbaar, on_form: {decision: {label: Elektronisch bereikbaar verklaard, when_false: Niet verklaard}}}
",
        )
        .unwrap();
        let t = &spec.teksten["bereikbaar"];
        assert_eq!(t.label.as_deref(), Some("Ik ben elektronisch bereikbaar"));
        assert_eq!(
            t.on_form["decision"].label.as_deref(),
            Some("Elektronisch bereikbaar verklaard")
        );
        assert_eq!(
            t.on_form["decision"].when_false.as_deref(),
            Some("Niet verklaard")
        );
        assert_eq!(
            t.on_form["awb#7:11"].label.as_deref(),
            Some("Bereikbaar bij het bezwaar")
        );
        assert!(
            lees("elements: [{id: UI1, fields: [{name: a, label: A}]}]")
                .unwrap()
                .teksten["a"]
                .on_form
                .is_empty()
        );
        let e =
            lees("elements: [{id: UI1, fields: [{name: a, on_form: {beslissing: {label: B}}}]}]")
                .unwrap_err();
        assert!(e.contains("`application` or `decision`"), "{e}");
        let e = lees("elements: [{id: UI1, fields: [{name: a, on_form: {decision: {titel: B}}}]}]")
            .unwrap_err();
        assert!(e.contains("unknown field `titel`"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, on_form: {decision: {label: B}}}]},
                        {id: UI2, fields: [{name: a, on_form: {decision: {label: C}}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("different texts `on_form` 'decision'"), "{e}");
    }

    #[test]
    fn a_yes_or_no_of_the_applicant_may_be_a_checkbox() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: bereikbaar, widget: checkbox, help: Hulp}
      - {name: verklaring, widget: checkbox, required: true}
      - {name: naam}
",
        )
        .unwrap();
        assert_eq!(
            spec.teksten["bereikbaar"].widget.as_deref(),
            Some("checkbox")
        );
        assert_eq!(
            spec.teksten["verklaring"].widget.as_deref(),
            Some("checkbox")
        );
        assert!(!spec.teksten.contains_key("naam"));
        let e = lees("elements: [{id: UI1, fields: [{name: a, widget: radio}]}]").unwrap_err();
        assert!(e.contains("knows `checkbox` and `choice`"), "{e}");
        let spec =
            lees("elements: [{id: UI1, fields: [{name: partner, widget: choice}]}]").unwrap();
        assert_eq!(spec.teksten["partner"].widget.as_deref(), Some("choice"));
    }

    #[test]
    fn the_applicant_may_confirm_a_prefill_with_a_checkbox() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - name: rekeningnummer
        fill: {from: 'beleid#11a#rekeningnummer_vorige'}
        confirm_prefill:
          label: 'Deze rekening klopt nog: {rekeningnummer}'
          help: Klopt zij niet, vul dan de nieuwe in.
          with: [tenaamstelling]
          as: rekening_bevestigd
      - {name: tenaamstelling, fill: {from: 'beleid#11a#tenaamstelling_vorige'}}
      - {name: rekening_bevestigd, visibility: hidden}
",
        )
        .unwrap();
        let b = &spec.bevestig_voorinvulling["rekeningnummer"];
        assert_eq!(b.label, "Deze rekening klopt nog: {rekeningnummer}");
        assert_eq!(b.with, ["tenaamstelling"]);
        assert_eq!(b.als.as_deref(), Some("rekening_bevestigd"));
        assert_eq!(
            serde_json::to_value(b).unwrap()["as"],
            serde_json::json!("rekening_bevestigd")
        );
        // Unchecked to start with, unless it says otherwise.
        assert!(!b.checked);
        assert!(serde_json::to_value(b).unwrap().get("checked").is_none());
        assert!(
            lees("elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}}]}]")
                .unwrap()
                .bevestig_voorinvulling
                .is_empty()
        );
        // Only a prefill that the form shows can be confirmed.
        let e = lees("elements: [{id: UI1, fields: [{name: a, confirm_prefill: {label: Klopt}}]}]")
            .unwrap_err();
        assert!(e.contains("does not prefill it"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}, confirm_prefill: {label: Klopt, with: [b]}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("'b'"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}, confirm_prefill: {label: Klopt, as: a}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("name a field of its own"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}, confirm_prefill: {label: ''}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("without a `label`"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}, confirm_prefill: {label: Klopt, als: x}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("unknown field `als`"), "{e}");
    }

    #[test]
    fn a_confirmation_of_a_prefill_may_start_checked() {
        let lees_met = |checked: &str| {
            lees(&format!(
                "elements: [{{id: UI1, fields: [{{name: a, fill: {{from: 'w#1#a'}}, confirm_prefill: {{label: Klopt, checked: {checked}}}}}]}}]"
            ))
        };
        let b = &lees_met("true").unwrap().bevestig_voorinvulling["a"];
        assert!(b.checked);
        assert_eq!(
            serde_json::to_value(b).unwrap()["checked"],
            serde_json::json!(true)
        );
        assert!(!lees_met("false").unwrap().bevestig_voorinvulling["a"].checked);
        let e = lees_met("ja").unwrap_err();
        assert!(e.contains("expected a boolean"), "{e}");
    }

    #[test]
    fn the_form_may_show_what_is_known_first_and_change_prefills_together() {
        let spec = lees(
            "
elements:
  - id: UI1
    known_first: true
    fields:
      - {name: lidnummer, fill: {from: 'register#2#lidnummer'}, edit_with: [vereniging, plaats]}
      - {name: vereniging, fill: {from: 'register#2#vereniging'}}
      - {name: plaats, fill: {from: 'register#2#plaats'}}
",
        )
        .unwrap();
        assert!(spec.bekend_eerst);
        assert_eq!(spec.samen_aanpassen["lidnummer"], ["vereniging", "plaats"]);
        // Without the keys, as before.
        let kaal =
            lees("elements: [{id: UI1, fields: [{name: a, fill: {from: 'w#1#a'}}]}]").unwrap();
        assert!(!kaal.bekend_eerst && kaal.samen_aanpassen.is_empty());
    }

    #[test]
    fn a_set_to_change_together_that_does_not_hold_is_refused() {
        let weigert = |velden: &str, verwacht: &str| {
            let e = lees(&format!("elements: [{{id: UI1, fields: [{velden}]}}]")).unwrap_err();
            assert!(e.contains(verwacht), "{velden}: {e}");
        };
        let a = "{name: a, fill: {from: 'w#1#a'}, edit_with: [b]}";
        // A field that does not exist in the UI spec, or is no prefill.
        weigert(a, "does not show it as a prefill");
        weigert(
            &format!("{a}, {{name: b}}"),
            "does not show it as a prefill",
        );
        weigert(
            &format!("{a}, {{name: b, fill: {{by: system}}}}"),
            "does not show it as a prefill",
        );
        // Not to change: hidden, confirmed with a checkbox, or a checkbox.
        weigert(
            &format!("{a}, {{name: b, fill: {{from: 'w#1#b'}}, visibility: hidden}}"),
            "does not show it as a prefill",
        );
        weigert(
            &format!(
                "{a}, {{name: b, fill: {{from: 'w#1#b'}}, confirm_prefill: {{label: Klopt}}}}"
            ),
            "does not show it as a prefill",
        );
        weigert(
            &format!("{a}, {{name: b, fill: {{from: 'w#1#b'}}, widget: checkbox}}"),
            "does not show it as a prefill",
        );
        // The field itself must be one to change too.
        weigert(
            "{name: a, edit_with: [b]}, {name: b, fill: {from: 'w#1#b'}}",
            "does not show it as a prefill",
        );
        weigert(
            "{name: a, fill: {from: 'w#1#a'}, edit_with: []}",
            "with no other field",
        );
        weigert(
            "{name: a, fill: {from: 'w#1#a'}, edit_with: [a]}",
            "with no other field",
        );
        weigert(
            "{fill: {from: 'w#1#a'}, edit_with: [b]}",
            "without a `name`",
        );
        // A field in two sets.
        weigert(
            "{name: a, fill: {from: 'w#1#a'}, edit_with: [c]}, {name: b, fill: {from: 'w#1#b'}, edit_with: [c]}, {name: c, fill: {from: 'w#1#c'}}",
            "in two sets",
        );
        weigert(
            "{name: a, fill: {from: 'w#1#a'}, edit_with: [b]}, {name: b, fill: {from: 'w#1#b'}, edit_with: [c]}, {name: c, fill: {from: 'w#1#c'}}",
            "in two sets",
        );
    }

    #[test]
    fn a_table_of_a_fact_may_make_a_row_per_item_of_a_list() {
        let spec = lees(
            "
elements:
  - id: T1
    table:
      rows: {fact: 'register_x#3#uitslag_vastgesteld', each: lijsten}
      columns:
        - {name: orgaan, label: Orgaan}
        - {name: aanduiding, label: Lijst}
        - {name: aantal, label: Aantal}
  - id: T2
    table:
      rows: {fact: 'register_x#3#uitslag_vastgesteld'}
      columns:
        - name: lijsten
          label: Lijsten
          columns: [{name: aanduiding, label: Lijst}, {name: aantal, label: Aantal}]
",
        )
        .unwrap();
        assert_eq!(spec.tabellen[0].elk.as_deref(), Some("lijsten"));
        assert_eq!(
            serde_json::to_value(&spec.tabellen[0]).unwrap()["elk"],
            serde_json::json!("lijsten")
        );
        assert_eq!(spec.tabellen[1].elk, None);
        assert_eq!(
            spec.tabellen[1].kolommen[0].columns[0].label.as_deref(),
            Some("Lijst")
        );
        for (rows, verwacht) in [
            (
                "{field: a, each: b}",
                "only a table of the records of a `fact`",
            ),
            ("{fact: 'w#1#f', each: ''}", "empty `each`"),
        ] {
            let e = lees(&format!("elements: [{{id: T, table: {{rows: {rows}}}}}]")).unwrap_err();
            assert!(e.contains(verwacht), "{rows}: {e}");
        }
        let e = lees(
            "elements: [{id: T, table: {rows: {fact: 'w#1#f'}, columns: [{name: a, columns: [{name: b, kleur: rood}]}]}}]",
        )
        .unwrap_err();
        assert!(e.contains("unknown field `kleur`"), "{e}");
    }

    #[test]
    fn a_field_may_show_what_a_rule_says_of_its_value() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - name: lidnummer
        check:
          from: 'regeling_x#4#lidnummer_bekend'
          messages:
            true: {tone: success, text: 'Lidnummer {lidnummer} is bekend.'}
            false: {tone: warning, text: 'Dit lidnummer kennen we niet.'}
            onbekend: {tone: info, text: 'Nog niet na te gaan.'}
            3: {tone: error, text: 'Drie.'}
          pending: 'We gaan het na.'
",
        )
        .unwrap();
        let c = &spec.controles["lidnummer"];
        assert_eq!(c.from, "regeling_x#4#lidnummer_bekend");
        assert_eq!(c.messages["true"].tone, Toon::Success);
        assert_eq!(c.messages["false"].text, "Dit lidnummer kennen we niet.");
        assert_eq!(c.messages["onbekend"].tone, Toon::Info);
        assert_eq!(c.messages["3"].tone, Toon::Error);
        assert_eq!(c.pending.as_deref(), Some("We gaan het na."));
        assert_eq!(
            serde_json::to_value(c).unwrap()["messages"]["false"],
            serde_json::json!({"tone": "warning", "text": "Dit lidnummer kennen we niet."})
        );
        // Without it, no check, as before.
        assert!(
            lees("elements: [{id: UI1, fields: [{name: a}]}]")
                .unwrap()
                .controles
                .is_empty()
        );
    }

    #[test]
    fn a_check_that_does_not_read_is_refused() {
        let weigert = |check: &str, verwacht: &str| {
            let e = lees(&format!(
                "elements: [{{id: UI1, fields: [{{name: a, check: {check}}}]}}]"
            ))
            .unwrap_err();
            assert!(e.contains(verwacht), "{check}: {e}");
        };
        let melding = "{true: {tone: info, text: Goed}}";
        weigert(
            &format!("{{from: 'w#1#x', messages: {melding}, als: y}}"),
            "unknown field `als`",
        );
        weigert(
            &format!("{{from: 'w#1', messages: {melding}}}"),
            "no <regelwerk>#<article>#<output>",
        );
        weigert("{from: 'w#1#x', messages: {}}", "without `messages`");
        weigert("{from: 'w#1#x'}", "missing field `messages`");
        weigert(
            "{from: 'w#1#x', messages: {true: {tone: loud, text: Goed}}}",
            "unknown variant `loud`",
        );
        weigert(
            "{from: 'w#1#x', messages: {true: {tone: info, text: Goed, kleur: rood}}}",
            "unknown field `kleur`",
        );
        weigert(
            "{from: 'w#1#x', messages: {true: {tone: info, text: ' '}}}",
            "empty `text`",
        );
        weigert(
            &format!("{{from: 'w#1#x', messages: {melding}, pending: ''}}"),
            "empty `pending`",
        );
        let e = lees(&format!(
            "elements: [{{id: UI1, fields: [{{check: {{from: 'w#1#x', messages: {melding}}}}}]}}]"
        ))
        .unwrap_err();
        assert!(e.contains("without a `name`"), "{e}");
        let e = lees(&format!(
            "elements:\n  - {{id: UI1, fields: [{{name: a, check: {{from: 'w#1#x', messages: {melding}}}}}]}}\n  - {{id: UI2, fields: [{{name: a, check: {{from: 'w#1#y', messages: {melding}}}}}]}}\n"
        ))
        .unwrap_err();
        assert!(e.contains("check 'a' differently"), "{e}");
        // Only a question of the form carries a check.
        let e = lees(&format!(
            "elements: [{{id: UI1, fields: [{{name: a, fill: {{by: system}}, check: {{from: 'w#1#x', messages: {melding}}}}}]}}]"
        ))
        .unwrap_err();
        assert!(e.contains("only a question of the form"), "{e}");
        let e = lees(&format!(
            "elements: [{{id: UI1, fields: [{{name: a, visibility: hidden, check: {{from: 'w#1#x', messages: {melding}}}}}]}}]"
        ))
        .unwrap_err();
        assert!(e.contains("only a question of the form"), "{e}");
    }

    #[test]
    fn a_field_may_name_the_applicant_on_a_list() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: naam_aanvrager, visibility: hidden, fill: {from: 'register#2#naam'}, display_name: true}
      - {name: adres}
  - id: UI2
    fields:
      - {name: naam_aanvrager, display_name: true}
",
        )
        .unwrap();
        assert_eq!(spec.weergavenaam.as_deref(), Some("naam_aanvrager"));
        // Without the key nothing is marked: a screen falls back on the login's name.
        let zonder = lees("elements: [{id: UI1, fields: [{name: naam_aanvrager}]}]").unwrap();
        assert_eq!(zonder.weergavenaam, None);
    }

    #[test]
    fn two_fields_that_name_the_applicant_are_refused() {
        let twee = lees(
            "elements: [{id: UI1, fields: [{name: naam, display_name: true}]},
                        {id: UI2, fields: [{name: bedrijfsnaam, display_name: true}]}]",
        )
        .unwrap_err();
        assert!(twee.contains("one field"), "{twee}");
        let naamloos = lees("elements: [{id: UI1, fields: [{display_name: true}]}]").unwrap_err();
        assert!(naamloos.contains("without a `name`"), "{naamloos}");
    }

    #[test]
    fn an_element_may_give_the_opening_sentence_of_the_form() {
        let spec = lees(
            "
elements:
  - {id: UI1, element: aanvraagformulier, intro: 'U vraagt een vergunning aan voor {jaar}.', fields: [{name: jaar}]}
  - {id: UI2, fields: [{name: besluit}]}
",
        )
        .unwrap();
        assert_eq!(
            spec.aanhef.as_deref(),
            Some("U vraagt een vergunning aan voor {jaar}.")
        );
        assert_eq!(lees("elements: [{id: UI1}]").unwrap().aanhef, None);
        // A generic element passes it on to the element that builds on it.
        let gelaagd = lees(
            "elements: [{id: G1, intro: 'Algemeen.'}]\n---\nelements: [{id: E1, builds_on: G1}]",
        )
        .unwrap();
        assert_eq!(gelaagd.aanhef.as_deref(), Some("Algemeen."));
        let twee = lees("elements: [{id: UI1, intro: a}, {id: UI2, intro: b}]").unwrap_err();
        assert!(twee.contains("different `intro`"), "{twee}");
    }

    #[test]
    fn an_element_may_put_the_decision_on_one_screen() {
        let direct =
            lees("elements: [{id: AWB3, element: besluit_nemen, decision_flow: direct}]").unwrap();
        assert!(direct.besluit_direct);
        // Without it, or with `steps`, the screen keeps its pages.
        assert!(!lees("elements: [{id: AWB3}]").unwrap().besluit_direct);
        assert!(
            !lees("elements: [{id: AWB3, decision_flow: steps}]")
                .unwrap()
                .besluit_direct
        );
        // Another word, and two elements that say different things, are refused.
        assert!(lees("elements: [{id: AWB3, decision_flow: fast}]").is_err());
        assert!(
            lees("elements: [{id: A, decision_flow: direct}, {id: B, decision_flow: steps}]")
                .is_err()
        );
    }

    #[test]
    fn an_element_may_ask_a_confirmation_before_a_decision() {
        let aan = lees("elements: [{id: AWB3, element: besluit_nemen, confirm: true}]").unwrap();
        assert_eq!(aan.bevestiging, Some(Bevestiging::default()));
        let met = lees(
            "elements: [{id: AWB3, confirm: {title: 'Zeker?', text: 'Over {naam}.', cancel: Terug}}]",
        )
        .unwrap();
        assert_eq!(
            met.bevestiging,
            Some(Bevestiging {
                title: Some("Zeker?".into()),
                text: Some("Over {naam}.".into()),
                confirm: None,
                cancel: Some("Terug".into()),
            })
        );
        // Without the key, or with `false`, a decision is recorded in one click.
        assert_eq!(lees("elements: [{id: AWB3}]").unwrap().bevestiging, None);
        assert_eq!(
            lees("elements: [{id: AWB3, confirm: false}]")
                .unwrap()
                .bevestiging,
            None
        );
        let verschreven = lees("elements: [{id: AWB3, confirm: {titel: x}}]").unwrap_err();
        assert!(verschreven.contains("confirm"), "{verschreven}");
        let twee =
            lees("elements: [{id: A, confirm: true}, {id: B, confirm: {title: x}}]").unwrap_err();
        assert!(twee.contains("different `confirm`"), "{twee}");
    }

    #[test]
    fn a_field_may_show_on_a_condition() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: eigen_rekening}
      - {name: tenaamstelling, required: true, visible_when: {field: eigen_rekening, equals: false}}
",
        )
        .unwrap();
        assert_eq!(
            spec.voorwaarden.get("tenaamstelling"),
            Some(&Voorwaarde {
                field: "eigen_rekening".into(),
                equals: serde_json::json!(false),
            })
        );
        // Required where it shows: the condition takes it off the form, and the requirement with it.
        assert!(spec.verplicht.contains("tenaamstelling"));
        assert!(
            lees("elements: [{id: UI1, fields: [{name: a}]}]")
                .unwrap()
                .voorwaarden
                .is_empty()
        );
    }

    #[test]
    fn a_finding_may_be_asked_on_a_condition_on_the_submission() {
        let spec = lees(
            "
elements:
  - id: UI1
    fields:
      - {name: kanaal, fill: {by: system, value: scherm}}
  - id: UI2
    fields:
      - {name: identiteit_gezien, label: Identiteitsbewijs ingezien, ask_when: {field: kanaal, equals: papier}}
",
        )
        .unwrap();
        assert_eq!(
            spec.vraag_als.get("identiteit_gezien"),
            Some(&Voorwaarde {
                field: "kanaal".into(),
                equals: serde_json::json!("papier"),
            })
        );
        // No question of a form: the form shows on no condition of it.
        assert!(spec.voorwaarden.is_empty());
        assert!(
            lees("elements: [{id: UI1, fields: [{name: a}]}]")
                .unwrap()
                .vraag_als
                .is_empty()
        );
    }

    #[test]
    fn a_finding_asked_on_a_condition_that_does_not_read_is_refused() {
        for (fout, waarom) in [
            (
                "elements: [{id: A, fields: [{name: a, ask_when: {field: b, is: true}}]}]",
                "unknown field `is`",
            ),
            (
                "elements: [{id: A, fields: [{name: a, ask_when: {field: a, equals: true}}]}]",
                "name another field",
            ),
            (
                "elements: [{id: A, fields: [{ask_when: {field: b, equals: true}}]}]",
                "without a `name`",
            ),
            (
                "elements: [{id: A, fields: [{name: a, fill: {by: system, value: true}, ask_when: {field: b, equals: true}}]}]",
                "fills it by the system or hides it",
            ),
            (
                "elements: [{id: A, fields: [{name: a, visibility: hidden, ask_when: {field: b, equals: true}}]}]",
                "fills it by the system or hides it",
            ),
            (
                "elements: [{id: A, fields: [{name: a, visible_when: {field: b, equals: true}, ask_when: {field: b, equals: true}}]}]",
                "both `visible_when` and `ask_when`",
            ),
            (
                "elements: [{id: A, fields: [{name: a, ask_when: {field: b, equals: true}}, {name: b, ask_when: {field: c, equals: true}}]}]",
                "a finding asked on a condition itself",
            ),
            (
                "elements: [{id: A, fields: [{name: a, ask_when: {field: b, equals: true}}]}, {id: B, fields: [{name: a, ask_when: {field: b, equals: false}}]}]",
                "on different conditions",
            ),
        ] {
            let e = lees(fout).unwrap_err();
            assert!(e.contains(waarom), "{fout}: {e}");
        }
    }

    #[test]
    fn an_employee_may_type_over_what_the_system_fills_on_paper() {
        let spec = |typed: &str| {
            lees(&format!(
                "
elements:
  - id: UI1
    paper_intake: {{field: kanaal, value: papier, typed: {typed}}}
    fields:
      - {{name: nummer, fill: {{by: system}}}}
      - {{name: naam, fill: {{by: system, login: naam}}}}
      - {{name: kanaal, fill: {{by: system, value: scherm}}}}
      - {{name: zetel, fill: {{by: system, from: 'wet#1#zetel'}}}}
      - {{name: jaar, fill: {{by: system, submission: date}}}}
      - {{name: vraag}}
"
            ))
        };
        assert_eq!(
            spec("[zetel, jaar]").unwrap().papieren_invoer,
            Some(PapierenInvoer {
                kanaal: Some(Kanaalveld {
                    veld: "kanaal".into(),
                    waarde: serde_json::json!("papier"),
                }),
                overtypt: vec!["zetel".into(), "jaar".into()],
            })
        );
        assert_eq!(
            spec("[]").unwrap().papieren_invoer.unwrap().overtypt,
            Vec::<String>::new()
        );
        for (typed, waarom) in [
            ("[vraag]", "the system does not fill it"),
            ("[onbekend]", "the system does not fill it"),
            ("[kanaal]", "came in on paper"),
            ("[nummer]", "the field the login fills"),
            ("[zetel, zetel]", "twice"),
            ("['']", "twice, or none"),
            ("zetel", "`typed`"),
        ] {
            let e = spec(typed).unwrap_err();
            assert!(e.contains(waarom), "{typed}: {e}");
        }
    }

    #[test]
    fn a_condition_that_does_not_read_is_refused() {
        let e =
            lees("elements: [{id: UI1, fields: [{name: a, visible_when: {field: b, is: true}}]}]")
                .unwrap_err();
        assert!(e.contains("unknown field `is`"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, visible_when: {field: a, equals: true}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("name another field"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, fill: {by: system}, visible_when: {field: b, equals: true}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("fills it by the system"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, visibility: hidden, visible_when: {field: b, equals: true}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("and hides it"), "{e}");
        let e = lees(
            "elements: [{id: UI1, fields: [{name: a, visible_when: {field: b, equals: true}}]},
                        {id: UI2, fields: [{name: a, visible_when: {field: b, equals: false}}]}]",
        )
        .unwrap_err();
        assert!(e.contains("different conditions"), "{e}");
    }

    #[test]
    fn an_element_may_give_a_standard_motivation_per_outcome() {
        let spec = lees(
            "
elements:
  - id: UI12
    motivation:
      field: motivering
      templates: {toekennen: 'Toegekend voor {jaar}.', afwijzen: 'Afgewezen.'}
      required_on: [afwijzen]
",
        )
        .unwrap();
        let m = spec.motivering.unwrap();
        assert_eq!(m.field, "motivering");
        assert_eq!(m.templates["toekennen"], "Toegekend voor {jaar}.");
        assert_eq!(m.required_on, ["afwijzen"]);
        assert_eq!(lees("elements: [{id: UI12}]").unwrap().motivering, None);
        let zonder_veld =
            lees("elements: [{id: UI12, motivation: {templates: {afwijzen: x}}}]").unwrap_err();
        assert!(zonder_veld.contains("field"), "{zonder_veld}");
        let leeg = lees("elements: [{id: UI12, motivation: {field: ''}}]").unwrap_err();
        assert!(leeg.contains("names no `field`"), "{leeg}");
        let verschreven =
            lees("elements: [{id: UI12, motivation: {field: m, required: [afwijzen]}}]")
                .unwrap_err();
        assert!(
            verschreven.contains("unknown field `required`"),
            "{verschreven}"
        );
    }

    #[test]
    fn a_letter_element_is_refused_for_the_message_spec() {
        let e =
            lees("elements: [{id: B, letter: {of: decision}, parts: [{id: x, place: dictum}]}]")
                .unwrap_err();
        assert!(e.contains("no element of the UI spec"), "{e}");
    }

    #[test]
    fn a_ui_spec_may_link_the_articles_of_a_regelwerk() {
        let spec = lees(
            "
law_links:
  - {law: wet_x, url: 'https://editor.example/wetten/{law}/{article}'}
  - {law: wet_y, url: 'https://editor.example/y/{article}', surfaces: [backoffice, burger]}
elements: [{id: UI1}]
",
        )
        .unwrap();
        assert_eq!(
            spec.wetlinks,
            [
                Wetlink {
                    law: "wet_x".into(),
                    url: "https://editor.example/wetten/{law}/{article}".into(),
                    // Without `surfaces` only the back office links.
                    surfaces: vec![Oppervlak::Backoffice],
                },
                Wetlink {
                    law: "wet_y".into(),
                    url: "https://editor.example/y/{article}".into(),
                    surfaces: vec![Oppervlak::Backoffice, Oppervlak::Burger],
                },
            ]
        );
        assert_eq!(
            serde_json::to_value(&spec.wetlinks[1]).unwrap(),
            serde_json::json!({"law": "wet_y", "url": "https://editor.example/y/{article}", "surfaces": ["backoffice", "burger"]})
        );
        // Without the key no regelwerk links, as before.
        assert!(lees("elements: [{id: UI1}]").unwrap().wetlinks.is_empty());
    }

    #[test]
    fn every_layer_of_a_ui_spec_may_link_a_regelwerk_of_its_own() {
        let spec = lees(&format!(
            "law_links: [{{law: wet_x, url: 'https://editor.example/{{law}}/{{article}}'}}]\n{GELAAGD}\
             law_links: [{{law: wet_y, url: 'https://editor.example/{{law}}/{{article}}'}}]\n"
        ))
        .unwrap();
        let wetten: Vec<&str> = spec.wetlinks.iter().map(|l| l.law.as_str()).collect();
        assert_eq!(wetten, ["wet_x", "wet_y"]);
        let twee = lees(&format!(
            "law_links: [{{law: wet_x, url: 'https://editor.example/a/{{article}}'}}]\n{GELAAGD}\
             law_links: [{{law: wet_x, url: 'https://editor.example/b/{{article}}'}}]\n"
        ))
        .unwrap_err();
        assert!(twee.contains("'wet_x' twice"), "{twee}");
    }

    #[test]
    fn a_link_to_an_article_is_refused_where_it_cannot_lead_to_one() {
        let fout = |links: &str| {
            lees(&format!("law_links: [{links}]\nelements: [{{id: UI1}}]")).unwrap_err()
        };
        let e = fout("{law: wet_x, url: 'editor.example/{article}'}");
        assert!(e.contains("no web address"), "{e}");
        let e = fout("{law: wet_x, url: 'https://editor.example/{law}'}");
        assert!(e.contains("put `{article}`"), "{e}");
        let e = fout("{law: wet_x, url: 'https://editor.example/{artikel}/{article}'}");
        assert!(e.contains("'{artikel}'"), "{e}");
        let e = fout("{law: '', url: 'https://editor.example/{article}'}");
        assert!(e.contains("names no `law`"), "{e}");
        let e = fout("{law: wet_x, url: 'https://editor.example/{article}', surfaces: []}");
        assert!(e.contains("no surface"), "{e}");
        let e = fout("{law: wet_x, url: 'https://editor.example/{article}', surfaces: [balie]}");
        assert!(e.contains("unknown variant `balie`"), "{e}");
        let e = fout("{law: wet_x, url: 'https://editor.example/{article}', label: x}");
        assert!(e.contains("unknown field `label`"), "{e}");
    }
}

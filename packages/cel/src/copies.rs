//! A hook on a fact another cell records (`applies_to.fact`, schema v0.8.27,
//! RFC-061): which records of this cell go to another cell as a copy, and
//! what a cell records when it receives one.
//!
//! A cell writes only its own chronicle. When an article hooks on a fact
//! this cell recorded and requires a fact `when` that another cell
//! establishes (`competent_authority`), the record goes to that cell as a
//! copy ([`Cell::copies_due`]). How it gets there is the business of
//! whoever runs the cells. The receiving cell runs its own articles with a
//! hook on that fact, on the values the copy holds, and records each fact
//! they require of it at once, holding `received` ([`Cell::receive`]). What
//! follows on that receipt is a hook on the receipt, in the receiving cell's
//! own chronicle ([`Cell::pending_facts`]).
//!
//! The receipt refers to the record of its own chronicle that the copied
//! record answers: the request this cell sent, when the copy is the answer
//! to it, or the receipt of the record the copy refers to. So `refers_to`
//! stays within a chronicle and `received` holds what came from outside.
//! Nothing lapses across cells by itself: a withdrawal is a fact of its own
//! that reaches the other cell the same way.

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, Value, json};

use crate::cell::Cell;
use crate::chronicle::{Afschrift, EXECUTOGRAM, Gram, Received};
use crate::error::{Result, refused};
use crate::pending::{establishes, hooks_on_fact, lapses, required_when};
use crate::reading;
use crate::shape;

/// The copies of this cell's records that other cells are to receive
/// ([`Cell::copies_due`]).
#[derive(Debug, Default)]
pub struct CopiesDue {
    /// Per copy the cell that receives it.
    pub copies: Vec<CopyDue>,
    /// The records of which a copy is due to a cell that is not among the
    /// cells taken along, with the fact that cell would record. A person
    /// takes those further, such as an expert who keeps no cell.
    pub without_cell: Vec<NoCell>,
}

/// A copy of a record of this cell for another cell.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyDue {
    /// The cell that receives it (its `recording_actor`).
    pub to: String,
    /// The copy.
    pub copy: Afschrift,
}

/// A record of which a copy is due to a cell that is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoCell {
    /// The record, by its id in this chronicle.
    pub record: String,
    /// The fact the receiving cell would record,
    /// `<regulation>#<article>#<fact>`.
    pub fact: String,
}

impl Cell {
    /// The copies of this cell's recorded facts that other cells are to
    /// receive (RFC-061). For each executogram that counts, every article
    /// with a hook on its fact, in force on the day it was recorded, that
    /// requires a fact `when` which another authority establishes: the copy
    /// goes to the one cell of `sphere` that authority names. A copy waits
    /// while a receipt it requires there has effects on the record it
    /// refers to and that cell holds no record the copy answers yet, as
    /// [`Cell::receive`] would refuse it. Whether that
    /// fact is required is for the receiving cell to say; this cell does not
    /// run its articles. Each record goes to a cell once, and not to a cell
    /// that already received it. Nothing is
    /// recorded, so this can be asked as often as needed; a copy a cell
    /// already received, it refuses ([`Cell::has_received`]). A copy on
    /// which the receiving cell required nothing leaves no trace there, so
    /// it is offered again each time.
    ///
    /// # Errors
    ///
    /// Refused when the authority names more than one cell of `sphere`: one
    /// record goes to one cell. And when the chronicle cannot be played to
    /// see which records count.
    pub fn copies_due(&self, service: &LawExecutionService, sphere: &[&Cell]) -> Result<CopiesDue> {
        let grams = self.grams();
        let undone = service.undone_records(&reading::chronicle_records(grams)?)?;
        let mut due = CopiesDue::default();
        for gram in grams
            .iter()
            .filter(|g| g.kind == EXECUTOGRAM && !lapses(grams, &undone, g))
        {
            let Some(name) = gram.fact.as_deref() else {
                continue;
            };
            let fact = format!("{}#{name}", gram.basis);
            let mut to: Vec<&str> = Vec::new();
            // A cell `receive` would refuse the copy for: it records all the
            // facts of one copy or none, so one such receipt holds it back.
            let mut held: Vec<&str> = Vec::new();
            for (law_id, number) in hooks_on_fact(service, &fact, gram.recorded_on) {
                let Some(article) = shape::article_on(service, &law_id, &number, gram.recorded_on)
                else {
                    continue;
                };
                for (required_name, _) in required_when(article) {
                    let Some(required) = article.required_fact(required_name) else {
                        continue;
                    };
                    if establishes(required, self.authority()) {
                        continue;
                    }
                    let receipt = format!("{law_id}#{number}#{required_name}");
                    let cells: Vec<&Cell> = sphere
                        .iter()
                        .copied()
                        .filter(|c| c.recording_actor() != self.recording_actor())
                        .filter(|c| shape::names(required, c.authority()))
                        .collect();
                    match cells.as_slice() {
                        [] => due.without_cell.push(NoCell {
                            record: gram.id.clone(),
                            fact: receipt,
                        }),
                        [cell] => {
                            let actor = cell.recording_actor();
                            if cell.has_received(self.recording_actor(), &gram.id) {
                                // Received already: nothing is due.
                            } else if self.has_nothing_to_affect(required, gram, cell) {
                                held.push(actor);
                            } else if !to.contains(&actor) {
                                to.push(actor);
                            }
                        }
                        several => {
                            let names: Vec<&str> =
                                several.iter().map(|c| c.recording_actor()).collect();
                            return Err(refused(format!(
                                "the fact '{}' ({fact}) goes to the cell that records {receipt}, \
                                 and {} cells do: {}; one record goes to one cell",
                                gram.id,
                                names.len(),
                                names.join(", ")
                            )));
                        }
                    }
                }
            }
            for cell in to.into_iter().filter(|c| !held.contains(c)) {
                due.copies.push(CopyDue {
                    to: cell.to_string(),
                    copy: self.copy_of_fact(gram),
                });
            }
        }
        Ok(due)
    }

    /// Whether the receipt `required` that `cell` would record of `gram` has
    /// effects on the record it refers to, while `cell` holds no record the
    /// copy answers ([`Cell::answered`]). `receive` refuses such a receipt,
    /// so the copy waits until the record it answers is there: a withdrawal
    /// of a request that never reached that cell, or that left no trace
    /// there, is not offered.
    fn has_nothing_to_affect(
        &self,
        required: &regelrecht_law_model::ArticleRequirement,
        gram: &Gram,
        cell: &Cell,
    ) -> bool {
        required.effects.is_some() && cell.answered(self.about_of(gram).as_ref()).is_none()
    }

    /// A copy of `gram`, a fact this cell recorded, for another cell
    /// (RFC-061). Its value holds the article, the fact and the fields: a
    /// fact is not taken again, so the receiving cell keeps what it gets.
    /// `about` names what the fact refers to, as the other cell knows it:
    /// what that record received, when it came from another cell, or else
    /// the record itself in this chronicle.
    pub(crate) fn copy_of_fact(&self, gram: &Gram) -> Afschrift {
        Afschrift {
            from: self.recording_actor().to_string(),
            gram: gram.clone(),
            value: json!({ "basis": gram.basis, "fact": gram.fact, "fields": gram.fields }),
            about: self.about_of(gram),
        }
    }

    /// What `gram` refers to, as another cell knows it: what that record
    /// received, when it came from another cell, or else the record itself
    /// in this chronicle. `None` when it refers to nothing.
    fn about_of(&self, gram: &Gram) -> Option<Received> {
        gram.refers_to.as_deref().map(|on| {
            self.grams()
                .iter()
                .find(|g| g.id == on)
                .and_then(|g| g.received.clone())
                .unwrap_or_else(|| Received {
                    from: self.recording_actor().to_string(),
                    id: on.to_string(),
                })
        })
    }

    /// Whether this cell already received the record `id` of the cell
    /// `from`: an executogram of it holds that as `received`.
    pub fn has_received(&self, from: &str, id: &str) -> bool {
        self.grams().iter().any(|g| {
            g.received
                .as_ref()
                .is_some_and(|r| r.from == from && r.id == id)
        })
    }

    /// Receive `copy`, a copy of a fact another cell recorded, on `on`
    /// (RFC-061). Every article with a hook on that fact, in force on `on`,
    /// runs on the values the copy holds; each fact it requires `when` that
    /// names this cell as who establishes it is recorded at once, with its
    /// fields by name from the article's outputs and the copy, holding
    /// `received`. It refers to the record of this chronicle that the copy
    /// answers, if there is one (see the module). The facts one copy requires
    /// are recorded together, or none of them. Returns what it recorded:
    /// nothing when no article requires a fact of this cell. Such a copy
    /// leaves no trace, so [`Cell::copies_due`] offers it again; receiving it
    /// again runs the articles again and changes nothing.
    ///
    /// # Errors
    ///
    /// Refused: a copy of what is no fact, a copy this cell made itself, a
    /// copy it already received, a day before the fact was recorded, and what
    /// recording the fact refuses, such as a field that cannot be absent and
    /// that neither the copy nor the article gives. Refused too when a fact
    /// with effects on the record it refers to would refer to nothing: the
    /// copy it answers has not arrived yet, such as a withdrawal before the
    /// request it withdraws.
    pub fn receive(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        copy: &Afschrift,
        on: NaiveDate,
    ) -> Result<Vec<Gram>> {
        let gram = &copy.gram;
        let Some(name) = gram.fact.as_deref().filter(|_| gram.kind == EXECUTOGRAM) else {
            return Err(refused(format!(
                "the copy of '{}' is a {}; a cell receives a fact of another cell this way, and a \
                 decision with record_submission or record_receipt",
                gram.id, gram.kind
            )));
        };
        if copy.from == self.recording_actor() || gram.recording_actor != copy.from {
            return Err(refused(format!(
                "the copy of '{}' comes from '{}' and was recorded by '{}'; the cell of '{}' \
                 receives a fact another cell recorded",
                gram.id,
                copy.from,
                gram.recording_actor,
                self.recording_actor()
            )));
        }
        if self.has_received(&copy.from, &gram.id) {
            return Err(refused(format!(
                "the fact '{}' of '{}' is already received; a copy is received once",
                gram.id, copy.from
            )));
        }
        if on < gram.recorded_on {
            return Err(refused(format!(
                "the fact '{}', recorded on {}, cannot be received on {on}",
                gram.id, gram.recorded_on
            )));
        }
        let fact = format!("{}#{name}", gram.basis);
        let refers_to = self.answered(copy.about.as_ref());
        let own = self.grams().to_vec();
        let mut recorded = Vec::new();
        // The articles as in force when the fact was recorded, as
        // `copies_due` chose them; the receipt itself is recorded on `on`.
        let law_on = gram.recorded_on;
        for (law_id, number) in hooks_on_fact(service, &fact, law_on) {
            let Some(article) = shape::article_on(service, &law_id, &number, law_on) else {
                continue;
            };
            let mine: Vec<(String, String)> = required_when(article)
                .filter(|(n, _)| {
                    article
                        .required_fact(n)
                        .is_some_and(|r| shape::names(r, self.authority()))
                })
                .map(|(n, w)| (n.to_string(), w.to_string()))
                .collect();
            if mine.is_empty() {
                continue;
            }
            let outputs = self.hook_outputs(
                service,
                sphere,
                (&law_id, &number),
                &gram.fields,
                law_on,
                own.clone(),
            )?;
            for (required_name, when) in mine {
                if outputs.get(&when) != Some(&Value::Bool(true)) {
                    continue;
                }
                let receipt = format!("{law_id}#{number}#{required_name}");
                let supplied: Map<String, Value> = shape::fact_fields(service, &receipt, on, None)?
                    .into_iter()
                    .filter_map(|f| {
                        let value = outputs.get(&f.name).or_else(|| gram.fields.get(&f.name));
                        value.cloned().map(|v| (f.name, v))
                    })
                    .collect();
                let required = article.required_fact(&required_name);
                if refers_to.is_none()
                    && copy.about.is_none()
                    && required.is_some_and(|r| r.effects.is_some())
                {
                    return Err(refused(format!(
                        "the receipt {receipt} of '{}' has effects on the record it refers to, \
                         and the copied fact refers to no record; its receipt has nothing to \
                         revoke",
                        gram.id
                    )));
                }
                if refers_to.is_none() && required.is_some_and(|r| r.effects.is_some()) {
                    return Err(refused(format!(
                        "the receipt {receipt} of '{}' has effects on the record it refers to, \
                         and the cell of '{}' holds no record the copy answers; receive the \
                         copy of that record first",
                        gram.id,
                        self.recording_actor()
                    )));
                }
                recorded.push(self.received_fact(
                    service,
                    &receipt,
                    &supplied,
                    refers_to.as_deref(),
                    Received {
                        from: copy.from.clone(),
                        id: gram.id.clone(),
                    },
                    on,
                )?);
            }
        }
        self.append_all(recorded)
    }

    /// The record of this chronicle that a copy about `about` answers: the
    /// record itself when it is this cell's, else the record of this cell
    /// that received it.
    fn answered(&self, about: Option<&Received>) -> Option<String> {
        let about = about?;
        if about.from == self.recording_actor() {
            // Recording refuses an id this chronicle does not hold.
            return Some(about.id.clone());
        }
        self.grams()
            .iter()
            .find(|g| g.received.as_ref() == Some(about))
            .map(|g| g.id.clone())
    }
}

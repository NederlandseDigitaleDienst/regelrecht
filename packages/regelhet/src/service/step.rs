//! The steps that write: what a request asks the service to record
//! ([`Step`]), and how each runs on the cells of the case.

use chrono::NaiveDate;
use regelrecht_poc_chronolexografie::aanvraagregels;
use regelrecht_poc_chronolexografie::inlogstap;
use regelrecht_poc_chronolexografie::kern::{self, Cellen, Corpus, Indiener};
use regelrecht_poc_chronolexografie::vervolg;
use regelrecht_poc_chronolexografie::verzoek;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::login::login_field;
use super::to_value;

/// A submission under `artikel` (the case's own article when absent),
/// referring to the decision `op` if given (`kern::indienen`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    #[serde(default, rename = "artikel")]
    pub article: Option<String>,
    #[serde(default, rename = "op")]
    pub refers_to: Option<String>,
    #[serde(default, rename = "velden")]
    pub fields: Map<String, Value>,
    /// Who submits, as the server knows them: set by the server, never read
    /// from a request (a request that names it is refused as an unknown
    /// field). For the case's application, what the UI spec has the system
    /// fill is filled from it when the step runs ([`kern::systeemvelden`]).
    #[serde(
        default,
        skip_deserializing,
        rename = "indiener",
        skip_serializing_if = "Option::is_none"
    )]
    pub submitter: Option<Indiener>,
    /// The day an application that came in on paper was received, which an
    /// employee entered on behalf of the applicant (`paper_intake` in the UI
    /// spec): set by the server, never read from a request. The step runs on
    /// that day instead of today, so the application counts from the day it
    /// was received, and the field that says by which channel it came in
    /// holds what the UI spec gives for paper
    /// ([`Service::paper_intake`](super::Service::paper_intake)).
    #[serde(
        default,
        skip_deserializing,
        rename = "ontvangen",
        skip_serializing_if = "Option::is_none"
    )]
    pub received_on: Option<NaiveDate>,
}

/// A decision on the submission `op`, after the record `na` if given, with
/// the deciding authority's findings (`kern::beslissen`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decide {
    #[serde(rename = "op")]
    pub submission: String,
    #[serde(default, rename = "na")]
    pub after: Option<String>,
    #[serde(default, rename = "bevindingen")]
    pub findings: Map<String, Value>,
}

/// The cell `cel` records the fact `feit` (`<regelwerk>#<article>#<fact>`),
/// about the record `verwijst_naar` if given (`kern::vastleggen_verwijzend`).
/// With `verzoek`, the fact answers the request whose receipt in the
/// chronicle of `cel` that id names (`verzoek::beantwoorden`): the fields the
/// answer shares with the request come from the request. With `bevestigt`,
/// the fact confirms the proposal that id names in the executor's chronicle
/// (`confirm_from` of the UI spec, [`crate::managed::confirm`]): its fields
/// come from the proposal, and the request gives none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    #[serde(rename = "cel")]
    pub cell: String,
    #[serde(rename = "feit")]
    pub fact: String,
    #[serde(default, rename = "velden")]
    pub fields: Map<String, Value>,
    #[serde(default, rename = "verwijst_naar")]
    pub refers_to: Option<String>,
    #[serde(default, rename = "verzoek", skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(default, rename = "bevestigt", skip_serializing_if = "Option::is_none")]
    pub confirms: Option<String>,
}

/// The cell that holds the decision `besluit` sends a copy of it to the cell
/// whose decision it concerns (`kern::toezenden`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendCopy {
    #[serde(rename = "besluit")]
    pub decision: String,
}

/// The cell `cel` records the fact `feit` as its own server recorded it and
/// sent it over a link (`kern::overnemen`, [`Service::take_over`](super::Service::take_over)).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeOver {
    #[serde(rename = "cel")]
    pub cell: String,
    #[serde(rename = "feit")]
    pub fact: String,
    #[serde(default, rename = "velden")]
    pub fields: Map<String, Value>,
    /// The day that cell's server recorded it on.
    #[serde(rename = "datum")]
    pub on: NaiveDate,
}

/// A step that records. Its JSON form, tagged with `stap`, is the request a
/// [`Receipt`](crate::store::Receipt) keeps.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "stap")]
pub enum Step {
    #[serde(rename = "indienen")]
    Submit(Submit),
    #[serde(rename = "beslissen")]
    Decide(Decide),
    #[serde(rename = "vastleggen")]
    Record(Record),
    #[serde(rename = "toezenden")]
    SendCopy(SendCopy),
    #[serde(rename = "overnemen")]
    TakeOver(TakeOver),
    #[serde(rename = "inloggen")]
    LogIn(LogIn),
}

/// A login through the login step of the case (`inloggen.inlogstap`), as
/// with eHerkenning: the user name and the password the applicant gave
/// ([`Service::log_in`](super::Service::log_in)). The password is the one every test account of the
/// simulation shares, and it is never stored: a login commits without a key,
/// so no receipt holds the request.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogIn {
    pub gebruikersnaam: String,
    #[serde(skip_serializing)]
    pub wachtwoord: String,
}

// Without the password: a step in a log line never shows it.
impl std::fmt::Debug for LogIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogIn")
            .field("gebruikersnaam", &self.gebruikersnaam)
            .finish_non_exhaustive()
    }
}

/// What a step came to in the kern: its answer, and the records the
/// executor's policy made in it besides ([`Commit::by_policy`](crate::store::Commit::by_policy)).
pub(super) struct Applied {
    pub(super) response: Value,
    pub(super) by_policy: Vec<String>,
}

impl Applied {
    fn only(response: Value) -> Self {
        Self {
            response,
            by_policy: Vec::new(),
        }
    }
}

impl Submit {
    /// The submission recorded by the kern, with what the system fills in it
    /// ([`Step::apply`]).
    fn apply(&self, corpus: &Corpus, cellen: &mut Cellen, on: NaiveDate) -> kern::Result<Applied> {
        let article = self.article.as_deref().unwrap_or(&corpus.casus.artikel);
        let mut fields = self.fields.clone();
        // A field the UI spec gives a shape (`format`) holds a value of that
        // shape, by whichever route it came in.
        aanvraagregels::in_vorm(corpus, &mut fields)?;
        // What the system fills is filled here, on the day the step
        // runs and on the chronicles it runs on, so the day of the
        // application is the day it is recorded on.
        // On paper only: what the employee typed over from the paper form in
        // a field the system fills otherwise (`typed` of `paper_intake`)
        // stays as given, and the sources read it so.
        let paper = self
            .received_on
            .and(corpus.ui_spec.papieren_invoer.as_ref());
        let typed: Vec<String> = paper
            .map(|p| {
                p.overtypt
                    .iter()
                    .filter(|f| fields.contains_key(*f))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if let Some(submitter) = &self.submitter {
            let filled = kern::systeemvelden_behalve(
                corpus,
                cellen,
                article,
                self.refers_to.as_deref(),
                submitter,
                &fields,
                &typed,
                on,
            )?;
            fields.extend(filled);
        }
        // An application on paper says so in the field the UI spec names,
        // over what the system fills in it otherwise.
        if let Some(kanaal) = paper.and_then(|p| p.kanaal.as_ref()) {
            fields.insert(kanaal.veld.clone(), kanaal.waarde.clone());
        }
        // One application at a time, where the UI spec says so
        // (`single_open`): checked on the chronicles the step runs on, so two
        // requests at once do not both get through.
        if corpus.ui_spec.een_lopend.is_some() {
            let applicant =
                login_field(corpus).map_err(|e| regelrecht_cel::Error::Setup(e.to_string()))?;
            aanvraagregels::een_tegelijk(corpus, cellen, article, &applicant, &fields)?;
        }
        let (gram, by_policy) = kern::indienen_volgens_beleid(
            corpus,
            cellen,
            article,
            self.refers_to.as_deref(),
            &fields,
            on,
        )?;
        Ok(Applied {
            response: to_value(&gram)?,
            by_policy,
        })
    }
}

impl Record {
    /// The fact recorded by the kern: an answer to a request, or a fact with
    /// what the system fills in it ([`Step::apply`]).
    fn apply(&self, corpus: &Corpus, cellen: &mut Cellen, on: NaiveDate) -> kern::Result<Applied> {
        match self {
            Record {
                cell,
                fact,
                fields,
                refers_to: None,
                request: Some(request),
                confirms: None,
            } => {
                let gram = verzoek::beantwoorden(corpus, cellen, cell, request, fact, fields, on)?;
                to_value(&gram).map(Applied::only)
            }
            Record {
                request: Some(_), ..
            } => Err(regelrecht_cel::Error::Refused(
                "a fact answers a request (`verzoek`), refers to a record (`verwijst_naar`) or \
                 confirms a proposal (`bevestigt`), not two of them"
                    .into(),
            )),
            r if r.confirms.is_some() && (r.refers_to.is_some() || !r.fields.is_empty()) => {
                Err(regelrecht_cel::Error::Refused(
                    "a fact that confirms a proposal (`bevestigt`) takes its fields from the \
                     proposal and refers to it; the request gives neither `velden` nor \
                     `verwijst_naar`"
                        .into(),
                ))
            }
            r => {
                // An open request this fact would answer is answered from the
                // request, so the answer cannot miss the request it belongs to.
                if let Some(open) = verzoek::open_voor(corpus, cellen, &r.cell, &r.fact, &r.fields)?
                {
                    let id = open.ontvangen.map(|g| g.id).unwrap_or_default();
                    return Err(regelrecht_cel::Error::Refused(format!(
                        "'{}' has an open request this fact answers; record it from that request \
                         (`verzoek`: '{id}')",
                        r.cell
                    )));
                }
                // What the UI spec has the system fill in a fact, such as
                // its day by the clock, is filled here, on the day the step
                // runs; a request that names such a field is refused.
                // Only for the executor's own facts: an external party's
                // fact comes in through the admin panel as that party gave it.
                let filled = if r.cell == corpus.casus.cel {
                    kern::feit_systeemvelden(corpus, &r.fact, on)?
                } else {
                    Map::new()
                };
                if let Some(field) = r.fields.keys().find(|f| filled.contains_key(*f)) {
                    return Err(regelrecht_cel::Error::Refused(format!(
                        "'{field}' is filled by the system; the request may not give it"
                    )));
                }
                let mut fields = r.fields.clone();
                let mut refers_to = r.refers_to.clone();
                // A row of the executor's data: what the role may not change
                // stays, and what the UI spec derives is looked up here, on
                // the chronicles the step runs on ([`crate::managed::prepare`]).
                // A row that confirms a proposal takes its fields from that
                // proposal and is recorded about it ([`crate::managed::confirm`]).
                let kept = corpus
                    .ui_spec
                    .gegevensbeheer
                    .iter()
                    .find(|b| b.feit == r.fact && r.cell == corpus.casus.cel);
                if r.confirms.is_some() && kept.is_none() {
                    return Err(regelrecht_cel::Error::Refused(format!(
                        "'{}' is not recorded by confirming a proposal (`confirm_from`)",
                        r.fact
                    )));
                }
                if let Some(spec) = kept {
                    let chronicles = cellen.kronieken();
                    let own = chronicles.first().map_or(&[][..], Vec::as_slice);
                    match &r.confirms {
                        Some(proposal) => {
                            fields = crate::managed::confirm(spec, proposal, own)
                                .map_err(regelrecht_cel::Error::Refused)?;
                            refers_to = Some(proposal.clone());
                        }
                        None => crate::managed::unconfirmed(spec, &fields, own)
                            .map_err(regelrecht_cel::Error::Refused)?,
                    }
                    fields = crate::managed::prepare(spec, &fields, own, &chronicles)
                        .map_err(regelrecht_cel::Error::Refused)?;
                }
                fields.extend(filled);
                let gram = kern::vastleggen_verwijzend(
                    corpus,
                    cellen,
                    &r.cell,
                    &r.fact,
                    &fields,
                    refers_to.as_deref(),
                    on,
                )?;
                to_value(&gram).map(Applied::only)
            }
        }
    }
}

impl Step {
    /// The day the step runs on when it is not today: the day an application
    /// on paper was received ([`Submit::received_on`]).
    pub(super) fn received_on(&self) -> Option<NaiveDate> {
        match self {
            Self::Submit(s) => s.received_on,
            _ => None,
        }
    }

    /// Run the step of the kern on `cellen`, on `on`, and then every act the
    /// system takes itself that the step brought about, such as ordering a
    /// card once a grant counts (`vervolg::automatisch`): only for the
    /// grants this step changed. Those land in the same commit as the step,
    /// recorded by the article that has the system take them
    /// ([`Commit::by_policy`](crate::store::Commit::by_policy)).
    pub(super) fn apply(
        &self,
        corpus: &Corpus,
        cellen: &mut Cellen,
        on: NaiveDate,
    ) -> kern::Result<Applied> {
        let voor = vervolg::standen(corpus, cellen, on)?;
        let mut applied = self.apply_step(corpus, cellen, on)?;
        applied
            .by_policy
            .extend(vervolg::automatisch(corpus, cellen, &voor, on)?);
        Ok(applied)
    }

    /// The step of the kern itself ([`Step::apply`]).
    fn apply_step(
        &self,
        corpus: &Corpus,
        cellen: &mut Cellen,
        on: NaiveDate,
    ) -> kern::Result<Applied> {
        match self {
            Self::Submit(s) => s.apply(corpus, cellen, on),
            Self::Decide(d) => {
                let findings = with_system_findings(corpus, cellen, d, on)?;
                // Why, without the whole trace as text: no screen of this
                // server reads it ([`crate::visibility`] drops it).
                let besluit = kern::beslissen_met(
                    corpus,
                    cellen,
                    &d.submission,
                    d.after.as_deref(),
                    &findings,
                    on,
                    kern::Uitleg::Met,
                )?;
                to_value(&besluit).map(Applied::only)
            }
            Self::Record(r) => r.apply(corpus, cellen, on),
            Self::SendCopy(s) => {
                to_value(&kern::toezenden(corpus, cellen, &s.decision, on)?).map(Applied::only)
            }
            // On the sender's day, not this server's: the record says when
            // its own cell recorded it.
            Self::TakeOver(t) => to_value(&kern::overnemen(
                corpus, cellen, &t.cell, &t.fact, &t.fields, t.on,
            )?)
            .map(Applied::only),
            Self::LogIn(l) => to_value(&inlogstap::inloggen(
                corpus,
                cellen,
                &l.gebruikersnaam,
                &l.wachtwoord,
                None,
                on,
            )?)
            .map(Applied::only),
        }
    }
}

/// The findings of `d` with what the UI spec has the system fill among the
/// findings of the decision, such as the provision it is taken under, on the
/// day the step runs ([`kern::besluit_systeemvelden`]). A request that names
/// such a finding itself is refused, as for a submission.
pub(super) fn with_system_findings(
    corpus: &Corpus,
    cellen: &Cellen,
    d: &Decide,
    on: NaiveDate,
) -> kern::Result<Map<String, Value>> {
    let filled = kern::besluit_systeemvelden(corpus, cellen, &d.submission, on)?;
    if let Some(finding) = d.findings.keys().find(|f| filled.contains_key(*f)) {
        return Err(regelrecht_cel::Error::Refused(format!(
            "'{finding}' is filled by the system; the request may not give it"
        )));
    }
    let mut findings = d.findings.clone();
    findings.extend(filled);
    Ok(findings)
}

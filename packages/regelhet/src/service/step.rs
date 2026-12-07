//! The steps that write: what a request asks the service to record
//! ([`Step`]), and how each runs on the cells of the case.

use chrono::NaiveDate;
use regelrecht_poc_chronolexografie::aanvraagregels;
use regelrecht_poc_chronolexografie::inlogstap;
use regelrecht_poc_chronolexografie::kern::{self, Cellen, Corpus, Indiener};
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
}

/// The cell that holds the decision `besluit` sends a copy of it to the cell
/// whose decision it concerns (`kern::toezenden`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendCopy {
    #[serde(rename = "besluit")]
    pub decision: String,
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
        let gram = kern::indienen(
            corpus,
            cellen,
            article,
            self.refers_to.as_deref(),
            &fields,
            on,
        )?;
        to_value(&gram).map(Applied::only)
    }
}

impl Record {
    /// The fact recorded by the kern, with what the system fills in it
    /// ([`Step::apply`]).
    fn apply(&self, corpus: &Corpus, cellen: &mut Cellen, on: NaiveDate) -> kern::Result<Applied> {
        // What the UI spec has the system fill in a fact, such as its day by
        // the clock, is filled here, on the day the step runs; a request that
        // names such a field is refused. Only for the executor's own facts:
        // an external party's fact is recorded as that party gave it.
        let filled = if self.cell == corpus.casus.cel {
            kern::feit_systeemvelden(corpus, &self.fact, on)?
        } else {
            Map::new()
        };
        if let Some(field) = self.fields.keys().find(|f| filled.contains_key(*f)) {
            return Err(regelrecht_cel::Error::Refused(format!(
                "'{field}' is filled by the system; the request may not give it"
            )));
        }
        let mut fields = self.fields.clone();
        fields.extend(filled);
        let gram = kern::vastleggen_verwijzend(
            corpus,
            cellen,
            &self.cell,
            &self.fact,
            &fields,
            self.refers_to.as_deref(),
            on,
        )?;
        to_value(&gram).map(Applied::only)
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

    /// Run the step of the kern on `cellen`, on `on`.
    pub(super) fn apply(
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

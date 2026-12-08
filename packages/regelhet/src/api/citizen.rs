//! What a citizen sees and does, independent of the route it comes in by:
//! the case, the forms as they may see them, their dossier, why a decision
//! came out so, the timeline, and a submission. The handlers under `/api`
//! and those of FSC voor Burgers ([`crate::fsc4b`]) both call these.

use std::collections::BTreeSet;

use axum::http::{HeaderMap, StatusCode};
use regelrecht_poc_chronolexografie::kern::Indiener;
use serde_json::{Map, Value, json};

use crate::access::{self, Citizen, Level, Principal};
use crate::login::Host;
use crate::service::{Dossier, Service, ServiceError, Step, Submit};
use crate::store::Channel;
use crate::visibility;

use super::{ApiError, AppState, perform, to_value};

/// What a handler of the citizen's routes answers, before a channel wraps it.
pub(crate) type CitizenResult = Result<Value, ApiError>;

/// The case, and today.
pub(crate) async fn case_of(state: &AppState) -> CitizenResult {
    Ok(state.service.case().await?)
}

/// The forms as `principal` may see them.
pub(crate) async fn forms_for(state: &AppState, principal: &Principal) -> CitizenResult {
    let mut forms = state.service.forms().await?;
    without_login_offer(&mut forms);
    with_login_field_by_system(&mut forms, state.service.login_field());
    let visible = visible_records(state, principal).await?;
    only_visible_records(&mut forms, &visible);
    with_managed_facts(&mut forms, &state.service);
    if let Ok(citizen) = principal.citizen(&state.subject_claim) {
        // What the form of the case's application starts with, per field the
        // UI spec prefills: the applicant may change it (`voorgevuld`). The
        // system fills its fields on what the form starts with, so a source
        // that reads a prefilled field, such as an amount over a designation
        // from a register, shows what it gives on the prefill.
        let application_article = state.service.application_article().to_string();
        let prefill = match state
            .service
            .prefill_preview(submitter(state, principal, &citizen))
            .await
        {
            Ok(prefill) => prefill,
            Err(e) => {
                tracing::warn!(error = %e, "the prefill of the application failed");
                Value::Object(Map::new())
            }
        };
        let starts_with: Map<String, Value> = prefill
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(field, p)| {
                let value = p.get("waarde").filter(|v| !v.is_null())?;
                Some((field.clone(), value.clone()))
            })
            .collect();
        if let Some(application) = forms
            .get_mut("indieningen")
            .and_then(|i| i.get_mut(&application_article))
            .and_then(Value::as_object_mut)
            .filter(|_| prefill.as_object().is_some_and(|p| !p.is_empty()))
        {
            application.insert("voorgevuld".into(), prefill);
        }
        // Every submission whose form has fields the system fills, such as
        // the case's application and an application for a duplicate.
        let articles: Vec<String> = forms["indieningen"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, f)| f["systeem"].as_object().is_some_and(|s| !s.is_empty()))
            .map(|(article, _)| article.clone())
            .collect();
        for article in articles {
            let fields = if article == application_article {
                starts_with.clone()
            } else {
                Map::new()
            };
            let preview = state
                .service
                .system_preview(
                    article.clone(),
                    submitter(state, principal, &citizen),
                    fields,
                )
                .await;
            with_system_values(&mut forms, &article, preview);
        }
    }
    Ok(forms)
}

/// Put in the application form of `forms` (under `article`) what the system
/// fills for this citizen: per field it fills, its value (`waarde`). What
/// the form shows is then what the submission records, as long as the day
/// does not change in between. A preview that fails leaves the values out
/// and says why (`fout`); the form still loads, and the submission fills
/// the fields anew or refuses with the reason.
fn with_system_values(
    forms: &mut Value,
    article: &str,
    preview: Result<Map<String, Value>, ServiceError>,
) {
    let Some(application) = forms
        .get_mut("indieningen")
        .and_then(|i| i.get_mut(article))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let values = match preview {
        Ok(values) => values,
        Err(e) => {
            // Through the API's own mapping, so a store or internal error
            // reaches the log and not the applicant.
            let message = ApiError::from(e).message;
            application.insert("systeem_fout".into(), Value::from(message));
            return;
        }
    };
    let Some(system) = application
        .get_mut("systeem")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for (field, value) in values {
        if let Some(fill) = system.get_mut(&field).and_then(Value::as_object_mut) {
            fill.insert("waarde".into(), value);
        }
    }
}

/// The ids of the records `principal` may see: those of their dossier as a
/// citizen, and those in the executor's chronicle as an employee. Not those
/// of an external party: the executor sees what such a party sends it, which
/// lands in its own chronicle.
async fn visible_records(
    state: &AppState,
    principal: &Principal,
) -> Result<BTreeSet<String>, ApiError> {
    let reader = principal.has(Level::Reader);
    let executor = state.service.executor();
    let mut ids = state
        .service
        .record_ids(|cell| reader && cell == executor)
        .await?;
    if principal.is_citizen()
        && let Ok(citizen) = principal.citizen(&state.subject_claim)
    {
        let dossier = state.service.dossier(citizen.subject()).await?;
        ids.extend(dossier.grams.into_iter().map(|g| g.id));
    }
    Ok(ids)
}

/// Keep in the forms only what they say of the records in `visible`: the
/// kern lists, per record of every cell, the fields it holds itself
/// (`eigen_velden`), and its ids would tell anyone which records exist.
fn only_visible_records(forms: &mut Value, visible: &BTreeSet<String>) {
    if let Some(own) = forms.get_mut("eigen_velden").and_then(Value::as_object_mut) {
        own.retain(|id, _| visible.contains(id));
    }
}

/// Drop from the forms what the kern offers to log in with (`inloggen`).
/// Without a login step of its own, a case offers there the identifiers
/// recorded in its chronicles, of every applicant; this server logs in
/// through its own login and must not show them to anyone.
fn without_login_offer(forms: &mut Value) {
    if let Some(submissions) = forms.get_mut("indieningen").and_then(Value::as_object_mut) {
        for submission in submissions.values_mut() {
            if let Some(submission) = submission.as_object_mut() {
                submission.remove("inloggen");
            }
        }
    }
}

/// Mark the login field `field` in every submission whose form asks it as
/// filled by the login (`{"soort": "inloggen"}`), where the kern did not.
/// A case with a login of its own (`inloggen`) leaves its login field out of
/// what the system fills and offers it in `inloggen` instead, which
/// [`without_login_offer`] drops; without this, a screen would ask the
/// applicant for the number the login already carries, and the submission
/// would refuse it.
/// Mark each fact the executor records (`eigen.handelingen` of `forms`) that
/// is of the executor's data the role `gegevensbeheerder` keeps
/// (`gegevensbeheer: true`): the panel Gegevens records it, and no handler
/// ([`super::backoffice::may_record`]).
fn with_managed_facts(forms: &mut Value, service: &Service) {
    let Some(acts) = forms
        .get_mut("eigen")
        .and_then(|e| e.get_mut("handelingen"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for act in acts {
        let managed = act["feit"]
            .as_str()
            .is_some_and(|f| service.is_managed_fact(f));
        if let (true, Some(act)) = (managed, act.as_object_mut()) {
            act.insert("gegevensbeheer".into(), Value::Bool(true));
        }
    }
}

/// Mark the login field `field` in every submission whose form asks it as
/// filled by the login (`{"soort": "inloggen"}`), where the kern did not.
/// A case with a login of its own (`inloggen`) leaves its login field out of
/// what the system fills and offers it in `inloggen` instead, which
/// [`without_login_offer`] drops; without this, a screen would ask the
/// applicant for the number the login already carries, and the submission
/// would refuse it.
fn with_login_field_by_system(forms: &mut Value, field: &str) {
    let Some(submissions) = forms.get_mut("indieningen").and_then(Value::as_object_mut) else {
        return;
    };
    for submission in submissions.values_mut() {
        let asks = submission["velden"]
            .as_array()
            .is_some_and(|v| v.iter().any(|f| f["naam"] == field));
        if !asks {
            continue;
        }
        if let Some(submission) = submission.as_object_mut() {
            let system = submission
                .entry("systeem")
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(system) = system.as_object_mut() {
                system
                    .entry(field)
                    .or_insert_with(|| json!({ "soort": "inloggen" }));
            }
        }
    }
}

/// The dossier of the citizen `principal`.
pub(crate) async fn dossier_of(state: &AppState, principal: &Principal) -> CitizenResult {
    let citizen = principal.citizen(&state.subject_claim)?;
    let (dossier, stand) = state.service.dossier_with_stand(citizen.subject()).await?;
    // How far the acts after a grant are, for the grants in this dossier only.
    // It plays the aggregate over every grant and keeps this citizen's; when
    // that fails, the dossier still loads, without it.
    let standen: Vec<_> = match state.service.standen().await {
        Ok(standen) => standen
            .into_iter()
            // Both records a row names must be the citizen's: the grant and
            // the decision whose aggregate it is.
            .filter(|s| dossier.holds(&s.toekenning) && dossier.holds(&s.besluit))
            .collect(),
        Err(e) => {
            tracing::warn!(error = %e, "how far the acts after a grant are does not play");
            Vec::new()
        }
    };
    // Which of its records the system made by an article of the policy.
    let door_het_systeem = door_het_systeem(state, |id| dossier.holds(id)).await?;
    let verzoeken = requests_in(state, &dossier).await;
    Ok(json!({
        "grammen": dossier.grams,
        "stand": stand,
        "vervolg": standen,
        "door_het_systeem": door_het_systeem,
        "verzoeken": verzoeken,
    }))
}

/// The requests of the executor's policy in `dossier`, each by the ids of
/// its records that are in it: the request (`verzoek`), its receipt by the
/// other party (`ontvangen`), the answer (`antwoord`) and the executor's
/// receipt of that (`antwoord_ontvangen`). Only ids, and only of records in
/// the dossier, so a screen can hang each under its request and learns
/// nothing else. When the requests do not read, the dossier loads without.
async fn requests_in(state: &AppState, dossier: &crate::service::Dossier) -> Vec<Value> {
    let requests = match state.service.requests().await {
        Ok(requests) => requests,
        Err(e) => {
            tracing::warn!(error = %e, "the requests of the policy do not read");
            return Vec::new();
        }
    };
    let held = |g: Option<&regelrecht_cel::Gram>| {
        g.map(|g| g.id.clone())
            .filter(|id| dossier.holds(id))
            .map_or(Value::Null, Value::String)
    };
    requests
        .iter()
        .filter(|r| dossier.holds(&r.verzoek.id))
        .map(|r| {
            json!({
                "verzoek": r.verzoek.id,
                "ontvangen": held(r.ontvangen.as_ref()),
                "antwoord": held(r.antwoord.as_ref()),
                "antwoord_ontvangen": held(r.antwoord_ontvangen.as_ref()),
            })
        })
        .collect()
}

/// Per record for which `include` holds that the system made by an article
/// of the executor's policy, without a person, that article
/// (`Service::by_policy`).
pub(super) async fn door_het_systeem(
    state: &AppState,
    include: impl Fn(&str) -> bool,
) -> Result<Map<String, Value>, ApiError> {
    Ok(state
        .service
        .by_policy()
        .await?
        .into_iter()
        .filter(|(id, _)| include(id))
        .map(|(id, artikel)| (id, Value::String(artikel)))
        .collect())
}

/// The dossier of the citizen `principal`, when it holds the record `id`;
/// otherwise the answer for a `what` the caller may not see.
pub(super) async fn own_dossier(
    state: &AppState,
    principal: &Principal,
    id: &str,
    what: &str,
) -> Result<Dossier, ApiError> {
    let citizen = principal.citizen(&state.subject_claim)?;
    let dossier = state.service.dossier(citizen.subject()).await?;
    if dossier.holds(id) {
        Ok(dossier)
    } else {
        Err(ApiError::not_yours(what))
    }
}

/// Why the decision `id` of the dossier of the citizen `principal` came out
/// so.
pub(crate) async fn explain_for(
    state: &AppState,
    principal: &Principal,
    id: &str,
) -> CitizenResult {
    let dossier = own_dossier(state, principal, id, "decision in your dossier").await?;
    // A citizen works for no cell: no cell's reading of its chronicle, and
    // no record outside their dossier.
    let visible = dossier.grams.into_iter().map(|g| g.id).collect();
    Ok(visibility::for_reader(
        state.service.explain(id).await?,
        None,
        &visible,
    ))
}

/// [`dossier_timeline`](super::dossier_timeline) for the citizen `principal`.
pub(crate) async fn timeline_for(
    state: &AppState,
    principal: &Principal,
    id: &str,
) -> CitizenResult {
    let dossier = own_dossier(state, principal, id, "record in your dossier").await?;
    let timeline = state
        .service
        .timeline(id)
        .await?
        .ok_or_else(|| ApiError::not_yours("record in your dossier"))?
        .within(|x| dossier.holds(x), |x| dossier.holds(x));
    to_value(&timeline)
}

/// The submission `s` of the citizen `principal`.
pub(crate) async fn submit_for(
    state: &AppState,
    principal: &Principal,
    headers: &HeaderMap,
    mut s: Submit,
) -> CitizenResult {
    // The checks read the chronicles apart from the step. In stable mode
    // that is safe because a chronicle only grows and a record never changes
    // cell: what was in the dossier or a readable cell when checked still is
    // when the step runs. In test mode a reset may empty the chronicles in
    // between; the checks then held on records that are gone, and the step
    // runs on what the reset left (`Service::perform` runs it again when the
    // store was reset since its read).
    let citizen = principal.citizen(&state.subject_claim)?;
    let field = state.service.login_field();
    if s.fields.contains_key(field) {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("'{field}' is filled from your login, not from the request"),
        ));
    }
    let application = s
        .article
        .as_deref()
        .is_none_or(|a| a == state.service.application_article());
    // A field the system fills is the system's in every kind of submission.
    no_system_fields(state, &s.fields)?;
    if let Some(id) = &s.refers_to
        && !state.service.dossier(citizen.subject()).await?.holds(id)
    {
        return Err(ApiError::not_yours("record in your dossier"));
    }
    if application {
        // The login field holds the citizen whatever the UI spec says of it:
        // it is what picks out the dossier.
        s.fields
            .insert(field.to_string(), Value::from(citizen.subject()));
    } else if s.refers_to.is_none() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "a submission other than the application refers to a record of your dossier (`op`)",
        ));
    }
    // What the system fills in the submission, the login field among them
    // where its form asks it, comes from who submits.
    s.submitter = Some(submitter(state, principal, &citizen));
    perform(state, headers, Step::Submit(s), &principal.actor()).await
}

/// Refuse `fields` of a submission that name a field the system fills: the
/// login field, and what the UI spec has the system fill.
pub(super) fn no_system_fields(
    state: &AppState,
    fields: &Map<String, Value>,
) -> Result<(), ApiError> {
    match state
        .service
        .system_fields()
        .find(|f| fields.contains_key(*f))
    {
        Some(system) => Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("'{system}' is filled by the system, not from the request"),
        )),
        None => Ok(()),
    }
}

/// What the server knows of the citizen `principal` who submits an
/// application ([`login_claims`]), and the means of login, which follows from
/// the channel ([`access::login_method`]). The test login of a business
/// simulates eHerkenning, not DigiD.
pub(super) fn submitter(state: &AppState, principal: &Principal, citizen: &Citizen) -> Indiener {
    let channel = principal.login_channel();
    let business = state.identifier().kind() == crate::identity::Kind::Kvk;
    let method = match channel {
        Channel::TestLogin if business => Some("eHerkenning"),
        _ => access::login_method(channel),
    };
    Indiener {
        inlog: login_claims(principal, state.service.login_field(), citizen.subject()),
        inlogmiddel: method.map(str::to_string),
    }
}

/// The claims of `principal`'s login by name, for a field the UI spec fills
/// with `login: <claim>`: the login field `login_field` with the citizen's
/// `subject`, and `naam` for the name the login gave. No other claim: a UI
/// spec that asks one does not start the server ([`crate::service::KEPT_CLAIMS`]), and the
/// submission, with what it holds of the login, is kept with its
/// idempotency key.
fn login_claims(principal: &Principal, login_field: &str, subject: &str) -> Map<String, Value> {
    let mut inlog = Map::new();
    if let Some(name) = principal.name() {
        inlog.insert("naam".into(), Value::from(name));
    }
    inlog.insert(login_field.to_string(), Value::from(subject));
    inlog
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::*;

    #[test]
    fn the_forms_offer_no_identifiers_to_log_in_with() {
        let mut forms = json!({
            "indieningen": {
                "a#1": { "soort": "AANVRAAG", "inloggen": { "keuzes": ["999990019"] } },
                "a#2": { "soort": "BEZWAAR" },
            },
            "besluiten": {},
        });
        without_login_offer(&mut forms);
        assert_eq!(
            forms["indieningen"],
            json!({ "a#1": { "soort": "AANVRAAG" }, "a#2": { "soort": "BEZWAAR" } })
        );
    }

    #[test]
    fn the_login_field_of_a_case_with_its_own_login_is_filled_by_the_login() {
        let mut forms = json!({
            "indieningen": {
                "a#1": {
                    "velden": [{ "naam": "kvk_nummer" }, { "naam": "kenteken" }],
                    "systeem": { "dagtekening": { "soort": "datum" } },
                },
                "a#2": { "velden": [{ "naam": "kenteken" }], "systeem": {} },
                "a#3": {
                    "velden": [{ "naam": "kvk_nummer" }],
                    "systeem": { "kvk_nummer": { "soort": "inloggen", "inlog": "naam" } },
                },
            },
        });
        with_login_field_by_system(&mut forms, "kvk_nummer");
        assert_eq!(
            forms["indieningen"]["a#1"]["systeem"],
            json!({ "dagtekening": { "soort": "datum" }, "kvk_nummer": { "soort": "inloggen" } })
        );
        // A form that does not ask it gets nothing; what the kern says stays.
        assert_eq!(forms["indieningen"]["a#2"]["systeem"], json!({}));
        assert_eq!(
            forms["indieningen"]["a#3"]["systeem"]["kvk_nummer"],
            json!({ "soort": "inloggen", "inlog": "naam" })
        );
    }

    #[tokio::test]
    async fn a_case_without_a_login_of_its_own_keeps_its_forms_as_the_kern_gives_them() {
        use crate::clock::ControllableClock;
        use crate::store::memory::InMemoryStore;
        let (corpus, _) = crate::case::load(std::path::Path::new(crate::case::FIXTURE)).unwrap();
        assert!(corpus.casus.inloggen.is_none());
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let service = crate::service::Service::start(corpus, store as _, clock)
            .await
            .unwrap();
        let mut before = service.forms().await.unwrap();
        without_login_offer(&mut before);
        let mut after = before.clone();
        with_login_field_by_system(&mut after, service.login_field());
        assert_eq!(after, before);
        // The kern itself marks the login field there, from the UI spec.
        let application = service.application_article();
        assert_eq!(
            before["indieningen"][application]["systeem"][service.login_field()]["soort"],
            "inloggen"
        );
    }

    #[test]
    fn the_forms_name_only_visible_records() {
        let mut forms = json!({ "eigen_velden": { "mine": ["a"], "theirs": ["b"] } });
        only_visible_records(&mut forms, &BTreeSet::from(["mine".to_string()]));
        assert_eq!(forms["eigen_velden"], json!({ "mine": ["a"] }));
    }

    #[test]
    fn a_field_filled_from_the_login_takes_the_identifier_or_the_name_and_nothing_else() {
        use std::collections::{BTreeMap, BTreeSet};
        let principal = Principal::new(
            "burger-1".into(),
            BTreeSet::from(["regelhet-burger".to_string()]),
            BTreeMap::from([
                ("bsn".to_string(), json!("999990032")),
                ("telefoon".to_string(), json!("0600000000")),
            ]),
            crate::store::Channel::TestLogin,
        )
        .with_name(Some("Anna Voorbeeld".into()));
        let inlog = login_claims(&principal, "bsn_aanvrager", "999990032");
        // Only what every UI spec that starts may ask: no other claim.
        assert_eq!(
            inlog,
            serde_json::from_value::<Map<String, Value>>(json!({
                "naam": "Anna Voorbeeld",
                "bsn_aanvrager": "999990032",
            }))
            .unwrap()
        );
    }
}

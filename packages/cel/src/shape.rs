//! The shape of an application's chronolexogram, derived from the law.
//!
//! The engine names the articles that take part in a submission
//! ([`LawExecutionService::submission`]): the article that establishes it and
//! the hooks on it. What they ask is what the application holds: the
//! parameters the submission item lists when `produces` is a list (RFC-045 §1),
//! every parameter of the establishing article in the object form, and every
//! parameter of each hook. But one: a `produces.moment` on one of them names
//! the moment that counts,
//! such as the receipt (Awb 4:13 lid 1). That parameter is the moment, not
//! part of the application (RFC-045); the cell fills it, not the applicant.
//! And what a hook on the submission outputs, such as whether an objection
//! came in on time (Awb 6:9), is what the submission gives, not what it
//! asks (RFC-045).

use chrono::NaiveDate;
use regelrecht_engine::{Article, Authority, LawExecutionService, ParameterType};
use regelrecht_law_model::{
    ArticleFact, Column, CompetentAuthority, Parameter, short_kind, stored,
};
use serde::Serialize;

use crate::error::{Result, refused, setup};

/// A parameter of an article that takes part in the submission.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub type_: ParameterType,
    /// Whether `null` (absence) is a value it can take (RFC-036): only when
    /// every article that asks it says so.
    pub nullable: bool,
    /// The articles that ask it, `<regulation>#<article>`, in the order they
    /// take part. Two articles that ask the same datum with the same type
    /// make one field, resting on both.
    pub declared_by: Vec<String>,
    /// The columns of each row of a table (schema v0.8.20): only on a field
    /// of type `array` that declares them. Two articles that ask the same
    /// table ask it with the same columns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<Column>>,
}

impl Field {
    /// The field parameter `p` of article `declared_by` asks for.
    pub fn of(p: &Parameter, declared_by: String) -> Self {
        Field {
            name: p.name.clone(),
            type_: p.param_type,
            nullable: p.is_nullable(),
            declared_by: vec![declared_by],
            columns: p.columns.clone(),
        }
    }

    /// The article that asks it first.
    pub fn first_declared_by(&self) -> &str {
        self.declared_by.first().map_or("", String::as_str)
    }
}

/// The moment that counts for the submission (`produces.moment`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    /// The parameter that holds it, which the cell fills with the day it
    /// records the application. `None` when the law names no parameter: the
    /// moment is then the recording itself.
    pub parameter: Option<String>,
    /// The article that names the moment.
    pub declared_by: String,
}

/// What a chronolexogram of a submission holds, as the law in force on a day
/// says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    /// The kind of submission, `produces.submission.kind` (`AANVRAAG`,
    /// `BEZWAAR`).
    pub kind: String,
    pub law_id: String,
    pub article: String,
    /// The outputs of the establishing article: executing them runs it.
    /// Empty when the article follows a procedure: its outputs are then the
    /// decision on the application (RFC-045 §4), and recording the application
    /// runs only the hooks, at [`Shape::stage`].
    pub outputs: Vec<String>,
    /// The stage of the article's procedure at which the hooks on the
    /// application fire, such as AANVRAAG; `None` outside a procedure.
    pub stage: Option<String>,
    /// What the application holds: the parameters of the submission (the
    /// item's `parameters` in the list form, every parameter of the
    /// establishing article in the object form), then those of the hooks in
    /// the order they fire. A name two articles declare is one field. The
    /// moment's parameter is not among them.
    pub fields: Vec<Field>,
    pub moment: Option<Moment>,
    /// The article whose decision the application asks for,
    /// `<regulation>#<article>` (`requests`, RFC-045 §1); `None` when the law
    /// names none.
    pub requests: Option<String>,
    /// The outputs of the hooks on the submission: what recording it gives.
    /// A parameter of that name is no field; a decision takes it from the
    /// chronolexogram's `outputs` (RFC-046).
    pub given: Vec<String>,
    /// The fields of the act at [`Shape::stage`] that hold the date of the
    /// act (`act_date: true` under `act_kinds`, schema v0.10.0, RFC-062),
    /// such as `datum_ontvangst` of an application (Awb 4:13). The cell
    /// records them with the day it records the submission, unless the
    /// submitter gives an earlier day.
    pub dated: Vec<String>,
    /// The articles that read one of [`Shape::dated`], as a parameter or
    /// from the act they hook onto (`$act.<field>`, RFC-062), such as Awb
    /// 6:9 the receipt of an objection: what counts from the date of the act.
    pub dated_by: Vec<String>,
    /// Per hook on the submission, the names it reads of the record the
    /// submission refers to (`$act.refers_to.<name>`, RFC-062), such as Awb
    /// 6:9 the end of the objection period the announcement of the contested
    /// decision gives: `(<regulation>#<article>, name)`.
    pub referred_read: Vec<(String, String)>,
}

impl Shape {
    /// The establishing article, `<regulation>#<article>`.
    pub fn basis(&self) -> String {
        format!("{}#{}", self.law_id, self.article)
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Whether `name` is the parameter that holds the moment that counts.
    pub fn is_moment(&self, name: &str) -> bool {
        self.moment
            .as_ref()
            .and_then(|m| m.parameter.as_deref())
            .is_some_and(|p| p == name)
    }
}

/// Derive the shape of the submission that article `article` of `law_id`
/// establishes, in the law in force on `day`.
pub fn derive(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    day: NaiveDate,
) -> Result<Shape> {
    let reference = format!("{law_id}#{article}");
    let submission = match service.submission(law_id, article, &day.to_string())? {
        Some(submission) => submission,
        None => alone(service, law_id, article, day)?.ok_or_else(|| {
            refused(format!(
                "{reference} establishes no submission and no record on its own"
            ))
        })?,
    };
    let mut shape = Shape {
        kind: submission.kind,
        law_id: law_id.to_string(),
        article: article.to_string(),
        outputs: Vec::new(),
        stage: submission.stage,
        fields: Vec::new(),
        moment: None,
        requests: service.requested_decision(law_id, article, &day.to_string())?,
        given: Vec::new(),
        dated: Vec::new(),
        dated_by: Vec::new(),
        referred_read: Vec::new(),
    };
    // Per hook on the submission, the fields of the act it reads
    // (`$act.<field>`).
    let mut reads_of_act: Vec<(String, Vec<String>)> = Vec::new();
    for part in &submission.articles {
        let declared_by = format!("{}#{}", part.law_id, part.article_number);
        let found = article_on(service, &part.law_id, &part.article_number, day)
            .ok_or_else(|| setup(format!("{declared_by} has no version in force on {day}")))?;
        if part.hook_point.is_some() {
            let read = act_paths_read(found);
            for path in &read {
                // `basis` and `outputs` say which record it is and what it
                // gave as a whole; a value it holds is read by its own name.
                // `refers_to` again is the next record down the chain, not
                // a value of this one.
                if let Some(name) = path
                    .strip_prefix("refers_to.")
                    .map(|n| n.split('.').next().unwrap_or(n))
                    .filter(|n| !matches!(*n, "basis" | "outputs" | "refers_to"))
                {
                    let pair = (declared_by.clone(), name.to_string());
                    if !shape.referred_read.contains(&pair) {
                        shape.referred_read.push(pair);
                    }
                }
            }
            let fields = read
                .iter()
                .map(|p| p.split('.').next().unwrap_or(p).to_string())
                .collect();
            reads_of_act.push((declared_by.clone(), fields));
        }
        let Some(execution) = found.get_execution_spec() else {
            continue;
        };
        if part.hook_point.is_some() {
            shape
                .given
                .extend(execution.output.iter().flatten().map(|o| o.name.clone()));
        }
        // The establishing article contributes what its submission
        // contains: in the list form of `produces` the item's own
        // `parameters`, in the object form every parameter (RFC-045 §1). A
        // hook contributes every parameter it declares.
        let roles = service.article_roles(&part.law_id, found, Some(day))?;
        let item = roles
            .submission()
            .or_else(|| lone_item(&roles))
            .filter(|_| part.hook_point.is_none());
        if let Some(item) = item.filter(|_| shape.stage.is_none()) {
            shape.outputs = roles
                .outputs_of(item)
                .into_iter()
                .map(str::to_string)
                .collect();
        }
        let asked: Option<Vec<&str>> = item.map(|i| found.parameters_of(i));
        for p in execution.parameters.iter().flatten() {
            if asked
                .as_ref()
                .is_some_and(|names| !names.contains(&p.name.as_str()))
            {
                continue;
            }
            add_field(
                &mut shape.fields,
                Field::of(p, declared_by.clone()),
                &reference,
            )?;
        }
        if let Some(m) = found.get_produced().into_iter().find_map(|p| p.moment()) {
            if let Some(other) = &shape.moment {
                return Err(setup(format!(
                    "{reference}: two articles name the moment that counts ({} and {declared_by})",
                    other.declared_by
                )));
            }
            if let Some(name) = &m.parameter {
                match execution
                    .parameters
                    .iter()
                    .flatten()
                    .find(|p| &p.name == name)
                {
                    None => {
                        return Err(setup(format!(
                            "{declared_by}: the moment is parameter '{name}', which it does not declare"
                        )));
                    }
                    Some(p) if p.param_type != ParameterType::Date => {
                        return Err(setup(format!(
                            "{declared_by}: the moment is parameter '{name}', which is a {:?}, not a Date",
                            p.param_type
                        )));
                    }
                    Some(_) => {}
                }
            }
            shape.moment = Some(Moment {
                parameter: m.parameter.clone(),
                declared_by: declared_by.clone(),
            });
        }
    }
    // The moment is no part of what the application holds, and neither is
    // what a hook on it gives.
    if let Some(name) = shape.moment.as_ref().and_then(|m| m.parameter.clone()) {
        shape.fields.retain(|f| f.name != name);
    }
    // Nor is a date its stage requires: the cell fills it with the day it
    // records the application, so a hook gets the day of the record it
    // fires on by declaring a parameter of that name (RFC-060).
    if let Some(stage) = &shape.stage {
        let dated = stage_dates(service, law_id, article, stage, day)?;
        shape.dated = service
            .procedure_stage(law_id, article, stage, &day.to_string())?
            .act_date;
        let declaring = shape
            .fields
            .iter()
            .filter(|f| shape.dated.contains(&f.name))
            .flat_map(|f| f.declared_by.iter());
        let reading = reads_of_act
            .iter()
            .filter(|(_, read)| read.iter().any(|f| shape.dated.contains(f)))
            .map(|(by, _)| by);
        for by in declaring.chain(reading) {
            if !shape.dated_by.contains(by) {
                shape.dated_by.push(by.clone());
            }
        }
        shape.fields.retain(|f| !dated.contains(&f.name));
    }
    let given = std::mem::take(&mut shape.given);
    shape.fields.retain(|f| !given.contains(&f.name));
    shape.given = given;
    // Below schema v0.10.0 a submission computes what it yields. From
    // v0.10.0 an act that lists no outputs records what is given and
    // computes nothing (RFC-062).
    let acts_form = article_on(service, law_id, article, day)
        .and_then(Article::get_execution_spec)
        .is_some_and(|e| e.acts_form);
    if shape.outputs.is_empty() && shape.stage.is_none() && !acts_form {
        return Err(setup(format!(
            "{reference} establishes a submission but has no output to execute it by"
        )));
    }
    Ok(shape)
}

/// What `article` reads of the act it hooks onto as `$act.<path>`
/// (RFC-062): every value in its machine-readable part that is such a
/// reference, by the path after `$act.`, such as `datum_ontvangst` or
/// `refers_to.termijn_einddatum`.
fn act_paths_read(article: &Article) -> Vec<String> {
    fn walk(value: &serde_json::Value, read: &mut Vec<String>) {
        match value {
            serde_json::Value::String(s) => {
                if let Some(path) = s.strip_prefix("$act.")
                    && !read.iter().any(|r| r == path)
                {
                    read.push(path.to_string());
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, read)),
            serde_json::Value::Object(map) => map.values().for_each(|v| walk(v, read)),
            _ => {}
        }
    }
    let mut read = Vec::new();
    if let Ok(value) = serde_json::to_value(&article.machine_readable) {
        walk(&value, &mut read);
    }
    read
}

/// The names of the dates that stage `stage` of the procedure of article
/// `article` of `law_id` requires on `day`: what the cell fills with the day
/// it records a submission in that stage.
///
/// # Errors
///
/// When the stage cannot be read, and when it requires anything but a date:
/// the cell fills only a date (the day of recording).
pub(crate) fn stage_dates(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    stage: &str,
    day: NaiveDate,
) -> Result<Vec<String>> {
    service
        .procedure_stage(law_id, article, stage, &day.to_string())?
        .requires
        .into_iter()
        .map(|req| {
            if req.req_type == ParameterType::Date {
                Ok(req.name)
            } else {
                Err(setup(format!(
                    "stage {stage} of {law_id}#{article} requires '{}', a {:?}; the cell \
                     fills only a date (the day of recording)",
                    req.name, req.req_type
                )))
            }
        })
        .collect()
}

/// Add `field` to `fields`. Two articles that ask the same datum make one
/// field, resting on both; it can be absent only if both say so. A different
/// type, or a table with other columns, is an error in the law: one
/// chronolexogram cannot hold both.
pub(crate) fn add_field(fields: &mut Vec<Field>, field: Field, reference: &str) -> Result<()> {
    match fields.iter_mut().find(|f| f.name == field.name) {
        None => fields.push(field),
        Some(f)
            if f.type_ == field.type_
                && !same_columns(f.columns.as_deref(), field.columns.as_deref()) =>
        {
            return Err(setup(format!(
                "{reference}: '{}' is declared by {} and by {} with other columns; \
                 one chronolexogram cannot hold both",
                field.name,
                f.first_declared_by(),
                field.first_declared_by()
            )));
        }
        Some(f) if f.type_ == field.type_ => {
            f.nullable &= field.nullable;
            for by in field.declared_by {
                if !f.declared_by.contains(&by) {
                    f.declared_by.push(by);
                }
            }
        }
        Some(f) => {
            return Err(setup(format!(
                "{reference}: '{}' is declared by {} and by {} with another type; \
                 one chronolexogram cannot hold both",
                field.name,
                f.first_declared_by(),
                field.first_declared_by()
            )));
        }
    }
    Ok(())
}

/// Whether two fields hold the same table: the same column names with the
/// same types, in the same order. A column's description is no part of it.
fn same_columns(a: Option<&[Column]>, b: Option<&[Column]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| x.name == y.name && x.column_type == y.column_type)
        }
        _ => false,
    }
}

/// The article and the fact name of a fact reference
/// `<regulation>#<article>#<fact>` (schema v0.8.7, RFC-051).
pub fn split_fact(fact: &str) -> Result<(&str, &str)> {
    if !regelrecht_law_model::is_fact_reference(fact) {
        return Err(refused(format!(
            "'{fact}' is no <regulation>#<article>#<fact>"
        )));
    }
    fact.rsplit_once('#')
        .ok_or_else(|| refused(format!("'{fact}' is no <regulation>#<article>#<fact>")))
}

/// The fields of an executogram of the fact `fact`
/// (`<regulation>#<article>#<fact>`, schema v0.8.7, RFC-051), in the law in
/// force on `day`: the parameters the article's `requires` entry for that
/// fact lists, with their types, as the fields of an application are the
/// parameters its item lists. A field that holds the date of the act of a
/// fact with a kind ([`fact_act`]) is not among them: the cell fills it.
///
/// # Errors
///
/// Refused when the article has no version in force on `day` or does not
/// require that fact. With `recorder`, the cell of that authority is about
/// to record an instance: refused first when the fact names who establishes
/// it (`competent_authority`, schema v0.8.8, RFC-051) and does not name this
/// cell. A fact without one may be recorded by any cell.
pub fn fact_fields(
    service: &LawExecutionService,
    fact: &str,
    day: NaiveDate,
    recorder: Option<&Authority>,
) -> Result<Vec<Field>> {
    let dated = fact_act(service, fact, day)?.map(|(_, dated)| dated);
    Ok(fact_record_fields(service, fact, day, recorder)?
        .into_iter()
        .filter(|f| !dated.as_ref().is_some_and(|d| d.contains(&f.name)))
        .collect())
}

/// The kind of act the fact `fact` is an instance of (an act of a
/// declared kind, schema v0.10.0, RFC-062), with the fields of that kind that hold the
/// date of the act: the cell fills those with the day it records the fact,
/// so [`fact_fields`] does not list them. `None` for a fact that names no
/// kind, and for any fact in a regelwerk below v0.10.0, which records it as
/// an executogram.
///
/// # Errors
///
/// Refused as [`fact_fields`] is.
pub fn fact_act(
    service: &LawExecutionService,
    fact: &str,
    day: NaiveDate,
) -> Result<Option<(String, Vec<String>)>> {
    let (basis, _) = split_fact(fact)?;
    let (_, required) = required_fact(service, fact, day)?;
    let law_id = basis.split_once('#').map_or(basis, |(law, _)| law);
    let typed = service
        .resolver()
        .get_law_for_date(law_id, Some(day))
        .is_some_and(|law| law.derives_roles());
    let Some(kind) = required.kind.clone().filter(|_| typed) else {
        return Ok(None);
    };
    // The kind as this regelwerk names it: its own kind first (RFC-062).
    let dated = service
        .resolver()
        .act_date_fields(&kind, Some(law_id), Some(day))
        .map_err(|e| setup(format!("{fact}: {e}")))?;
    // The record keeps the short name, as its address does; the regelwerk
    // names the owner of the kind where it writes it in full.
    Ok(Some((short_kind(&kind).to_string(), dated)))
}

/// Every field a record of the fact `fact` holds: what [`fact_fields`]
/// asks, and the fields of its kind of act that hold the date of the act
/// ([`fact_act`]).
///
/// # Errors
///
/// Refused as [`fact_fields`] is.
fn fact_record_fields(
    service: &LawExecutionService,
    fact: &str,
    day: NaiveDate,
    recorder: Option<&Authority>,
) -> Result<Vec<Field>> {
    let (basis, _) = split_fact(fact)?;
    let (article, required) = required_fact(service, fact, day)?;
    if let Some(authority) = recorder {
        let (law_id, _, _) = fact_parts(fact)?;
        let competent = fact_authority(service, law_id, article, required, day)?;
        refuse_incompetent_fact(competent, fact, authority)?;
    }
    let mut fields = kind_fields_of(service, required, fact, day)?;
    let held: Vec<Field> = required
        .parameters
        .iter()
        .flatten()
        .map(|field| {
            if [
                crate::reading::ROW_ID,
                crate::reading::ROW_BASIS,
                crate::reading::ROW_REFERS_TO,
            ]
            .contains(&field.as_str())
            {
                return Err(setup(format!(
                    "{fact}: the fact holds a field '{field}'; its row gives the executogram's \
                     own id, its article or what it refers to under that name"
                )));
            }
            let p = article
                .get_parameters()
                .iter()
                .find(|p| &p.name == field)
                .ok_or_else(|| {
                    setup(format!(
                        "{fact}: the fact holds '{field}', which is no parameter"
                    ))
                })?;
            Ok(Field::of(p, basis.to_string()))
        })
        .collect::<Result<_>>()?;
    for field in held
        .into_iter()
        .chain(asked_by_hooks(service, required, fact, day)?)
    {
        if !fields.iter().any(|f| f.name == field.name) {
            fields.push(field);
        }
    }
    Ok(fields)
}

/// What the hooks on the act a fact of schema v0.10.0 is ask of it: every
/// parameter such a hook declares, such as the judgments on a medical
/// examination that article 2 of the Regeling gehandicaptenparkeerkaart
/// asks of an issue. A hook says what it asks, and the act holds it
/// (RFC-062); the fields of the kind it reads as `$act.<field>`. A hook that
/// narrows on the record the act concerns is left out: that record is not
/// known before the act is recorded.
fn asked_by_hooks(
    service: &LawExecutionService,
    required: &ArticleFact,
    fact: &str,
    day: NaiveDate,
) -> Result<Vec<Field>> {
    if !required.from_act {
        return Ok(Vec::new());
    }
    let (law_id, number, name) = fact_parts(fact)?;
    let fact_act = regelrecht_engine::FactAct {
        fact: name,
        refers_to: None,
    };
    let hooks = service
        .fact_act_hooks(law_id, number, fact_act, &day.to_string())
        .map_err(|e| setup(format!("{fact}: {e}")))?;
    let mut fields = Vec::new();
    for (hook_law, hook_article) in hooks {
        let declared_by = format!("{hook_law}#{hook_article}");
        let found = article_on(service, &hook_law, &hook_article, day)
            .ok_or_else(|| setup(format!("{declared_by} has no version in force on {day}")))?;
        for p in found.get_parameters() {
            if p.name != regelrecht_engine::ACT_PARAMETER {
                fields.push(Field::of(p, declared_by.clone()));
            }
        }
    }
    Ok(fields)
}

/// The law, the article number and the fact name of a fact reference.
pub(crate) fn fact_parts(fact: &str) -> Result<(&str, &str, &str)> {
    let (basis, name) = split_fact(fact)?;
    let (law_id, number) = basis
        .split_once('#')
        .ok_or_else(|| refused(format!("'{basis}' is no <regulation>#<article>")))?;
    Ok((law_id, number, name))
}

/// The fields of the kind of act a fact of schema v0.10.0 is (RFC-062): a
/// fact is an act, and its kind declares its fields once. Each is required
/// and never null. Empty for a fact written under `requires`, whose fields
/// are the parameters it lists.
fn kind_fields_of(
    service: &LawExecutionService,
    required: &ArticleFact,
    fact: &str,
    day: NaiveDate,
) -> Result<Vec<Field>> {
    let Some(kind) = required.kind.as_deref().filter(|_| required.from_act) else {
        return Ok(Vec::new());
    };
    let (law_id, _, _) = fact_parts(fact)?;
    let declared = service
        .resolver()
        .kind_field_declarations(kind, Some(law_id), Some(day))
        .map_err(|e| setup(format!("{fact}: {e}")))?;
    Ok(declared
        .into_iter()
        .map(|(declared_by, f)| Field {
            name: f.name.clone(),
            type_: f.field_type,
            nullable: false,
            declared_by: vec![declared_by],
            columns: None,
        })
        .collect())
}

/// The article of `fact` in force on `day` and its `requires` entry for
/// that fact. Refused when the article has no version in force on `day` or
/// does not require that fact.
pub(crate) fn required_fact<'s>(
    service: &'s LawExecutionService,
    fact: &str,
    day: NaiveDate,
) -> Result<(&'s Article, &'s ArticleFact)> {
    let (basis, name) = split_fact(fact)?;
    let (law_id, number) = basis
        .split_once('#')
        .ok_or_else(|| refused(format!("'{basis}' is no <regulation>#<article>")))?;
    let article = article_on(service, law_id, number, day)
        .ok_or_else(|| refused(format!("{basis} has no version in force on {day}")))?;
    let required = article.required_fact(name).ok_or_else(|| {
        refused(format!(
            "{basis} requires no fact '{name}' (requires, fact) on {day}"
        ))
    })?;
    // An item that lists no outputs records what is given, but a submission
    // does so on its own path, as what its procedure decides on (RFC-062).
    let roles = service.article_roles(law_id, article, Some(day))?;
    if !roles.records_fact(required) {
        return Err(refused(format!(
            "{basis} establishes {name} as a submission; record it with record_submission, not \
             as a fact"
        )));
    }
    // A kind recorded by its kind alone is one no item of its article
    // performs. When another regelwerk lists it as a decision or a
    // submission, such as a besluit, it takes that path, with its outputs
    // and variant, and is no fact (RFC-062).
    if required.by_kind_alone && service.resolver().kind_computed(name, Some(day)) {
        return Err(refused(format!(
            "{basis} declares the kind {name}, which a regelwerk performs as a decision or a \
             submission; record it on that path, not as a fact"
        )));
    }
    Ok((article, required))
}

/// Whether `authority` decides under the article that requires `fact`
/// (`<regulation>#<article>#<fact>`) in the law in force on `day`: the
/// article names it as competent authority, or, naming none, its regelwerk
/// does. Such an article is the authority's ground to need the fact.
///
/// # Errors
///
/// Refused as [`fact_fields`] is when the article has no version in force on
/// `day` or does not require that fact.
pub fn required_by_article_of(
    service: &LawExecutionService,
    fact: &str,
    day: NaiveDate,
    authority: &Authority,
) -> Result<bool> {
    let (article, _) = required_fact(service, fact, day)?;
    let (basis, _) = split_fact(fact)?;
    let law_id = basis.split_once('#').map_or(basis, |(law, _)| law);
    let competent = article
        .machine_readable
        .as_ref()
        .and_then(|mr| mr.competent_authority.as_ref())
        .or_else(|| {
            service
                .resolver()
                .get_law_for_date(law_id, Some(day))?
                .competent_authority
                .as_ref()
        });
    Ok(competent
        .and_then(|c| c.named())
        .is_some_and(|named| authority.is_named_by(named)))
}

/// The facts of `article` of `law_id` that name `authority` as who
/// establishes them ([`fact_authority`]), as `<law>#<article>#<fact>`.
///
/// # Errors
///
/// As [`fact_authority`].
pub fn facts_established_by(
    service: &LawExecutionService,
    law_id: &str,
    article: &Article,
    authority: &Authority,
    day: NaiveDate,
) -> Result<Vec<String>> {
    let mut established = Vec::new();
    for required in article.get_facts() {
        let Some(fact) = required.fact.as_ref() else {
            continue;
        };
        let named =
            fact_authority(service, law_id, article, required, day)?.and_then(|c| c.named());
        if named.is_some_and(|named| authority.is_named_by(named)) {
            established.push(format!("{law_id}#{}#{fact}", article.number));
        }
    }
    Ok(established)
}

/// Who establishes the fact `required` of `article`: the authority its
/// declaration names (`competent_authority`), or, for an act of a kind
/// another article declares, the `competent_authority` of that kind
/// (RFC-062). `None` when neither names one.
///
/// # Errors
///
/// When the kind is a short name two regelwerken declare.
pub(crate) fn fact_authority<'s>(
    service: &'s LawExecutionService,
    law_id: &str,
    article: &Article,
    required: &'s ArticleFact,
    day: NaiveDate,
) -> Result<Option<&'s CompetentAuthority>> {
    if let Some(named) = &required.competent_authority {
        return Ok(Some(named));
    }
    let Some(kind) = required.kind.as_deref().filter(|_| required.from_act) else {
        return Ok(None);
    };
    // A kind this article declares gave its `competent_authority` to the
    // fact already.
    let declared_here = article
        .machine_readable
        .as_ref()
        .and_then(|mr| mr.act_kinds.as_ref())
        .is_some_and(|kinds| kinds.iter().any(|k| k.declared() == Some(short_kind(kind))));
    if declared_here {
        return Ok(None);
    }
    service
        .resolver()
        .kind_performer(kind, Some(law_id), Some(day))
        .map_err(|e| setup(format!("{}: {e}", required.fact.as_deref().unwrap_or(kind))))
}

/// Refuse to record `fact` in the cell of `authority` when the authority
/// that establishes it ([`fact_authority`]) is named and is not this cell.
fn refuse_incompetent_fact(
    competent: Option<&CompetentAuthority>,
    fact: &str,
    authority: &Authority,
) -> Result<()> {
    let Some(named) = competent.and_then(|competent| competent.named()) else {
        return Ok(());
    };
    if authority.is_named_by(named) {
        return Ok(());
    }
    let names: Vec<String> = named.iter().map(|n| format!("'{}'", n.name)).collect();
    Err(refused(format!(
        "{fact} is established by {}, and the cell is '{}'{}",
        names.join(" or "),
        authority.name,
        authority
            .category
            .as_deref()
            .map(|c| format!(" ({c})"))
            .unwrap_or_default()
    )))
}

/// The item of `roles` that stands on its own in its procedure, such as the
/// withdrawal of an application, when the article takes no decision
/// (RFC-062): it is recorded as a record of its own kind.
fn lone_item<'a>(
    roles: &regelrecht_law_model::ArticleRoles<'a>,
) -> Option<regelrecht_law_model::Produced<'a>> {
    if roles.concluding().is_some() {
        return None;
    }
    roles.alone().into_iter().next()
}

/// The record on its own that `article` of `law_id` establishes on `day`,
/// in the terms of a submission: its kind, and the article itself as the
/// one article that takes part. No stage performs it, so no hook fires on
/// it. `None` when the article has no such item.
fn alone(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    day: NaiveDate,
) -> Result<Option<regelrecht_engine::Submission>> {
    let Some(found) = article_on(service, law_id, article, day) else {
        return Ok(None);
    };
    let roles = service.article_roles(law_id, found, Some(day))?;
    let Some(kind) = lone_item(&roles).and_then(|i| i.kind()) else {
        return Ok(None);
    };
    Ok(Some(regelrecht_engine::Submission {
        kind: kind.to_string(),
        articles: vec![regelrecht_engine::SubmissionArticle {
            law_id: law_id.to_string(),
            article_number: article.to_string(),
            hook_point: None,
        }],
        stage: None,
    }))
}

/// The kind of the decision article `number` of `law_id` takes, in the law
/// in force on `day`, as the template of its procedure says (RFC-062);
/// `None` when it takes none or what it produces is not established.
pub(crate) fn decision_kind_on(
    service: &LawExecutionService,
    law_id: &str,
    number: &str,
    day: NaiveDate,
) -> Result<Option<String>> {
    let Some(article) = article_on(service, law_id, number, day) else {
        return Ok(None);
    };
    let roles = service.article_roles(law_id, article, Some(day))?;
    Ok(roles
        .concluding()
        .and_then(|d| roles.kind(d))
        .map(str::to_string))
}

pub(crate) fn article_on<'s>(
    service: &'s LawExecutionService,
    law_id: &str,
    number: &str,
    day: NaiveDate,
) -> Option<&'s Article> {
    service
        .resolver()
        .get_law_for_date(law_id, Some(day))?
        .find_article_by_number(number)
}

/// Whether a supplied value fits the field. `null` fits a field that can
/// be absent (RFC-036): an application may leave it empty (Awb 4:5 asks to
/// complete it; it is still an application). An amount is in whole
/// eurocents. A date is written `YYYY-MM-DD`, and only so. A decision is a
/// decision value `{basis, fields, findings, outputs}` (schema
/// v0.8.4): an article reference and three objects, with `taken_on` where
/// the cell gave it ([`is_decision_value`]), and nothing else. A table is an
/// array of rows that each fit its columns ([`fits_columns`]).
pub fn fits(field: &Field, value: &serde_json::Value) -> bool {
    use serde_json::Value as J;
    match (field.type_, value) {
        (_, J::Null) => field.nullable,
        (ParameterType::Array, J::Array(rows)) => field
            .columns
            .as_deref()
            .is_none_or(|columns| rows.iter().all(|row| fits_columns(columns, row))),
        (type_, value) => fits_type(type_, value),
    }
}

/// Whether `value`, which is not null, is a value of type `type_`; an array
/// of any rows fits an array.
fn fits_type(type_: ParameterType, value: &serde_json::Value) -> bool {
    use serde_json::Value as J;
    match (type_, value) {
        (ParameterType::String, J::String(_)) => true,
        (ParameterType::Number, J::Number(_)) => true,
        // A decimal as the chronicle holds it ([`stored`]): only a
        // stored value, as one a decision holds; a supplied value that holds
        // the key is refused first.
        (ParameterType::Number, J::Object(_)) => matches!(
            stored::from_stored(value),
            Ok(regelrecht_engine::Value::Decimal(_))
        ),
        (ParameterType::Amount, J::Number(n)) => n.is_i64() || n.is_u64(),
        (ParameterType::Boolean, J::Bool(_)) => true,
        (ParameterType::Date, J::String(s)) => NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .is_ok_and(|d| d.format("%Y-%m-%d").to_string() == *s),
        (ParameterType::Array, J::Array(_)) => true,
        (ParameterType::Object, J::Object(_)) => true,
        (ParameterType::Decision, J::Object(o)) => is_decision_value(o),
        _ => false,
    }
}

/// Whether `row` is a row of a table with `columns` (schema v0.8.20): an
/// object that holds no other key than a column, each value of the column's
/// type or null. A row lacking a column holds null there.
fn fits_columns(columns: &[Column], row: &serde_json::Value) -> bool {
    let Some(row) = row.as_object() else {
        return false;
    };
    row.iter().all(|(name, value)| {
        columns
            .iter()
            .find(|c| &c.name == name)
            .is_some_and(|c| value.is_null() || fits_type(c.column_type, value))
    })
}

/// Whether `value` is a decision value `{basis, fields, findings,
/// outputs}`: the article that decided (`<regulation>#<article>`), and
/// three objects. A decision the cell gives from its chronicle also holds
/// `taken_on`: the article of the submission it was taken on, also
/// `<regulation>#<article>` (RFC-045 §6). A value an article gives
/// (`source.article`) holds no `taken_on`. Nothing else.
pub(crate) fn is_decision_value(value: &serde_json::Map<String, serde_json::Value>) -> bool {
    let reference = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .and_then(|g| g.split_once('#'))
            .is_some_and(|(law, article)| !law.is_empty() && !article.is_empty())
    };
    let taken_on = !value.contains_key("taken_on") || reference("taken_on");
    value.len() == 4 + usize::from(value.contains_key("taken_on"))
        && reference("basis")
        && taken_on
        && ["fields", "findings", "outputs"]
            .iter()
            .all(|key| value.get(*key).is_some_and(serde_json::Value::is_object))
}

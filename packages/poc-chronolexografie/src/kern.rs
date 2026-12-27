//! What the app does with the cell: the process steps and the reduction,
//! apart from HTTP.
//!
//! Every step builds a fresh engine service from the regelwerken in the
//! corpus. That costs a few milliseconds and keeps the steps independent:
//! the cell runs its reductions in the service it gets for a decision,
//! and nothing of that may reach the next step.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::{
    Cell, Disk, EXECUTOGRAM, Error, Executor, Files, Gram, PendingFact, RecordedBy, Reference,
    Request, Simulated, Source, SphereCell, decision, reading, shape,
};
use regelrecht_engine::{
    AnswerProvenance, ArticleResult, Authority, EngineError, FilledBy, LawExecutionService,
    OpenTermFilled, ParameterType, PathNode, PathNodeType,
};
use regelrecht_law_model::stored;
use regelrecht_law_model::{Definition, TypeSpec};
use serde_json::{Map, Value, json};

use crate::casus::{Afleiding, Casus, Indiening, Regelwerken, afleiden, casussen};

pub type Result<T> = std::result::Result<T, Error>;

mod invulhulp;
mod wetswaarden;
pub use invulhulp::{invulhulpen, invulhulpen_zonder_grond, invullen};
pub use wetswaarden::{wetswaarden, wetswaarden_zonder_grond};

/// A case with what follows for it from the law ([`Afleiding`]): the
/// versions of the regelwerken its cell runs, read once at the start, and the
/// cell's directory, with the files it is read from.
#[derive(Debug, Clone)]
pub struct Corpus {
    pub casus: Casus,
    pub afleiding: Afleiding,
    /// Per regelwerk the cell runs: its `$id`, its name and its directory
    /// under its root ([`crate::casus::Regelwerk::map`]).
    regelwerken: Vec<(String, Option<String>, String)>,
    versies: Vec<String>,
    /// Per `$id` and `valid_from` of a regelwerk the cell runs, that
    /// version as written.
    geschreven: BTreeMap<(String, Option<String>), String>,
    cell_dir: PathBuf,
    /// The directories of the other cells of the sphere, in the order of
    /// the case file.
    andere_dirs: Vec<PathBuf>,
    /// Where the cell directories are read from: the disk, or the bundle a
    /// browser holds.
    files: Arc<dyn Files>,
    /// The service on [`Corpus::versies`] once built ([`Corpus::service`]).
    service: Arc<ServiceCache>,
    /// What the UI spec of the case's source says ([`crate::ui_spec`]), or
    /// for a case of this crate its own ([`eigen_ui_spec`]): how the form of
    /// the application fills and shows each field, and the views beside each
    /// decision of the case's cell. Empty without one.
    pub ui_spec: crate::ui_spec::UiSpec,
    /// What the templates of the case's source say, with the house style of
    /// its authority ([`crate::berichten`]): which message to the citizen
    /// follows from which record. Empty without them.
    pub berichten: crate::berichten::Berichtenspec,
}

/// The service of a corpus once built ([`Corpus::service`]).
#[derive(Default)]
struct ServiceCache(std::sync::OnceLock<LawExecutionService>);

impl std::fmt::Debug for ServiceCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.get().is_some() {
            "ServiceCache(built)"
        } else {
            "ServiceCache(empty)"
        })
    }
}

/// The cells of the sphere of a cell, as it asks them ([`SphereCell`]).
pub type Sfeer<'c> = Vec<&'c dyn SphereCell>;

/// A cell of the case that runs on another server, as this one asks it: by
/// the questions it answers over the wire, never by a chronicle here (the
/// paper: "altijd de bron wordt geraadpleegd").
pub type Elders = Vec<Arc<dyn SphereCell + Send + Sync>>;

/// The cell of the case and the other cells of its sphere (RFC-048). It
/// reads as the case's cell; a step that decides passes the others along.
///
/// A cell that runs elsewhere ([`Cellen::met_elders`]) keeps its place
/// among them with an empty chronicle, so the case reads as always, but
/// every sphere this gives holds the cell elsewhere in its stead, and no
/// step records in it.
pub struct Cellen {
    pub eigen: Cell,
    pub andere: Vec<Cell>,
    elders: Elders,
}

impl std::fmt::Debug for Cellen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cellen")
            .field("eigen", &self.eigen)
            .field("andere", &self.andere)
            .field("elders", &self.elders().collect::<Vec<_>>())
            .finish()
    }
}

/// `cell` as a cell of a sphere asks it: the cell of `elders` of the same
/// recording actor when it runs elsewhere, else the cell itself.
fn als_sfeer<'c>(elders: &'c Elders, cell: &'c Cell) -> &'c dyn SphereCell {
    elders
        .iter()
        .find(|e| e.recording_actor() == cell.recording_actor())
        .map_or(cell as &dyn SphereCell, |e| &**e as &dyn SphereCell)
}

/// Refuse to record in `cel` when it runs elsewhere: its server records in
/// it, and this one has no chronicle of it.
fn niet_elders(elders: &Elders, cel: &str) -> Result<()> {
    if elders.iter().any(|e| e.recording_actor() == cel) {
        return Err(Error::Refused(format!(
            "'{cel}' runs on another server, which records in its chronicle"
        )));
    }
    Ok(())
}

impl Cellen {
    /// The cells with `elders` running elsewhere: each takes the place of
    /// the cell of the case with its recording actor in every sphere.
    ///
    /// # Errors
    ///
    /// Refused when a cell of `elders` is no cell of this case.
    pub fn met_elders(mut self, elders: Elders) -> Result<Self> {
        for e in &elders {
            let cel = e.recording_actor();
            if !std::iter::once(&self.eigen)
                .chain(&self.andere)
                .any(|c| c.recording_actor() == cel)
            {
                return Err(Error::Refused(format!("'{cel}' is no cell of this case")));
            }
        }
        self.elders = elders;
        Ok(self)
    }

    /// The cells of the case that run elsewhere, by their recording actor.
    pub fn elders(&self) -> impl Iterator<Item = &str> {
        self.elders.iter().map(|e| e.recording_actor())
    }

    /// Whether the cell `cel` runs elsewhere.
    pub fn draait_elders(&self, cel: &str) -> bool {
        self.elders().any(|e| e == cel)
    }

    /// The other cells, as a decision takes them along.
    pub fn sfeer(&self) -> Sfeer<'_> {
        self.andere
            .iter()
            .map(|c| als_sfeer(&self.elders, c))
            .collect()
    }

    /// The bindings of a policy in force on `on` to an answer that one of
    /// the cells gives (RFC-048): of the case's cell or of another cell of
    /// the case. A term such a binding fills is no judgement the form asks.
    pub fn gebonden(&self, service: &LawExecutionService, on: NaiveDate) -> Vec<reading::Binding> {
        reading::bindings(service, on)
            .into_iter()
            .filter(|b| {
                std::iter::once(&self.eigen)
                    .chain(&self.andere)
                    .any(|cell| cell.answers().contains_key(&b.answer))
            })
            .collect()
    }

    /// The case's cell to record in, and the others to ask.
    fn splits(&mut self) -> (&mut Cell, Sfeer<'_>) {
        let Self {
            eigen,
            andere,
            elders,
        } = self;
        let sfeer = andere.iter().map(|c| als_sfeer(elders, c)).collect();
        (eigen, sfeer)
    }

    /// The chronicle of every cell, the case's cell first, as
    /// [`Corpus::herstellen`] takes them back.
    pub fn kronieken(&self) -> Vec<Vec<Gram>> {
        std::iter::once(&self.eigen)
            .chain(&self.andere)
            .map(|c| c.grams().to_vec())
            .collect()
    }

    /// The other cell `cel` to record in, and as its sphere every other
    /// cell of the case, the case's own among them: the court decides as
    /// the case's cell does, with the cells of the case beside it.
    ///
    /// # Errors
    ///
    /// Refused when `cel` is no other cell of this case, or runs elsewhere.
    pub fn splits_op(&mut self, cel: &str) -> Result<(&mut Cell, Sfeer<'_>)> {
        niet_elders(&self.elders, cel)?;
        let Self {
            eigen,
            andere,
            elders,
        } = self;
        let mut gevonden = None;
        let mut sfeer: Sfeer<'_> = vec![als_sfeer(elders, eigen)];
        for c in andere.iter_mut() {
            if gevonden.is_none() && c.recording_actor() == cel {
                gevonden = Some(c);
            } else {
                sfeer.push(als_sfeer(elders, c));
            }
        }
        let cell = gevonden
            .ok_or_else(|| Error::Refused(format!("'{cel}' is no other cell of this case")))?;
        Ok((cell, sfeer))
    }

    /// [`Cellen::splits_op`] to read: the other cell `cel` and its sphere.
    ///
    /// # Errors
    ///
    /// Refused when `cel` is no other cell of this case.
    pub fn op(&self, cel: &str) -> Result<(&Cell, Sfeer<'_>)> {
        let cell = self
            .andere
            .iter()
            .find(|c| c.recording_actor() == cel)
            .ok_or_else(|| Error::Refused(format!("'{cel}' is no other cell of this case")))?;
        let sfeer = std::iter::once(&self.eigen)
            .chain(self.andere.iter().filter(|c| c.recording_actor() != cel))
            .map(|c| als_sfeer(&self.elders, c))
            .collect();
        Ok((cell, sfeer))
    }

    /// The cell `cel` of the case, the case's own or another, to record in,
    /// with every other cell of the case as its sphere.
    ///
    /// # Errors
    ///
    /// Refused when `cel` is no cell of this case, or runs elsewhere.
    pub fn splits_voor(&mut self, cel: &str) -> Result<(&mut Cell, Sfeer<'_>)> {
        niet_elders(&self.elders, cel)?;
        if self.eigen.recording_actor() == cel {
            Ok(self.splits())
        } else {
            self.splits_op(cel)
        }
    }

    /// [`Cellen::splits_voor`] to read.
    ///
    /// # Errors
    ///
    /// Refused when `cel` is no cell of this case.
    pub fn voor(&self, cel: &str) -> Result<(&Cell, Sfeer<'_>)> {
        if self.eigen.recording_actor() == cel {
            Ok((&self.eigen, self.sfeer()))
        } else {
            self.op(cel)
        }
    }

    /// The cell whose chronicle holds the record `id`, by its recording
    /// actor.
    pub fn houder(&self, id: &str) -> Result<&str> {
        std::iter::once(&self.eigen)
            .chain(&self.andere)
            .find(|c| c.grams().iter().any(|g| g.id == id))
            .map(Cell::recording_actor)
            .ok_or_else(|| Error::Refused(format!("no cell of this case holds '{id}'")))
    }

    /// The record `id`, in whichever cell of the case holds it.
    pub fn gram(&self, id: &str) -> Result<&Gram> {
        std::iter::once(&self.eigen)
            .chain(&self.andere)
            .flat_map(|c| c.grams())
            .find(|g| g.id == id)
            .ok_or_else(|| Error::Refused(format!("no cell of this case holds '{id}'")))
    }

    /// Copies of every cell with the chronicle in memory, to try a decision
    /// on ([`Cell::sandbox`]); the cells elsewhere stay elsewhere.
    pub fn sandbox(&self) -> Self {
        Self {
            eigen: self.eigen.sandbox(),
            andere: self.andere.iter().map(Cell::sandbox).collect(),
            elders: self.elders.clone(),
        }
    }
}

impl std::ops::Deref for Cellen {
    type Target = Cell;
    fn deref(&self) -> &Cell {
        &self.eigen
    }
}

impl Corpus {
    /// The case `casus` on the corpus at `roots` (this crate's `corpus/`,
    /// or for a case from a source that source alone) in `files`,
    /// whose regelwerken are `regelwerken`: its cell at `<root>/cells/<cel>`
    /// of the first root that has it, and what follows from the law within
    /// its corpus ([`afleiden`], [`Regelwerken::voor`]).
    ///
    /// # Errors
    ///
    /// When the case's references do not resolve, its cell cannot be read,
    /// or what follows from the law cannot be derived from its regelwerken.
    pub fn load(
        files: Arc<dyn Files>,
        roots: &[PathBuf],
        regelwerken: &Regelwerken,
        mut casus: Casus,
    ) -> Result<Self> {
        casus.verwijzingen_kloppen()?;
        let cell_dir = cel_dir(&*files, roots, &casus.cel);
        let cell = Cell::in_memory_from(&*files, &casus.cel, &cell_dir)?;
        let andere_dirs: Vec<PathBuf> = casus
            .andere_cellen
            .iter()
            .map(|a| cel_dir(&*files, roots, &a.cel))
            .collect();
        let andere = casus
            .andere_cellen
            .iter()
            .zip(&andere_dirs)
            .map(|(a, dir)| Cell::in_memory_from(&*files, &a.cel, dir))
            .collect::<Result<Vec<_>>>()?;
        let cells: Vec<&Cell> = std::iter::once(&cell).chain(&andere).collect();
        let regelwerken = &regelwerken.voor(&casus)?;
        let afleiding = afleiden(regelwerken, &casus, &cells)?;
        casus.uitkomst = crate::casus::uitkomst(regelwerken, &casus, &afleiding)?;
        casus.voorbeeld.klopt(&casus.id, &afleiding)?;
        let mut versies = Vec::new();
        let mut geschreven = BTreeMap::new();
        let mut gelezen = Vec::new();
        for id in &afleiding.regelwerken {
            let werk = regelwerken
                .get(id)
                .ok_or_else(|| Error::Setup(format!("'{id}' is not in the corpus")))?;
            versies.extend(werk.versies.iter().map(|(yaml, _)| yaml.clone()));
            for (yaml, law) in &werk.versies {
                geschreven.insert((law.id.clone(), law.valid_from.clone()), yaml.clone());
            }
            let naam = werk.versies.last().and_then(|(_, law)| law.name.clone());
            gelezen.push((id.clone(), naam, werk.map.clone()));
        }
        Ok(Self {
            casus,
            afleiding,
            regelwerken: gelezen,
            versies,
            geschreven,
            cell_dir,
            andere_dirs,
            files,
            service: Arc::default(),
            ui_spec: crate::ui_spec::UiSpec::default(),
            berichten: crate::berichten::Berichtenspec::default(),
        })
    }

    /// Every case in `casus_dir` on the corpus at `root`, on disk.
    pub fn alle(root: &Path, casus_dir: &Path) -> Result<Vec<Self>> {
        Self::alle_in(Arc::new(Disk), &[root.to_path_buf()], casus_dir)
    }

    /// Every case in `casus_dir` on the corpus at `roots`, all in `files`,
    /// each with its own UI spec ([`eigen_ui_spec`]).
    pub fn alle_in(
        files: Arc<dyn Files>,
        roots: &[PathBuf],
        casus_dir: &Path,
    ) -> Result<Vec<Self>> {
        let regelwerken = Regelwerken::load(&*files, roots)?;
        casussen(&*files, casus_dir)?
            .into_iter()
            .map(|c| {
                let spec = eigen_ui_spec(&*files, casus_dir, &c.id)?;
                let mut corpus = Self::load(Arc::clone(&files), roots, &regelwerken, c)?;
                corpus.ui_spec = spec;
                Ok(corpus)
            })
            .collect()
    }

    /// The case's cell and the other cells it takes along ([`Cellen`]), each
    /// with the catalogue in its directory and a chronicle that holds what
    /// it knew before the first scenario (its `begin`), recorded through the
    /// cell as any step: an executogram per fact
    /// (`Cell::record_executogram`).
    /// For vakantieverlof that is where the school is established; with the
    /// school's own holidays in its policy, the cell answers whether leave
    /// falls outside the school holidays and the head is not asked.
    pub fn cell(&self) -> Result<Cellen> {
        let eigen = self.begonnen(&self.casus.cel, &self.cell_dir, self.casus.begin.as_ref())?;
        let andere = self
            .casus
            .andere_cellen
            .iter()
            .zip(&self.andere_dirs)
            .map(|(a, dir)| self.begonnen(&a.cel, dir, a.begin.as_ref()))
            .collect::<Result<Vec<Cell>>>()?;
        Ok(Cellen {
            eigen,
            andere,
            elders: Vec::new(),
        })
    }

    /// The case's cell and the other cells of its sphere with the
    /// chronicles `kronieken` held before, in the order of [`Corpus::cell`]
    /// and of [`Cellen::kronieken`]: a game kept across a reload. Each is
    /// checked as a chronicle read from a file ([`Cell::restore`]), and a
    /// count that does not match the case's cells is an error.
    pub fn herstellen(&self, kronieken: Vec<Vec<Gram>>) -> Result<Cellen> {
        let cellen: Vec<(&str, &Path)> =
            std::iter::once((self.casus.cel.as_str(), self.cell_dir.as_path()))
                .chain(
                    self.casus
                        .andere_cellen
                        .iter()
                        .zip(&self.andere_dirs)
                        .map(|(a, dir)| (a.cel.as_str(), dir.as_path())),
                )
                .collect();
        if kronieken.len() != cellen.len() {
            return Err(Error::Setup(format!(
                "case '{}' has {} cells, not {}",
                self.casus.id,
                cellen.len(),
                kronieken.len()
            )));
        }
        let mut cells = cellen
            .into_iter()
            .zip(kronieken)
            .map(|((cel, dir), grams)| Cell::restore(&*self.files, cel, dir, grams))
            .collect::<Result<Vec<_>>>()?
            .into_iter();
        let eigen = cells
            .next()
            .ok_or_else(|| Error::Setup("a case has its own cell".into()))?;
        Ok(Cellen {
            eigen,
            andere: cells.collect(),
            elders: Vec::new(),
        })
    }

    /// The cell `cel` in `dir`, with what `begin` records. An executogram
    /// that refers to an earlier one by its kenmerk refers to the record
    /// the cell made of it. Each executogram of the begin becomes exactly
    /// one record, in order, before any other: [`verwezen`] finds a record
    /// of the begin by that place.
    fn begonnen(&self, cel: &str, dir: &Path, begin: Option<&crate::casus::Begin>) -> Result<Cell> {
        let mut cell = Cell::in_memory_from(&*self.files, cel, dir)?;
        let Some(begin) = begin else {
            return Ok(cell);
        };
        let service = self.service()?;
        let mut ids: BTreeMap<&str, String> = BTreeMap::new();
        for e in &begin.executogrammen {
            // Corpus::load checked every reference (Casus::verwijzingen_kloppen).
            let refers_to = match &e.verwijst_naar {
                Some(naar) => Some(ids.get(naar.as_str()).ok_or_else(|| {
                    Error::Setup(format!(
                        "unchecked reference '{naar}' in the begin of '{cel}'"
                    ))
                })?),
                None => None,
            };
            let gram = cell.record_executogram_referring(
                service,
                &e.feit,
                &e.velden,
                refers_to.map(String::as_str),
                e.datum.unwrap_or(begin.datum),
            )?;
            if let Some(k) = &e.kenmerk {
                ids.insert(k, gram.id);
            }
        }
        Ok(cell)
    }

    /// The version of the regelwerk `id` the cell runs that is valid from
    /// `valid_from`, as written.
    fn yaml_van(&self, id: &str, valid_from: &Option<String>) -> Option<&str> {
        self.geschreven
            .get(&(id.to_string(), valid_from.clone()))
            .map(String::as_str)
    }

    /// The submission that `artikel` establishes in this case, or a
    /// refusal for an article that establishes none a cell of the case
    /// decides on.
    fn indiening(&self, artikel: &str) -> Result<&Indiening> {
        self.afleiding.indiening(artikel).ok_or_else(|| {
            Error::Refused(format!(
                "{artikel} establishes no submission that a cell of the case '{}' decides on",
                self.casus.id
            ))
        })
    }

    /// The article whose decision the submission `op` asks for, as
    /// `(law, article)`: the one [`Indiening::besluit`] names for the article
    /// that established it.
    fn gevraagd(&self, cellen: &Cellen, op: &str) -> Result<(&str, &str)> {
        let ingediend = cellen.gram(op)?;
        let indiening = self.indiening(&ingediend.basis).map_err(|_| {
            Error::Refused(format!(
                "'{op}' is no submission a cell of this case decides on: it is a {} under {}",
                ingediend.kind, ingediend.basis
            ))
        })?;
        basis(&indiening.besluit)
    }

    /// What the article at `reference` establishes in this case
    /// ([`Establishes`]): `<regelwerk>#<article>`, or
    /// `<regelwerk>#<article>#<fact>` for a fact. An article that
    /// establishes a submission and also takes the decision on it is a
    /// submission here; [`record`] takes its decision when the record it
    /// refers to is a submission that asks for it.
    ///
    /// # Errors
    ///
    /// Refused when `reference` is neither.
    pub fn establishes(&self, reference: &str) -> Result<Establishes> {
        let derived = &self.afleiding;
        Ok(match reference.split('#').count() {
            3 => Establishes::Fact,
            2 if derived.indiening(reference).is_some() => Establishes::Submission,
            2 if derived.ambtshalve.iter().any(|x| x.artikel == reference) => {
                Establishes::ExOfficioDecision
            }
            2 => Establishes::Decision,
            _ => {
                return Err(Error::Refused(format!(
                    "'{reference}' is no reference to an article (<regelwerk>#<article>) or to a \
                     fact (<regelwerk>#<article>#<fact>)"
                )));
            }
        })
    }

    /// The name of the cell `cel` as the visitor reads it.
    pub fn cel_naam<'a>(&'a self, cel: &'a str) -> &'a str {
        if cel == self.casus.cel {
            return &self.casus.cel_naam;
        }
        self.casus
            .andere_cellen
            .iter()
            .find(|a| a.cel == cel)
            .map_or(cel, |a| a.cel_naam.as_str())
    }

    /// The paths of the cells the case runs under `cells/` of the corpus: its own,
    /// and the other cells of its sphere (RFC-048), the court among them.
    pub fn cellen(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.casus.cel.as_str())
            .chain(self.casus.andere_cellen.iter().map(|a| a.cel.as_str()))
    }

    /// A service with every regelwerk the cell runs, built on first use and
    /// kept: building it parses every version, and a decision asks for it
    /// many times. The versions never change after the corpus is read, so a
    /// clone of the corpus shares it.
    ///
    /// # Errors
    ///
    /// When a version does not load into the engine; nothing is kept then,
    /// so the next call tries again.
    pub fn service(&self) -> Result<&LawExecutionService> {
        if let Some(service) = self.service.0.get() {
            return Ok(service);
        }
        let mut service = LawExecutionService::new();
        for yaml in &self.versies {
            service.load_law(yaml)?;
        }
        // Two threads may build it at once; the first one kept counts.
        Ok(self.service.0.get_or_init(|| service))
    }

    /// What the chronicle `grams` of a cell of the case says about the
    /// process ([`crate::stand::stand`]), on the service of this corpus and
    /// with its submissions.
    ///
    /// # Errors
    ///
    /// When the service does not build, or a record names no article in its
    /// basis.
    pub fn stand(&self, grams: &[Gram]) -> Result<crate::stand::Stand> {
        crate::stand::stand(self.service()?, &self.afleiding.indieningen, grams)
    }

    /// The law and article whose decision the application asks for.
    fn decision_law(&self) -> &str {
        &self.afleiding.decision_law
    }

    fn decision(&self) -> &str {
        &self.afleiding.decision
    }

    /// The case as the app shows it: its text and scenarios, and what
    /// follows from the law.
    pub fn beschrijving(&self) -> Value {
        let c = &self.casus;
        let a = &self.afleiding;
        // Per submission and per decision taken ex officio, the cell that
        // decides, by the name the case gives it.
        let indieningen: Vec<Value> = a
            .indieningen
            .iter()
            .map(|i| {
                json!({
                    "artikel": i.artikel,
                    "soort": i.soort,
                    "besluit": i.besluit,
                    "cel": i.cel,
                    "cel_naam": self.cel_naam(&i.cel),
                    "ontvangst": i.ontvangst,
                })
            })
            .collect();
        let ambtshalve: Vec<Value> = a
            .ambtshalve
            .iter()
            .map(|x| json!({ "artikel": x.artikel, "cel": x.cel, "cel_naam": self.cel_naam(&x.cel) }))
            .collect();
        json!({
            "id": c.id,
            "bron": c.bron,
            "titel": c.titel,
            "cel": c.cel,
            "cel_naam": c.cel_naam,
            "speeldatum": c.speeldatum,
            "uitkomst": c.uitkomst,
            "oordelen": c.oordelen,
            "dag_van_indienen": c.dag_van_indienen,
            "voorbeeld": c.voorbeeld,
            "begin": c.begin,
            "andere_cellen": c.andere_cellen,
            "inloggen": c.inloggen,
            "scenarios": c.scenarios,
            "artikel": c.artikel,
            "besluit": format!("{}#{}", a.decision_law, a.decision),
            "indieningen": indieningen,
            "ambtshalve": ambtshalve,
            "rol": a.rol,
            "regelwerken": self.regelwerken.iter().map(|(id, naam, map)| json!({
                "id": id,
                "naam": naam,
                "map": map,
            })).collect::<Vec<_>>(),
        })
    }

    /// The case in the list a visitor chooses from.
    pub fn kaart(&self) -> Value {
        let c = &self.casus;
        json!({
            "id": c.id,
            "bron": c.bron,
            "titel": c.titel,
            "cel_naam": c.cel_naam,
            "besluit": format!("{}#{}", self.decision_law(), self.decision()),
            "rol": self.afleiding.rol,
        })
    }
}

/// The directory of the cell `cel`: under `cells` of the first of `roots`
/// that has it, or else of the first root, where loading it says it is
/// missing.
fn cel_dir(files: &dyn Files, roots: &[PathBuf], cel: &str) -> PathBuf {
    let onder = |root: &PathBuf| root.join("cells").join(cel);
    roots
        .iter()
        .map(onder)
        .find(|dir| files.is_dir(dir))
        .or_else(|| roots.first().map(onder))
        .unwrap_or_else(|| Path::new("cells").join(cel))
}

/// The unit of a value the law declares with this type and `type_spec`. An
/// amount without a unit is counted in eurocent, as schema v0.9.0 and later
/// write it (RFC-055).
fn eenheid(ty: ParameterType, spec: Option<&TypeSpec>) -> Option<&str> {
    spec.and_then(|t| t.unit.as_deref())
        .or_else(|| (ty == ParameterType::Amount).then_some("eurocent"))
}

/// The unit the law gives the parameter, input, output or definition `naam`
/// of `art`, such as `eurocent` ([`eenheid`]).
pub(crate) fn eenheid_van<'a>(
    art: &'a regelrecht_law_model::Article,
    naam: &str,
) -> Option<&'a str> {
    let p = art
        .get_parameters()
        .iter()
        .find(|p| p.name == naam)
        .map(|p| (p.param_type, p.type_spec.as_ref()));
    let i = art
        .get_inputs()
        .iter()
        .find(|i| i.name == naam)
        .map(|i| (i.input_type, i.type_spec.as_ref()));
    let o = art
        .get_outputs()
        .iter()
        .find(|o| o.name == naam)
        .map(|o| (o.output_type, o.type_spec.as_ref()));
    if let Some((ty, spec)) = p.or(i).or(o) {
        return eenheid(ty, spec);
    }
    match art.get_definitions()?.get(naam)? {
        Definition::Structured {
            def_type: Some(ty),
            type_spec,
            ..
        } => eenheid(*ty, type_spec.as_ref()),
        definition => definition.unit(),
    }
}

/// The refusal of `format: euro` on a field whose unit the law does not give
/// as eurocent: the screen derives its factor of 100 from that unit, so
/// without it there is nothing to convert.
pub(crate) fn euro_zonder_eurocent(naam: &str, waar: &str, eenheid: Option<&str>) -> String {
    format!(
        "'{naam}' has `format: euro`, but {waar} gives it the unit {}; a screen shows only \
         an amount (`type: amount`, in eurocent) in euros",
        eenheid.map_or("none".to_string(), |e| format!("'{e}'"))
    )
}

/// `<law>#<article>` as `(law, article)`.
fn basis(artikel: &str) -> Result<(&str, &str)> {
    artikel
        .split_once('#')
        .ok_or_else(|| Error::Setup(format!("'{artikel}' names no article")))
}

/// The object `v` as a map; a value that is no object is an error.
fn object(v: Value) -> Result<Map<String, Value>> {
    match v {
        Value::Object(m) => Ok(m),
        v => Err(Error::Setup(format!("{v} is no object"))),
    }
}

/// A field as the forms show it. A table (schema v0.8.20) also names its
/// columns, each with its name and type; a row may leave any of them empty.
fn veld(field: &shape::Field) -> Value {
    let mut veld = Map::new();
    veld.insert("naam".into(), json!(field.name));
    veld.insert("type".into(), json!(field.type_));
    veld.insert("mag_leeg".into(), json!(field.nullable));
    veld.insert("basis".into(), json!(field.first_declared_by()));
    if let Some(columns) = &field.columns {
        let kolommen = columns
            .iter()
            .map(|c| json!({ "naam": c.name, "type": c.column_type }))
            .collect();
        veld.insert("kolommen".into(), Value::Array(kolommen));
    }
    Value::Object(veld)
}

/// The fields of a submission that its submitter fills: not a field of
/// type `decision`, which the cell fills from the decision it refers to.
fn in_te_vullen(shape: &shape::Shape) -> Vec<Value> {
    shape
        .fields
        .iter()
        .filter(|f| f.type_ != ParameterType::Decision)
        .map(veld)
        .collect()
}

/// The findings the deciding article of `shape` asks of `wie`, the
/// authority that decides: not those of a policy that fills one of its
/// terms.
fn eigen_oordelen<'s>(
    shape: &'s decision::DecisionShape,
    wie: &'s Authority,
) -> impl Iterator<Item = &'s regelrecht_engine::DecisionTerm> {
    shape
        .terms
        .iter()
        .filter(|t| t.is_finding(wie) && t.law_id == shape.law_id && t.article == shape.article)
}

/// The open term `term` of the article `waar` (`<law>#<article>`) if it is
/// one a policy leaves to the authority for a case: the article fills a
/// term of another (`implements`) and judges this one per case, with
/// nothing filling it (RFC-048 §2), as the engine says
/// ([`LawExecutionService::decision_terms`]). The article need not be one
/// the decision reaches through `implements`: a policy may fill a term of a
/// regulation the decision reads.
fn beleid_laat_oordelen(
    service: &LawExecutionService,
    term: &str,
    waar: &str,
    on: NaiveDate,
) -> Option<regelrecht_engine::DecisionTerm> {
    let (law, article) = waar.split_once('#')?;
    let vult = service
        .resolver()
        .get_law_for_date(law, Some(on))?
        .find_article_by_number(article)?
        .get_implements()
        .is_some_and(|i| !i.is_empty());
    if !vult {
        return None;
    }
    service
        .decision_terms(law, article, &on.to_string(), &Default::default())
        .ok()?
        .into_iter()
        .find(|t| t.id == term && t.declared_by() == waar && t.asks_finding())
}

/// The fields the article of `gram` gives it itself: the parameters of its
/// fact (`requires`), or those of the submission or the outputs of the
/// decision it is (`produces`). So not what a hook adds, such as the term of
/// Awb 6:8, nor the data derived for a decision. Empty when its article is
/// not in the corpus or does not produce it.
fn eigen_velden(service: &LawExecutionService, gram: &Gram) -> Vec<String> {
    let Some((law_id, article)) = gram.basis.split_once('#').and_then(|(law_id, number)| {
        let article = service
            .resolver()
            .get_law_for_date(law_id, Some(gram.recorded_on))?
            .find_article_by_number(number)?;
        Some((law_id, article))
    }) else {
        return Vec::new();
    };
    if let Some(fact) = &gram.fact {
        return article
            .required_fact(fact)
            .and_then(|r| r.parameters.clone())
            .unwrap_or_default();
    }
    let kind = Some(gram.kind.as_str());
    let Ok(rollen) = service.article_roles(law_id, article, Some(gram.recorded_on)) else {
        return Vec::new();
    };
    let items = article.get_produced();
    if let Some(item) = items.iter().find(|p| rollen.submission_kind(**p) == kind) {
        let eigen = article.parameters_of(*item).into_iter();
        let uit = item.listed_outputs().into_iter().flatten();
        return eigen.map(str::to_string).chain(uit.cloned()).collect();
    }
    items
        .iter()
        .find(|p| rollen.submission_kind(**p).is_none() && rollen.kind(**p) == kind)
        .map(|item| rollen.outputs_of(*item))
        .unwrap_or_default()
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// What the law asks on `on`, per article: the fields of each submission
/// the case's regelwerken establish (`indieningen`), and per decision what
/// the authority that takes it finds and gives (`besluiten`), for a
/// decision on a submission and for one taken ex officio alike. All of it
/// is derived from the law, for this cell: a term the cell answers from its
/// chronicle is no finding of the authority, so the form does not ask it. A
/// submission that refers to a decision does not change what that decision
/// was taken on; a smaller request is a new application. What the
/// authority finds anew on such a submission follows from the decision it
/// refers to ([`voor_beslissen`]).
pub fn vormen(corpus: &Corpus, cell: &Cellen, on: NaiveDate) -> Result<Value> {
    vormen_voor(corpus, cell, cell.eigen.recording_actor(), on)
}

/// [`vormen`] for a process run by the cell `uitvoerder`: what that cell
/// records and awaits stands under `eigen`, and the other cells under
/// `andere_cellen`. A server that works for another cell than the case's
/// own, such as the inspection service on a server of its own, gives its
/// employees their own open work so.
///
/// # Errors
///
/// As [`vormen`], and refused when `uitvoerder` is no cell of the case.
pub fn vormen_voor(
    corpus: &Corpus,
    cell: &Cellen,
    uitvoerder: &str,
    on: NaiveDate,
) -> Result<Value> {
    let service = corpus.service()?;
    let beantwoord = cell.gebonden(service, on);
    let moment = |s: &shape::Shape| {
        s.moment
            .as_ref()
            .map(|m| json!({ "parameter": m.parameter, "basis": m.declared_by }))
    };
    let mut indieningen = Map::new();
    let mut besluiten = Map::new();
    for i in &corpus.afleiding.indieningen {
        let (law, article) = basis(&i.artikel)?;
        let vorm = shape::derive(service, law, article, on)?;
        let mut indiening = json!({
            "soort": vorm.kind,
            "basis": vorm.basis(),
            "velden": in_te_vullen(&vorm),
            "moment": moment(&vorm),
            "termijn": termijnveld(&vorm),
            "besluit": i.besluit,
            "cel": i.cel,
            "uitleg": uitleg(service, &i.artikel, on),
        });
        // Every submission: the fields the system fills ([`door_het_systeem`])
        // and those the form does not show, as far as its form asks them; a
        // case may have more than one kind of application, such as one for a
        // duplicate beside the case's own. The case's own application also:
        // who the applicant can log in as ([`inloggen`]) and the fields the UI
        // spec prefills, each with its source ([`voorinvullen`]).
        let spec = &corpus.ui_spec;
        let inlogveld = corpus.casus.inloggen.as_ref().map(|i| i.veld.as_str());
        indiening["systeem"] = door_het_systeem(spec, &vorm, inlogveld, on);
        indiening["verborgen"] = json!(
            spec.verborgen
                .iter()
                .filter(|veld| vraagt(&vorm, veld))
                .collect::<Vec<_>>()
        );
        if i.artikel == corpus.casus.artikel {
            indiening["inloggen"] = inloggen(corpus, cell, service, &vorm, on)?;
            indiening["prefill"] = json!(
                spec.prefill
                    .iter()
                    .filter(|(veld, _)| vraagt(&vorm, veld))
                    .collect::<BTreeMap<_, _>>()
            );
        }
        indieningen.insert(i.artikel.clone(), indiening);
        if !besluiten.contains_key(&i.besluit) {
            let vorm = besluit_vorm(
                corpus,
                service,
                cell,
                &beantwoord,
                &i.besluit,
                &i.cel,
                false,
                on,
            )?;
            besluiten.insert(i.besluit.clone(), vorm);
        }
    }
    for a in &corpus.afleiding.ambtshalve {
        let vorm = besluit_vorm(
            corpus,
            service,
            cell,
            &beantwoord,
            &a.artikel,
            &a.cel,
            true,
            on,
        )?;
        besluiten.insert(a.artikel.clone(), vorm);
    }
    let (eigen, andere) = per_cel(service, corpus, cell, uitvoerder, on)?;
    Ok(json!({
        "indieningen": indieningen,
        "besluiten": besluiten,
        "andere_cellen": andere,
        "eigen": eigen,
        "per_besluit": weergaven(service, corpus, on),
        // Per field how a screen names it, where the UI spec says so
        // (`label`, `help`): by field name, for every form alike.
        "teksten": corpus.ui_spec.teksten,
        // The order the UI spec names the fields in: a screen shows them so,
        // and a field it does not name after them, in the order of the law.
        "volgorde": corpus.ui_spec.volgorde,
        "delen": corpus.ui_spec.delen,
        "verplicht": corpus.ui_spec.verplicht,
        // The field whose value names the applicant on a list, where the UI
        // spec marks one (`display_name`).
        "weergavenaam": corpus.ui_spec.weergavenaam,
        // The opening sentence of the case's application form (`intro`).
        "aanhef": corpus.ui_spec.aanhef,
        // The confirmation a decision asks before it is recorded (`confirm`).
        "bevestiging": corpus.ui_spec.bevestiging,
        // Whether a decision is prepared and taken on one screen
        // (`decision_flow: direct`).
        "besluit_direct": corpus.ui_spec.besluit_direct,
        // Per field the form shows only on a condition, that condition
        // (`visible_when`).
        "voorwaarden": corpus.ui_spec.voorwaarden,
        // Per finding a decision asks only on a condition on the submission
        // decided on, that condition (`ask_when`); the form of the decision
        // that takes it holds its field (`op_voorwaarde`).
        "vraag_als": corpus.ui_spec.vraag_als,
        // The standard motivation of a decision per outcome (`motivation`).
        "motivering": corpus.ui_spec.motivering,
        // The outcome that holds the last day to decide on a submission
        // (`deadline`).
        "uiterste_datum": corpus.ui_spec.uiterste_datum,
        // Whether the work queue offers a search field and filters
        // (`queue_search`).
        "werkvoorraad_zoeken": corpus.ui_spec.werkvoorraad_zoeken,
        // Whether the chronicle offers a search field and filters
        // (`chronicle_filter`).
        "kroniek_filter": corpus.ui_spec.kroniek_filter,
        // Whether employees keep notes beside a submission (`notes`).
        "notities": corpus.ui_spec.notities,
        // The list Te beslissen and the share it marks as in the sample
        // (`decide_list`).
        "beslislijst": corpus.ui_spec.beslislijst,
        // Whether an employee enters an application received on paper, and
        // the field that then says so (`paper_intake`).
        "papieren_invoer": corpus.ui_spec.papieren_invoer,
        // Per prefilled field whose prefill the applicant confirms with a
        // checkbox, how (`confirm_prefill`).
        "bevestig_voorinvulling": corpus.ui_spec.bevestig_voorinvulling,
        // Per field a rule checks, the rule's output and the message per
        // value of it (`check`), for a caller that computes it as the
        // applicant types ([`controles`]).
        "controles": corpus.ui_spec.controles,
        // Whether an applicant has one application at a time, per which
        // fields, and what the portal then says (`single_open`).
        "een_lopend": corpus.ui_spec.een_lopend,
        // Per form the text of the row that names what a record rests on
        // (`record_ground`).
        "grondslag": corpus.ui_spec.grondslag,
        // Per field the shape its value has (`format`), such as `iban`.
        "veldvorm": corpus.ui_spec.veldvorm,
        // Whether the application form shows what is known above its
        // questions (`known_first`), and per prefilled field the others the
        // applicant changes together with it (`edit_with`).
        "bekend_eerst": corpus.ui_spec.bekend_eerst,
        "samen_aanpassen": corpus.ui_spec.samen_aanpassen,
        // Which message to the citizen follows from which record, with the
        // house style of the authority ([`crate::berichten`]).
        "berichten": corpus.berichten,
        // The tables a screen shows beside a submission, with their columns
        // and where a row comes from ([`crate::ui_spec::Tabel`]).
        "tabellen": corpus.ui_spec.tabellen,
        // The tables among them that hold the executor's data (`edit`), by
        // name: the panel Gegevens shows those, no screen of a submission.
        "beheertabellen": corpus.ui_spec.gegevensbeheer.iter().map(|b| &b.tabel).collect::<Vec<_>>(),
        // Every element of the UI spec, its layers merged: who sees it, its
        // fields and its parts ([`crate::ui_spec::Overzicht`]).
        "elementen": corpus.ui_spec.elementen,
        // Per regelwerk where a screen links an article of it, and on which
        // surfaces (`law_links`, [`crate::ui_spec::Wetlink`]).
        "wetlinks": corpus.ui_spec.wetlinks,
        // The invulhulpen of the UI spec (`assist`): per screen the fields
        // the law asks and the outputs it gives ([`invulhulpen`]).
        "invulhulpen": invulhulpen(corpus, on)?,
        // Per value of a regelwerk a text of the UI spec names
        // (`{<regelwerk>#<article>#<name>}`), that value and its unit.
        "wetswaarden": wetswaarden(corpus, on),
        "eigen_velden": std::iter::once(&cell.eigen)
            .chain(&cell.andere)
            .flat_map(|c| c.grams())
            .map(|g| (g.id.clone(), json!(eigen_velden(service, g))))
            .collect::<Map<String, Value>>(),
    }))
}

/// The views the UI spec puts beside each decision of the case's cell
/// ([`crate::ui_spec::Weergave`]), with what the law in force on `on` says of
/// each source: per answer its output's type, unit and description and the
/// parameters its article takes, and per field the element asks the
/// parameter of an answer's article by that name. What the law does not hold
/// is no error that stops the page: the answer or field carries it as `fout`.
fn weergaven(service: &LawExecutionService, corpus: &Corpus, on: NaiveDate) -> Vec<Value> {
    corpus
        .ui_spec
        .weergaven
        .iter()
        .map(|w| {
            let antwoorden: Vec<Value> = w
                .antwoorden
                .iter()
                .map(|a| antwoord_vorm(service, a, on))
                .collect();
            let velden: Vec<Value> = w
                .gevraagd
                .iter()
                .map(|naam| gevraagd_veld(service, &w.antwoorden, naam, on))
                .collect();
            json!({ "naam": w.naam, "antwoorden": antwoorden, "velden": velden })
        })
        .collect()
}

/// The article of `bron` (`<regelwerk>#<article>#<output>`) in the law in
/// force on `on`, or why there is none.
pub(crate) fn bron_artikel<'s>(
    service: &'s LawExecutionService,
    bron: &str,
    on: NaiveDate,
) -> std::result::Result<&'s regelrecht_law_model::Article, String> {
    let mut delen = bron.splitn(3, '#');
    let (Some(law), Some(nummer)) = (delen.next(), delen.next()) else {
        return Err(format!("'{bron}' names no article"));
    };
    service
        .resolver()
        .get_law_for_date(law, Some(on))
        .ok_or_else(|| format!("'{law}' is not in force on {on}"))?
        .find_article_by_number(nummer)
        .ok_or_else(|| format!("'{law}' has no article {nummer} on {on}"))
}

/// An output as a page shows it: its type, unit and description.
fn uitvoer_vorm(output: &regelrecht_law_model::Output) -> Value {
    json!({
        "type": output.output_type,
        "eenheid": eenheid(output.output_type, output.type_spec.as_ref()),
        "beschrijving": output.description,
    })
}

/// One answer of a view as the page shows it: the source with its output's
/// type, unit and description and the parameters its article takes, or with
/// `fout` when the law holds no such output or the article takes no
/// parameter by the name of `besluit`.
fn antwoord_vorm(
    service: &LawExecutionService,
    a: &crate::ui_spec::Antwoord,
    on: NaiveDate,
) -> Value {
    let mut uit = json!({ "veld": a.veld, "bron": a.bron, "besluit": a.besluit });
    let naam = a.bron.rsplit('#').next().unwrap_or_default();
    let gevonden = bron_artikel(service, &a.bron, on).and_then(|art| {
        let output = art
            .get_outputs()
            .iter()
            .find(|o| o.name == naam)
            .ok_or_else(|| format!("{} has no output '{naam}'", a.bron))?;
        if !art.get_parameters().iter().any(|p| p.name == a.besluit) {
            return Err(format!("{} takes no parameter '{}'", a.bron, a.besluit));
        }
        Ok((art, output))
    });
    match gevonden {
        Ok((art, output)) => {
            if let (Value::Object(uit), Value::Object(vorm)) = (&mut uit, uitvoer_vorm(output)) {
                uit.extend(vorm);
            }
            uit["parameters"] = json!(
                art.get_parameters()
                    .iter()
                    .map(|p| &p.name)
                    .collect::<Vec<_>>()
            );
        }
        Err(e) => uit["fout"] = json!(e),
    }
    uit
}

/// A field a view asks, as a form field: the parameter `naam` of the first
/// article among `antwoorden` that takes one, or a field with `fout` when
/// none does. The authority may leave it empty; the article says what
/// follows.
fn gevraagd_veld(
    service: &LawExecutionService,
    antwoorden: &[crate::ui_spec::Antwoord],
    naam: &str,
    on: NaiveDate,
) -> Value {
    let gevonden = antwoorden.iter().find_map(|a| {
        let art = bron_artikel(service, &a.bron, on).ok()?;
        let p = art.get_parameters().iter().find(|p| p.name == naam)?;
        let (basis, _) = a.bron.rsplit_once('#')?;
        Some((p, basis))
    });
    match gevonden {
        Some((p, basis)) => json!({
            "naam": naam,
            "type": p.param_type,
            "mag_leeg": true,
            "basis": basis,
            "beschrijving": p.description,
        }),
        None => json!({
            "naam": naam,
            "fout": format!("no source of the view takes a parameter '{naam}'"),
        }),
    }
}

/// The findings a decision of `shape` may take of `wie` besides those its
/// form asks: every open term judged per case that nothing fills and `wie`
/// answers, on an article the decision reaches. Those are the deciding
/// article, the hooks that fire at its stages, each article one of them
/// reads an output of (`source.regulation`, in its own regelwerk without
/// one), and each article that fills a term of one of them (`implements`),
/// and so on. Each term once, by its name: a finding goes to every article
/// that leaves a term of that name to the authority. Whether a case reaches
/// a term only an execution says.
fn bereikbare_oordelen(
    service: &LawExecutionService,
    shape: &decision::DecisionShape,
    wie: &Authority,
    on: NaiveDate,
) -> Result<Vec<regelrecht_engine::DecisionTerm>> {
    let resolver = service.resolver();
    let dag = on.to_string();
    let mut todo: Vec<(String, String)> = shape
        .stages
        .iter()
        .flat_map(|stage| &stage.articles)
        .map(|a| (a.law_id.clone(), a.article_number.clone()))
        .collect();
    todo.push((shape.law_id.clone(), shape.article.clone()));
    let mut gezien: BTreeSet<(String, String)> = BTreeSet::new();
    let mut uit: Vec<regelrecht_engine::DecisionTerm> = Vec::new();
    while let Some((law_id, article)) = todo.pop() {
        if !gezien.insert((law_id.clone(), article.clone())) {
            continue;
        }
        let Some(artikel) = resolver
            .get_law_for_date(&law_id, Some(on))
            .and_then(|law| law.find_article_by_number(&article))
        else {
            continue;
        };
        for source in artikel
            .get_inputs()
            .iter()
            .filter_map(|i| i.source.as_ref())
        {
            let Some(output) = &source.output else {
                continue;
            };
            let van = source.regulation.as_deref().unwrap_or(&law_id);
            if let Some(a) = resolver.get_article_by_output(van, output, Some(on)) {
                todo.push((van.to_string(), a.number.clone()));
            }
        }
        for t in service.decision_terms(&law_id, &article, &dag, &Default::default())? {
            if t.law_id != law_id || t.article != article {
                todo.push((t.law_id, t.article));
                continue;
            }
            // The articles that fill the term, also one with no open term of
            // its own: it may read an article that has one.
            for (wet, nummer) in t.filled_by.iter().filter_map(|f| f.split_once('#')) {
                todo.push((wet.to_string(), nummer.to_string()));
            }
            if t.is_finding(wie) && !uit.iter().any(|u| u.id == t.id) {
                uit.push(t);
            }
        }
    }
    Ok(uit)
}

/// The findings the UI spec has the form of the decision `shape` ask on a
/// condition on the submission (`ask_when`, [`crate::ui_spec::UiSpec::vraag_als`]),
/// each with that condition: those the decision may take of `wie`
/// ([`bereikbare_oordelen`]), in the order of the UI spec's names. One the
/// decision does not reach is not asked on its form.
fn op_voorwaarde(
    corpus: &Corpus,
    service: &LawExecutionService,
    shape: &decision::DecisionShape,
    wie: &Authority,
    on: NaiveDate,
) -> Result<Vec<(regelrecht_engine::DecisionTerm, crate::ui_spec::Voorwaarde)>> {
    let vraag_als = &corpus.ui_spec.vraag_als;
    if vraag_als.is_empty() {
        return Ok(Vec::new());
    }
    let mut bereikbaar = bereikbare_oordelen(service, shape, wie, on)?;
    bereikbaar.retain(|t| vraag_als.contains_key(&t.id) && !shape.filled(&t.id));
    Ok(bereikbaar
        .into_iter()
        .filter_map(|t| {
            let als = vraag_als.get(&t.id)?.clone();
            Some((t, als))
        })
        .collect())
}

/// The findings the UI spec asks on a condition (`ask_when`) that the law in
/// force on `on` gives no ground for, each with why: a condition on a field
/// that no submission the case's cell decides on holds, a finding that no
/// decision on such a submission takes of that cell, or one the form of that
/// decision asks already. Loading a source refuses the case on one
/// ([`crate::bundel::uit_bron`]), since the screen would never ask it, or the
/// cell would refuse the decision with it.
///
/// # Errors
///
/// When the corpus does not load, or a decision of the case does not derive.
pub fn vragen_zonder_grond(corpus: &Corpus, cellen: &Cellen, on: NaiveDate) -> Result<Vec<String>> {
    let vraag_als = &corpus.ui_spec.vraag_als;
    if vraag_als.is_empty() {
        return Ok(Vec::new());
    }
    let service = corpus.service()?;
    let wie = cellen.eigen.authority();
    // Per submission the case's own cell decides on: its fields, and the
    // decision it asks for.
    let mut eigen = Vec::new();
    for i in &corpus.afleiding.indieningen {
        if i.cel != cellen.eigen.recording_actor() {
            continue;
        }
        let (law, article) = basis(&i.artikel)?;
        let vorm = shape::derive(service, law, article, on)?;
        let (law, article) = basis(&i.besluit)?;
        let besluit = decision::derive(service, law, article, on)?;
        let bereikbaar = bereikbare_oordelen(service, &besluit, wie, on)?;
        eigen.push((vorm, besluit, bereikbaar));
    }
    let mut uit = Vec::new();
    for (naam, als) in vraag_als {
        let met_veld: Vec<_> = eigen
            .iter()
            .filter(|(vorm, _, _)| vraagt(vorm, &als.field))
            .collect();
        let fout = if met_veld.is_empty() {
            format!(
                "no submission {} decides on holds a field '{}'",
                corpus.casus.cel, als.field
            )
        } else if met_veld
            .iter()
            .any(|(_, besluit, _)| eigen_oordelen(besluit, wie).any(|t| t.id == *naam))
        {
            "the form of the decision asks it already, as a finding of the deciding article".into()
        } else if !met_veld.iter().any(|(_, besluit, bereikbaar)| {
            bereikbaar.iter().any(|t| t.id == *naam) && !besluit.filled(naam)
        }) {
            format!(
                "no decision on a submission with '{}' takes it as a finding of {}",
                als.field, corpus.casus.cel
            )
        } else {
            continue;
        };
        uit.push(format!("'{naam}' (`ask_when`): {fout}"));
    }
    Ok(uit)
}

/// The form of the decision under `artikel` that the cell `cel` takes, on a
/// submission or `ex_officio`: what its authority finds, where each input
/// comes from (`invoer`) and its outputs.
///
/// The case's own cell is asked the findings of the deciding article
/// itself. One that a policy leaves to the authority where its cell is
/// silent, the form asks only when the preview shows the case reaches it
/// ([`voorvertonen`]). What the authority supplies, such as a parameter of
/// a hook on the decision, it gives in the same form: the cell splits the
/// two ([`decide`]). Another cell, which decides on a submission against a
/// decision of the case's cell, also finds what the articles its decision
/// reads ask of it ([`oordelen_van_een_andere_cel`]), and what the decisions of
/// the case's cell ask when it takes one in their place
/// ([`opnieuw_te_beoordelen`]).
#[allow(clippy::too_many_arguments)]
fn besluit_vorm(
    corpus: &Corpus,
    service: &LawExecutionService,
    cell: &Cellen,
    beantwoord: &[reading::Binding],
    artikel: &str,
    cel: &str,
    ex_officio: bool,
    on: NaiveDate,
) -> Result<Value> {
    let (law, article) = basis(artikel)?;
    let besluit = if ex_officio {
        decision::derive_ex_officio(service, law, article, on)?
    } else {
        decision::derive(service, law, article, on)?
    };
    let (beslisser, _) = cell.voor(cel)?;
    let wie = beslisser.authority();
    let mut bevindingen: Vec<Value> = if cel == cell.eigen.recording_actor() {
        let mut eigen: Vec<Value> = eigen_oordelen(&besluit, wie)
            .map(|t| veld(&decision::finding_field(t)))
            .collect();
        // Not one the policy fills, nor one by the name of a finding: the
        // cell refuses those as a value of the authority.
        // The poc announces the decision when it takes it, so the form asks
        // what the announcement asks of the authority too.
        let bekendmaking = besluit.announcement.iter().flat_map(|a| &a.inputs);
        eigen.extend(
            besluit
                .inputs
                .iter()
                .chain(bekendmaking)
                .filter(|i| {
                    i.source == Source::Supplied
                        && i.field.type_ != ParameterType::Decision
                        && !besluit.filled(&i.field.name)
                        && besluit.finding(&i.field.name, wie).is_none()
                })
                .map(|i| veld(&i.field)),
        );
        eigen
    } else {
        oordelen_van_een_andere_cel(service, &besluit, wie, on)?
    };
    if cel != cell.eigen.recording_actor() {
        for field in opnieuw_te_beoordelen(corpus, service, on)? {
            if !bevindingen.iter().any(|v| v["naam"] == field.name) {
                bevindingen.push(veld(&field));
            }
        }
    }
    // What the UI spec has the form ask on a condition on the submission
    // (`ask_when`): a finding the decision takes that the form does not ask
    // otherwise, such as a term with a default on an article the decision
    // reads. Only of the case's own cell: the engine refuses a finding no
    // article of the decision asks, and the form of another cell is asked
    // every finding its decision may read already.
    let op_voorwaarde: Vec<Value> = if cel == cell.eigen.recording_actor() {
        op_voorwaarde(corpus, service, &besluit, wie, on)?
            .into_iter()
            .filter(|(t, _)| !bevindingen.iter().any(|v| v["naam"] == t.id))
            .map(|(t, als)| {
                let mut v = veld(&decision::finding_field(&t));
                v["als"] = json!(als);
                v
            })
            .collect()
    } else {
        Vec::new()
    };
    let systeem_van_bevindingen: Map<String, Value> = if cel == cell.eigen.recording_actor() {
        let namen: Vec<String> = bevindingen
            .iter()
            .filter_map(|v| v["naam"].as_str().map(str::to_string))
            .collect();
        bevinding_door_het_systeem(&corpus.ui_spec, &namen, on)
            .into_iter()
            .map(|(naam, (soort, waarde))| (naam, json!({ "soort": soort, "waarde": waarde })))
            .collect()
    } else {
        Map::new()
    };
    let mut herkomst: Vec<Value> = besluit
        .inputs
        .iter()
        .map(|i| {
            json!({
                "naam": i.field.name,
                "bron": match i.source {
                    Source::Application => "aanvraag",
                    Source::Supplied => "bestuursorgaan",
                    Source::Cell => "cel",
                    Source::Stage => "fase",
                },
            })
        })
        .collect();
    for t in besluit
        .terms
        .iter()
        .filter(|t| t.law_id == besluit.law_id && t.article == besluit.article)
    {
        let bron = if beantwoord.iter().any(|b| b.term.open_term == t.id) {
            "kroniek van de cel"
        } else if !t.filled_by.is_empty() {
            "beleid"
        } else if t.is_finding(wie) {
            "bestuursorgaan"
        } else {
            continue;
        };
        herkomst.push(json!({ "naam": t.id, "bron": bron }));
    }
    Ok(json!({
        "soort": besluit.kind,
        "basis": besluit.basis(),
        "cel": cel,
        "ambtshalve": ex_officio,
        "bevindingen": bevindingen,
        // The findings the form asks only while a field of the submission
        // holds a value (`als`: `field`, `equals`), each as a field of the
        // form. The preview and the decision take them as any finding.
        "op_voorwaarde": op_voorwaarde,
        "invoer": herkomst,
        "uitvoer": besluit.outputs,
        "uitleg": uitleg(service, artikel, on),
        // The findings the UI spec has the system fill, with the kind of
        // fill and the value it would record on `on`: the form does not ask
        // them ([`besluit_systeemvelden`]).
        "systeem": systeem_van_bevindingen,
        // The findings the UI spec hides: filled by the system, or left
        // empty, and not shown to the decider.
        "verborgen": bevindingen
            .iter()
            .filter_map(|v| v["naam"].as_str())
            .filter(|n| corpus.ui_spec.verborgen.contains(*n))
            .collect::<Vec<_>>(),
    }))
}

/// Per output of the article `artikel` (`<regelwerk>#<article>`) in force on
/// `on`, what the law says of it: its description (`beschrijving`), what a
/// letter says of an outcome in its grounds (Awb 3:46), and its type and
/// unit, so a letter writes an amount in eurocent as an amount. An article
/// not in force gives nothing.
fn uitleg(service: &LawExecutionService, artikel: &str, on: NaiveDate) -> Map<String, Value> {
    bron_artikel(service, artikel, on)
        .map(|art| {
            art.get_outputs()
                .iter()
                .map(|o| {
                    let beschrijving = o
                        .description
                        .as_deref()
                        .map(str::trim)
                        .filter(|d| !d.is_empty());
                    (
                        o.name.clone(),
                        json!({
                            "beschrijving": beschrijving,
                            "type": o.output_type,
                            "eenheid": eenheid(o.output_type, o.type_spec.as_ref()),
                        }),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the poc reads from the UI spec a case of this crate keeps in its own
/// directory, `<casus_dir>/<id>/ui_spec.yaml`, in the form of a source's
/// ([`crate::ui_spec`]). Empty without one.
///
/// # Errors
///
/// A UI spec that does not read. Unlike a source's, it is part of this
/// crate, so it stops the cases of this crate from loading rather than
/// leaving the form empty, as a broken regelwerk of the crate does.
fn eigen_ui_spec(files: &dyn Files, casus_dir: &Path, id: &str) -> Result<crate::ui_spec::UiSpec> {
    let pad = casus_dir.join(id).join(crate::bundel::UI_SPEC);
    if !files.is_file(&pad) {
        return Ok(crate::ui_spec::UiSpec::default());
    }
    let fout =
        |e: &dyn std::fmt::Display| Error::Setup(format!("case '{id}', {}: {e}", pad.display()));
    let tekst = files.read(&pad).map_err(|e| fout(&e))?;
    crate::ui_spec::lees(&tekst).map_err(|e| fout(&e))
}

/// Per field of the application `aanvraag` that the UI spec `spec` has the
/// system fill ([`crate::ui_spec::Systeemvulling`]), what fills it on `on`:
/// `{"bron": <source>}` for a source the cell computes as it prefills
/// ([`voorinvullen`]), with `parameters` when the source takes what the
/// system knows of the submission; `{"waarde": <value>}` for a value the
/// system knows itself, such as the day it submits on or the article whose
/// decision the application asks for (`requests`; `null` when the law names
/// none); `{"soort": "inloggen"}` for the login, which fills the field with
/// the claim of its name, and with `"inlog": <claim>` another claim. Each
/// carries `soort`, the kind of fill, so a screen can say where the value
/// comes from: `inloggen`, `waarde`, `datum`, `gevraagd_besluit`,
/// `inlogmiddel` or `bron`. The means of login is known only to a system
/// with a login of its own: here its `waarde` is `null`.
/// The login field (`inlogveld`) is never among them: the login fills it,
/// whatever the UI spec says ([`inloggen`]).
fn door_het_systeem(
    spec: &crate::ui_spec::UiSpec,
    aanvraag: &shape::Shape,
    inlogveld: Option<&str>,
    on: NaiveDate,
) -> Value {
    use crate::ui_spec::{Indieningsgegeven, Systeemvulling};
    let uit: Map<String, Value> = spec
        .systeem
        .iter()
        .filter(|(veld, _)| vraagt(aanvraag, veld) && Some(veld.as_str()) != inlogveld)
        .map(|(veld, vulling)| {
            let hoe = match vulling {
                Systeemvulling::Inloggen => json!({ "soort": "inloggen" }),
                Systeemvulling::Inlogclaim(claim) => {
                    json!({ "soort": "inloggen", "inlog": claim })
                }
                Systeemvulling::Bron { bron, parameters } if parameters.is_empty() => {
                    json!({ "soort": "bron", "bron": bron })
                }
                Systeemvulling::Bron { bron, parameters } => json!({
                    "soort": "bron",
                    "bron": bron,
                    "parameters": parameters
                        .iter()
                        .map(|(p, g)| (p.clone(), json!(g.naam())))
                        .collect::<Map<String, Value>>(),
                }),
                Systeemvulling::Waarde(waarde) => json!({ "soort": "waarde", "waarde": waarde }),
                Systeemvulling::Indiening(Indieningsgegeven::Datum) => {
                    json!({ "soort": "datum", "waarde": on.to_string() })
                }
                Systeemvulling::Indiening(Indieningsgegeven::GevraagdBesluit) => {
                    json!({ "soort": "gevraagd_besluit", "waarde": aanvraag.requests })
                }
                Systeemvulling::Indiening(Indieningsgegeven::Inlogmiddel) => {
                    json!({ "soort": "inlogmiddel", "waarde": null })
                }
                Systeemvulling::Indiening(Indieningsgegeven::Verwezen) => {
                    json!({ "soort": "verwezen", "waarde": null })
                }
            };
            (veld.clone(), hoe)
        })
        .collect();
    Value::Object(uit)
}

/// What a system with a login of its own knows of whoever submits an
/// application, apart from what they fill in: the claims of the login, by
/// name (the login field among them, under its own name), and the means
/// they logged in with, such as `DigiD`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Indiener {
    pub inlog: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inlogmiddel: Option<String>,
}

/// What the system fills in a submission under `artikel` (the case's own
/// application, or another, such as one for a duplicate) on `on`, for the
/// applicant `indiener`, as the UI spec says ([`crate::ui_spec::Systeemvulling`]):
/// per field the UI spec has the system fill and the application asks, its
/// value. A claim the login does not give leaves its field out. A source
/// runs on what the application holds (`velden`), the values the system
/// fills other than from a source, and what its `parameters` take of the
/// submission; it gives its output, as a prefill does ([`voorinvullen`]),
/// `null` when the source gives none. One source does not read another's
/// outcome, so the order of the fields does not matter.
///
/// A field here is the system's: a caller that takes an application from
/// someone refuses one that names such a field itself. `op` is the record
/// the submission refers to, if any (`submission: referred_record`).
///
/// # Errors
///
/// Refused when `artikel` establishes no submission on `on`,
/// or the cell refuses to run a source ([`Cell::consult`]): the application
/// would be recorded without what the system was to fill.
pub fn systeemvelden(
    corpus: &Corpus,
    cellen: &Cellen,
    artikel: &str,
    op: Option<&str>,
    indiener: &Indiener,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    systeemvelden_behalve(corpus, cellen, artikel, op, indiener, velden, &[], on)
}

/// [`systeemvelden`], but for the fields in `overgetypt`: those `velden` holds
/// as someone gave them in the system's place, such as what an employee
/// typed over from an application on paper (`typed` of `paper_intake`). The
/// system fills none of them, and a source reads them as given. Which fields
/// may be given so is the caller's to check.
///
/// # Errors
///
/// As [`systeemvelden`].
#[allow(clippy::too_many_arguments)]
pub fn systeemvelden_behalve(
    corpus: &Corpus,
    cellen: &Cellen,
    artikel: &str,
    op: Option<&str>,
    indiener: &Indiener,
    velden: &Map<String, Value>,
    overgetypt: &[String],
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    use crate::ui_spec::{Indieningsgegeven, Systeemvulling};
    let service = corpus.service()?;
    let (law, article) = basis(artikel)?;
    let aanvraag = shape::derive(service, law, article, on)?;
    let gegeven = |g: Indieningsgegeven| match g {
        Indieningsgegeven::Datum => json!(on.to_string()),
        Indieningsgegeven::GevraagdBesluit => json!(aanvraag.requests),
        Indieningsgegeven::Inlogmiddel => json!(indiener.inlogmiddel),
        Indieningsgegeven::Verwezen => json!(op),
    };
    let gevuld: Vec<(&String, &Systeemvulling)> = corpus
        .ui_spec
        .systeem
        .iter()
        .filter(|(veld, _)| vraagt(&aanvraag, veld) && !overgetypt.contains(veld))
        .collect();
    let mut uit = Map::new();
    for (veld, vulling) in &gevuld {
        let waarde = match vulling {
            Systeemvulling::Inloggen => indiener.inlog.get(veld.as_str()).cloned(),
            Systeemvulling::Inlogclaim(claim) => indiener.inlog.get(claim).cloned(),
            Systeemvulling::Waarde(waarde) => Some(waarde.clone()),
            Systeemvulling::Indiening(g) => Some(gegeven(*g)),
            Systeemvulling::Bron { .. } => continue,
        };
        if let Some(waarde) = waarde {
            uit.insert((*veld).clone(), waarde);
        }
    }
    // A source reads the application as the system fills it, the outcomes
    // of the other sources included: a source that needs the outcome of
    // another, such as an amount over a designation the system filled from
    // a register, runs once that one has run. Each round runs the sources
    // that can run; a round in which none can leaves the first one's reason.
    // A field the applicant leaves empty and the law lets be absent reaches
    // the sources as `null`, as the cell records it ([`met_lege_velden`]).
    // The login field is in `uit` by now when the login filled it, and the
    // other system fields go over the empty ones.
    let sfeer = cellen.sfeer();
    let mut basis = met_lege_velden(service, artikel, None, velden, on)?;
    basis.extend(uit.clone());
    let mut open: Vec<_> = gevuld
        .iter()
        .filter_map(|(veld, vulling)| match vulling {
            Systeemvulling::Bron { bron, parameters } => Some((*veld, bron, parameters)),
            _ => None,
        })
        .collect();
    while !open.is_empty() {
        let mut nog = Vec::new();
        let mut eerste_fout = None;
        for (veld, bron, parameters) in open.iter().copied() {
            let mut invoer = basis.clone();
            for (parameter, g) in parameters {
                invoer.insert(parameter.clone(), gegeven(*g));
            }
            match cellen.eigen.consult(service, &sfeer, bron, &invoer, on) {
                Ok(result) => {
                    let gevonden = uit_bron(&result, bron)?;
                    // A source that cannot say on this submission, such as
                    // one that reads a field another kind of submission
                    // lacks, leaves the field empty, as a prefill does: an
                    // unknown value is no value to record.
                    let waarde = match &gevonden["waarde"] {
                        Value::Object(o) if o.contains_key("__unknown") => Value::Null,
                        w => w.clone(),
                    };
                    uit.insert(veld.clone(), waarde.clone());
                    basis.insert(veld.clone(), waarde);
                }
                Err(e) => {
                    eerste_fout.get_or_insert_with(|| {
                        Error::Refused(format!("the system cannot fill '{veld}' from {bron}: {e}"))
                    });
                    nog.push((veld, bron, parameters));
                }
            }
        }
        if nog.len() == open.len() {
            return Err(eerste_fout.unwrap_or_else(|| {
                Error::Refused("the system cannot fill the application".into())
            }));
        }
        open = nog;
    }
    Ok(uit)
}

/// What each check of the UI spec gives on the submission under `artikel`
/// as the form holds it now (`check`, [`crate::ui_spec::Controle`]): per
/// field the form asks that a rule checks, the output of that rule on
/// `velden` (what the applicant filled and what the system fills), as a
/// prefill computes it ([`voorinvullen`]). A field the form leaves empty and
/// the law lets be absent reaches the rule as `null`. A rule that cannot say
/// yet, such as one that reads a field still empty, gives `null`; one the
/// cell refuses gives `null` with the reason (`fout`). Nothing is recorded,
/// and nothing here stops a submission: a check only says something.
///
/// # Errors
///
/// Refused when `artikel` establishes no submission on `on`, or the corpus
/// does not load or a value the rule gave cannot be stored.
pub fn controles(
    corpus: &Corpus,
    cellen: &Cellen,
    artikel: &str,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    let spec = &corpus.ui_spec;
    if spec.controles.is_empty() {
        return Ok(Map::new());
    }
    let service = corpus.service()?;
    let (law, article) = basis(artikel)?;
    let aanvraag = shape::derive(service, law, article, on)?;
    let invoer = met_lege_velden(service, artikel, None, velden, on)?;
    let sfeer = cellen.sfeer();
    let mut uit = Map::new();
    for (veld, c) in spec.controles.iter().filter(|(v, _)| vraagt(&aanvraag, v)) {
        let gevonden = match cellen.eigen.consult(service, &sfeer, &c.from, &invoer, on) {
            Ok(result) => {
                let waarde = match uit_bron(&result, &c.from)?["waarde"].take() {
                    Value::Object(o) if o.contains_key("__unknown") => Value::Null,
                    w => w,
                };
                json!({ "bron": c.from, "waarde": waarde })
            }
            Err(e) => json!({ "bron": c.from, "waarde": null, "fout": e.to_string() }),
        };
        uit.insert(veld.clone(), gevonden);
    }
    Ok(uit)
}

/// What the UI spec of `corpus` asks that its law in force on the play date
/// gives no ground for, by every check above and those of
/// [`crate::aanvraagregels`]: a lookup the executor may not read, a table,
/// check, condition, period or field form without its field. Empty when the
/// UI spec holds up.
///
/// # Errors
///
/// When the corpus or the case's cell does not load.
pub fn ui_spec_zonder_grond(corpus: &Corpus) -> Result<Vec<String>> {
    let on = corpus.casus.speeldatum;
    let mut uit = opzoekingen_zonder_veld(corpus, on)?;
    uit.extend(tabellen_zonder_lijst(corpus, on)?);
    uit.extend(controles_zonder_regel(corpus, on)?);
    uit.extend(vragen_zonder_grond(corpus, &corpus.cell()?, on)?);
    uit.extend(crate::aanvraagregels::perioden_zonder_veld(corpus, on)?);
    uit.extend(crate::aanvraagregels::vormen_zonder_tekstveld(corpus, on)?);
    uit.extend(invulhulpen_zonder_grond(corpus, on)?);
    uit.extend(wetswaarden_zonder_grond(corpus, on)?);
    Ok(uit)
}

/// The checks of the UI spec (`check`) whose rule the law in force on `on` does
/// not hold, each with why: an article that is not there, or one without that
/// output. Loading a source refuses the case on one
/// ([`crate::bundel::uit_bron`]), since the form would never show its messages.
///
/// # Errors
///
/// When the corpus does not load.
pub fn controles_zonder_regel(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    let service = corpus.service()?;
    Ok(corpus
        .ui_spec
        .controles
        .iter()
        .filter_map(|(veld, c)| {
            let naam = c.from.rsplit('#').next().unwrap_or_default();
            let fout = match bron_artikel(service, &c.from, on) {
                Ok(art) if art.get_outputs().iter().any(|o| o.name == naam) => return None,
                Ok(_) => format!("{} has no output '{naam}'", c.from),
                Err(e) => e,
            };
            Some(format!("the check of '{veld}': {fout}"))
        })
        .collect())
}

/// The tables of the UI spec that make a row per item of a list (`each`,
/// [`crate::ui_spec::Tabel::elk`]) on a field that is no list of their fact in
/// the law in force on `on`, each with why: a fact its article does not
/// require, a field the fact does not hold, or one that is no list. Loading a
/// source refuses the case on one ([`crate::bundel::uit_bron`]), since the
/// table would show no item.
///
/// # Errors
///
/// When the corpus does not load.
pub fn tabellen_zonder_lijst(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    let service = corpus.service()?;
    Ok(corpus
        .ui_spec
        .tabellen
        .iter()
        .filter_map(|t| {
            let (elk, feit) = (t.elk.as_deref()?, t.feit.as_deref()?);
            let naam = feit.rsplit('#').next().unwrap_or_default();
            let fout = match bron_artikel(service, feit, on) {
                Err(e) => e,
                Ok(art) => match art.required_fact(naam) {
                    None => format!("{feit} is no fact its article requires"),
                    Some(r) if !r.parameters.iter().flatten().any(|p| p == elk) => {
                        format!("{feit} holds no field '{elk}'")
                    }
                    Some(_) => match art.get_parameters().iter().find(|p| p.name == elk) {
                        Some(p) if p.param_type == ParameterType::Array => return None,
                        _ => format!("'{elk}' of {feit} is no list"),
                    },
                },
            };
            Some(format!("the table '{}' (`each: {elk}`): {fout}", t.naam))
        })
        .collect())
}

/// The lookups of the UI spec (`lookup` on a column of a table, `derived` under
/// `edit`; [`crate::ui_spec::TableLookup`]) that can find nothing in the law in
/// force on `on`, or that the executor has no ground to read, each with why: a
/// fact no article requires, a fact the executor does not decide under the
/// article that requires it (whoever has a ground to need data has a right to
/// it, and a lookup reads every cell's chronicle), an `each` that is no list of
/// it, a field of `match` or a `value` that is no field of the fact (nor, with
/// `each`, a column of its list), or a field of `match` the row does not hold.
/// Loading a source refuses the case on one ([`crate::bundel::uit_bron`]),
/// since the column would stay empty and a derived field would refuse every
/// row.
///
/// A list that declares no columns is not checked on the keys of its items,
/// and neither is a row of a fact no article requires.
///
/// # Errors
///
/// When the corpus does not load.
pub fn opzoekingen_zonder_veld(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    use crate::ui_spec::TableLookup;
    use std::collections::BTreeSet;

    let service = corpus.service()?;
    let cellen = corpus.cell()?;
    let uitvoerder = cellen.eigen.authority();
    let velden = |feit: &str| shape::fact_fields(service, feit, on, None);
    // The names of the fields of a fact, and of the columns of its list
    // `elk`; no columns when the list declares none.
    let namen = |velden: &[shape::Field], elk: Option<&str>| {
        let eigen: BTreeSet<String> = velden.iter().map(|f| f.name.clone()).collect();
        let lijst = elk.map(|elk| {
            velden
                .iter()
                .find(|f| f.name == elk && f.type_ == ParameterType::Array)
                .map(|f| {
                    f.columns
                        .as_ref()
                        .map(|k| k.iter().map(|k| k.name.clone()).collect::<BTreeSet<_>>())
                })
        });
        (eigen, lijst)
    };
    let fout = |lookup: &TableLookup, rij: Option<&BTreeSet<String>>| -> Option<String> {
        let feit = &lookup.fact;
        let (eigen, lijst) = match velden(feit) {
            Ok(v) => namen(&v, lookup.each.as_deref()),
            Err(e) => return Some(e.to_string()),
        };
        match shape::required_by_article_of(service, feit, on, uitvoerder) {
            Ok(true) => {}
            Ok(false) => {
                return Some(format!(
                    "{feit} is required by an article the executor does not decide under, \
                     so it has no ground to read it"
                ));
            }
            Err(e) => return Some(e.to_string()),
        }
        // `None`: no `each`; `Some(None)`: a list that declares no columns.
        let kolommen = match lijst {
            None => None,
            Some(None) => {
                let each = lookup.each.as_deref().unwrap_or_default();
                return Some(format!("'{each}' (`each`) is no list of {feit}"));
            }
            Some(Some(kolommen)) => Some(kolommen),
        };
        let onbekend = |veld: &String| match &kolommen {
            _ if eigen.contains(veld) => false,
            None => true,
            Some(None) => false,
            Some(Some(k)) => !k.contains(veld),
        };
        if let Some(veld) = lookup.on.keys().find(|k| onbekend(k)) {
            return Some(format!("'{veld}' (`match`) is no field of {feit}"));
        }
        if onbekend(&lookup.value) {
            return Some(format!(
                "'{}' (`value`) is no field of {feit}",
                lookup.value
            ));
        }
        let rij = rij?;
        lookup
            .on
            .values()
            .find(|v| !rij.contains(*v))
            .map(|v| format!("the row holds no field '{v}' (`match`)"))
    };
    let mut fouten = Vec::new();
    for t in &corpus.ui_spec.tabellen {
        let Some(feit) = t.feit.as_deref() else {
            continue;
        };
        if !t
            .kolommen
            .iter()
            .any(|k| k.lookup.is_some() || k.link.to().is_some())
        {
            continue;
        }
        // What a row holds: the fields of its fact, and with `each` the
        // columns of an item; unknown when the law does not say.
        let rij = velden(feit).ok().and_then(|v| {
            let (mut eigen, lijst) = namen(&v, t.elk.as_deref());
            match lijst {
                None => Some(eigen),
                Some(Some(Some(kolommen))) => {
                    eigen.extend(kolommen);
                    Some(eigen)
                }
                Some(_) => None,
            }
        });
        for k in &t.kolommen {
            // A column that links to a field of the row (`link.url`): that
            // field, and the one that says what it leads to, are fields of
            // the row.
            if let (Some(to), Some(rij)) = (k.link.to(), rij.as_ref()) {
                let velden = [("url", Some(&to.url)), ("title", to.title.as_ref())];
                for (sleutel, veld) in velden {
                    if let Some(veld) = veld.filter(|v| !rij.contains(*v)) {
                        fouten.push(format!(
                            "the column '{}' of the table '{}' (`link.{sleutel}`): the row \
                             holds no field '{veld}'",
                            k.name, t.naam
                        ));
                    }
                }
            }
            if let Some(waarom) = k.lookup.as_ref().and_then(|l| fout(l, rij.as_ref())) {
                fouten.push(format!(
                    "the column '{}' of the table '{}' (`lookup`): {waarom}",
                    k.name, t.naam
                ));
            }
        }
    }
    for b in &corpus.ui_spec.gegevensbeheer {
        let rij = velden(&b.feit).ok().map(|v| namen(&v, None).0);
        for (veld, lookup) in &b.afgeleid {
            if let Some(waarom) = fout(lookup, rij.as_ref()) {
                fouten.push(format!(
                    "the derived field '{veld}' of '{}' (`derived`): {waarom}",
                    b.tabel
                ));
            }
        }
    }
    Ok(fouten)
}

/// The field of the submission `vorm` that holds the last day to make it
/// in time: the date the article that reads the date of the act declares
/// beside it, as Awb 6:9 reads the receipt of an objection
/// (`datum_ontvangst`, `act_date`) against the end of the period. Below
/// schema v0.10.0 that article names the moment instead
/// (`produces.moment`). From schema v0.10.0 that article reads the end of
/// the period from the decision the submission refers to instead
/// (`$act.refers_to.termijn_einddatum`, RFC-062), and the name it reads is
/// the field. A decision or its announcement gives that field as an
/// output, so a screen reads the deadline of a decision from it. `None`
/// when no article reads such a date, or not exactly one such date.
pub(crate) fn termijnveld(vorm: &shape::Shape) -> Option<&str> {
    let lezers: Vec<&str> = match vorm.moment.as_ref() {
        Some(moment) => vec![moment.declared_by.as_str()],
        None => vorm.dated_by.iter().map(String::as_str).collect(),
    };
    let moment = vorm.moment.as_ref().and_then(|m| m.parameter.as_ref());
    let velden: BTreeSet<&str> = vorm
        .fields
        .iter()
        .filter(|f| {
            f.type_ == ParameterType::Date
                && f.declared_by.iter().any(|d| lezers.contains(&d.as_str()))
                && Some(&f.name) != moment
        })
        .map(|f| f.name.as_str())
        // The shape does not know the type of a name read as
        // `$act.refers_to.<name>`, so every such name counts beside the date
        // fields above: the deadline is found only when the two together
        // come to one name, and an article that also reads another value of
        // the referred record gives `None`.
        .chain(
            vorm.referred_read
                .iter()
                .filter(|(door, _)| lezers.contains(&door.as_str()))
                .map(|(_, naam)| naam.as_str()),
        )
        .collect();
    let mut velden = velden.into_iter();
    match (velden.next(), velden.next()) {
        (Some(veld), None) => Some(veld),
        _ => None,
    }
}

/// Per submission of the case on `on`, by its article, the field that holds
/// the last day to make it in time ([`termijnveld`]), for those whose law
/// names one. A decision gives that field as an output, so it says until
/// when a submission against it can be made. An article not in force on
/// `on` names none.
///
/// # Errors
///
/// When the corpus does not load.
pub fn termijnvelden(corpus: &Corpus, on: NaiveDate) -> Result<BTreeMap<String, String>> {
    let service = corpus.service()?;
    let mut velden = BTreeMap::new();
    for i in &corpus.afleiding.indieningen {
        let Ok((law, article)) = basis(&i.artikel) else {
            continue;
        };
        let Ok(vorm) = shape::derive(service, law, article, on) else {
            continue;
        };
        if let Some(veld) = termijnveld(&vorm) {
            velden.insert(i.artikel.clone(), veld.to_string());
        }
    }
    Ok(velden)
}

/// Whether the application form of `aanvraag` asks the field `naam`: a
/// field of the application, and not a decision it refers to.
fn vraagt(aanvraag: &shape::Shape, naam: &str) -> bool {
    aanvraag
        .fields
        .iter()
        .any(|f| f.name == naam && f.type_ != ParameterType::Decision)
}

/// Who the applicant can log in as on `on`, where the case has a login
/// ([`crate::casus::Inloggen`]): the field of the application the login
/// fills, the fields of the fact that hold the key and the name, and per key
/// the latest record of the login fact in a cell of the case, as that cell
/// knows it on `on`: the key as text, the name it shows, the cell, the day it
/// was recorded and what it holds. In the order they were recorded. A record
/// without the key offers nothing. `null` without a login.
fn inloggen(
    corpus: &Corpus,
    cellen: &Cellen,
    service: &LawExecutionService,
    aanvraag: &shape::Shape,
    on: NaiveDate,
) -> Result<Value> {
    let Some(login) = &corpus.casus.inloggen else {
        return Ok(Value::Null);
    };
    if !vraagt(aanvraag, &login.veld) {
        return Err(Error::Refused(format!(
            "the case logs in on '{}', which is no field of the application",
            login.veld
        )));
    }
    let velden = shape::fact_fields(service, &login.feit, on, None)?;
    for naam in std::iter::once(&login.sleutel).chain(&login.naam) {
        if !velden.iter().any(|f| &f.name == naam) {
            return Err(Error::Refused(format!(
                "the login fact {} holds no '{naam}'",
                login.feit
            )));
        }
    }
    // With a login step, the form reads who is logged in from the session
    // the browser keeps; the chronicle offers no choice.
    if login.inlogstap.is_some() {
        return Ok(json!({
            "veld": login.veld,
            "feit": login.feit,
            "sleutel": login.sleutel,
            "inlogstap": crate::inlogstap::aanbod(corpus, cellen, on)?,
        }));
    }
    let (basis, feit) = shape::split_fact(&login.feit)?;
    let mut vastleggingen: Vec<(&Cell, &Gram, String)> = std::iter::once(&cellen.eigen)
        .chain(&cellen.andere)
        .flat_map(|cel| cel.grams().iter().map(move |g| (cel, g)))
        .filter(|(_, g)| {
            g.is_fact()
                && g.basis == basis
                && g.fact.as_deref() == Some(feit)
                && g.recorded_on <= on
        })
        .filter_map(|(cel, g)| {
            let sleutel = match g.fields.get(&login.sleutel)? {
                Value::Null => return None,
                Value::String(s) => s.clone(),
                ander => ander.to_string(),
            };
            Some((cel, g, sleutel))
        })
        .collect();
    // The latest record per key: a key that logs in again shows what was
    // recorded then.
    vastleggingen.sort_by_key(|(_, g, _)| g.recorded_on);
    let mut laatste: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, (_, _, sleutel)) in vastleggingen.iter().enumerate() {
        laatste.insert(sleutel, i);
    }
    let mut gekozen: Vec<usize> = laatste.into_values().collect();
    gekozen.sort_unstable();
    let keuzes: Vec<Value> = gekozen
        .into_iter()
        .map(|i| {
            let (cel, g, sleutel) = &vastleggingen[i];
            json!({
                "waarde": sleutel,
                "naam": login.naam.as_ref().and_then(|n| g.fields.get(n)),
                "cel": cel.recording_actor(),
                "vastgelegd_op": g.recorded_on,
                "velden": g.fields,
            })
        })
        .collect();
    Ok(json!({
        "veld": login.veld,
        "feit": login.feit,
        "sleutel": login.sleutel,
        "naam": login.naam,
        "keuzes": keuzes,
    }))
}

/// What another cell judges when it takes a decision in the place of one
/// of the case's cell (Awb 8:72 lid 3 onder b, for the court): its decision
/// calls the decisions of the case's cell anew, the decision on a
/// submission against a decision as much as the decision on an
/// application. Their findings are then that cell's, since its decision
/// takes the place of theirs, also those a policy leaves to the authority
/// where its cell is silent: the other cell has no such chronicle, so there
/// the policy's cell is silent, and it supplements the facts itself (8:69
/// lid 3). So every term that takes a finding counts, whoever answers it in
/// the decision itself. Those are the decisions of every submission the
/// case's cell decides on.
fn opnieuw_te_beoordelen(
    corpus: &Corpus,
    service: &LawExecutionService,
    on: NaiveDate,
) -> Result<Vec<shape::Field>> {
    let mut uit: Vec<shape::Field> = Vec::new();
    let mut gezien: Vec<&str> = Vec::new();
    // The later submissions first, as the decision on them calls the
    // earlier ones anew.
    for i in corpus.afleiding.indieningen.iter().rev() {
        if i.cel != corpus.casus.cel || gezien.contains(&i.besluit.as_str()) {
            continue;
        }
        gezien.push(&i.besluit);
        let (law, article) = basis(&i.besluit)?;
        let shape = decision::derive(service, law, article, on)?;
        for t in shape.terms.iter().filter(|t| t.asks_finding()) {
            if !uit.iter().any(|f| f.name == t.id) {
                uit.push(decision::finding_field(t));
            }
        }
    }
    Ok(uit)
}

/// What the court, `wie`, judges per case for the decision `shape`: the
/// findings of the deciding article, and those of each article it reads an
/// output of (`source.regulation`) that take a finding of the court, as the
/// engine says ([`LawExecutionService::decision_terms`]). Those the deciding
/// article asks only when it reads that article: 8:70 reads 8:72 for a
/// well-founded appeal. Each has its article as `basis`.
fn oordelen_van_een_andere_cel(
    service: &LawExecutionService,
    shape: &decision::DecisionShape,
    wie: &Authority,
    on: NaiveDate,
) -> Result<Vec<Value>> {
    let mut uit: Vec<Value> = eigen_oordelen(shape, wie)
        .map(|t| veld(&decision::finding_field(t)))
        .collect();
    let resolver = service.resolver();
    let Some(deciding) = resolver
        .get_law_for_date(&shape.law_id, Some(on))
        .and_then(|law| law.find_article_by_number(&shape.article))
    else {
        return Ok(uit);
    };
    let mut gelezen: Vec<(String, String)> = Vec::new();
    for source in deciding
        .get_inputs()
        .iter()
        .filter_map(|i| i.source.as_ref())
    {
        let (Some(law_id), Some(output)) = (&source.regulation, &source.output) else {
            continue;
        };
        if let Some(a) = resolver.get_article_by_output(law_id, output, Some(on)) {
            let waar = (law_id.clone(), a.number.clone());
            if !gelezen.contains(&waar) {
                gelezen.push(waar);
            }
        }
    }
    let dag = on.to_string();
    for (law_id, article) in gelezen {
        for t in service
            .decision_terms(&law_id, &article, &dag, &Default::default())?
            .iter()
            .filter(|t| t.law_id == law_id && t.article == article && t.is_finding(wie))
        {
            uit.push(veld(&decision::finding_field(t)));
        }
    }
    Ok(uit)
}

/// What the cell `uitvoerder` records by hand and awaits ([`eigen_handelingen`]),
/// and what each other cell records ([`handelingen`]). When `uitvoerder` is
/// not the case's cell, its block moves from the others, with what it
/// awaits; the case's own cell then gets none, as its work is done
/// elsewhere.
fn per_cel(
    service: &LawExecutionService,
    corpus: &Corpus,
    cellen: &Cellen,
    uitvoerder: &str,
    on: NaiveDate,
) -> Result<(Value, Vec<Value>)> {
    let mut andere = handelingen(service, corpus, cellen, Some(uitvoerder), on)?;
    if uitvoerder == cellen.eigen.recording_actor() {
        return Ok((eigen_handelingen(service, corpus, cellen, on)?, andere));
    }
    let at = andere
        .iter()
        .position(|c| c["cel"] == uitvoerder)
        .ok_or_else(|| Error::Refused(format!("'{uitvoerder}' is no cell of this case")))?;
    let mut eigen = andere.remove(at);
    eigen["waiting_for"] = json!(crate::open_work::waiting_for(service, cellen, uitvoerder)?);
    Ok((eigen, andere))
}

/// What each other cell of the sphere records by hand (RFC-051 §2): the facts
/// whose executograms its reductions read (`source.facts` up to schema
/// v0.8.17, an aggregate's `per` and steps since) and the facts of
/// the regelwerken of the case that name it as who establishes them
/// (`competent_authority`), each with the fields the article that requires
/// it lists. For the parking card: the GGD records its advice (the
/// municipality's fictitious policy, art. 5). With `uitvoerder`, the cells
/// come with their `open_work`: every cell when all cells run here, and only
/// the executor when a cell runs elsewhere. Without `uitvoerder`, no cell
/// does.
fn handelingen(
    service: &LawExecutionService,
    corpus: &Corpus,
    cellen: &Cellen,
    uitvoerder: Option<&str>,
    on: NaiveDate,
) -> Result<Vec<Value>> {
    let mut uit = Vec::new();
    for (cell, andere) in cellen.andere.iter().zip(&corpus.casus.andere_cellen) {
        let mut feiten = gelezen_feiten(service, cell, on);
        for f in benoemde_feiten(service, corpus, cell, on)? {
            if !feiten.contains(&f) {
                feiten.push(f);
            }
        }
        feiten.retain(|f| !required_by_hook(service, f, on));
        let mut forms = json!({
            "cel": cell.recording_actor(),
            "cel_naam": andere.cel_naam,
            "handelingen": met_velden(service, &corpus.ui_spec, feiten, on)?,
        });
        // Open work is what the other cells require of a cell, and a cell
        // that runs elsewhere answers only the cell of the server that asks
        // (`SphereCell::required_of`). With cells elsewhere, this server
        // therefore computes the open work of its executor alone: that of a
        // cell elsewhere is for that cell's own server, and another cell
        // here cannot ask a cell elsewhere. Without cells elsewhere it
        // computes every cell's.
        let actor = cell.recording_actor();
        if uitvoerder.is_some_and(|u| actor == u || cellen.elders().next().is_none()) {
            forms["open_work"] = json!(open_work_forms(service, corpus, cellen, actor, on)?);
        }
        uit.push(forms);
    }
    Ok(uit)
}

/// What the case's own cell records by hand while it handles the case, such
/// as a payment on its decision: the facts of the regelwerken of the case
/// that name it as who establishes them, without the receipt of a copy of a
/// decision. A fact that names no one, the case's cell does not record
/// during the case, unlike another cell: the law has to give it that task.
/// Each fact comes with its fields, as for another cell ([`handelingen`]).
fn eigen_handelingen(
    service: &LawExecutionService,
    corpus: &Corpus,
    cellen: &Cellen,
    on: NaiveDate,
) -> Result<Value> {
    let eigen = &cellen.eigen;
    // The receipt of a copy of a decision of another cell arrives with the
    // copy (`Indiening::ontvangst`). No such fact in this crate's corpus names
    // an authority, so this guards a regelwerk that does.
    let afschriften: Vec<&str> = corpus
        .afleiding
        .indieningen
        .iter()
        .filter_map(|i| i.ontvangst.as_deref())
        .collect();
    let mut feiten = Vec::new();
    for feit in benoemde_feiten(service, corpus, eigen, on)? {
        if !afschriften.contains(&feit.as_str()) && !required_by_hook(service, &feit, on) {
            feiten.push(feit);
        }
    }
    let cell = eigen.recording_actor();
    Ok(json!({
        "cel": cell,
        "cel_naam": corpus.casus.cel_naam,
        "handelingen": met_velden(service, &corpus.ui_spec, feiten, on)?,
        "open_work": open_work_forms(service, corpus, cellen, cell, on)?,
        "waiting_for": crate::open_work::waiting_for(service, cellen, cell)?,
    }))
}

/// The open work of the cell `cell` ([`crate::open_work::open_work`]), each
/// as a form: the fields of the fact without what the fact takes from the
/// record it is required for (`given`), which the form shows instead, and
/// for an act of a kind the findings the hooks on it ask of the cell's
/// authority (`bevindingen`, [`Cell::act_findings`]), such as the college's
/// own judgment at the issue of a card.
fn open_work_forms(
    service: &LawExecutionService,
    corpus: &Corpus,
    cells: &Cellen,
    cell: &str,
    on: NaiveDate,
) -> Result<Vec<Value>> {
    let (vastlegger, _) = cells.voor(cell)?;
    crate::open_work::open_work(service, cells, cell)?
        .into_iter()
        .map(|open| {
            let mut form = met_velden(service, &corpus.ui_spec, vec![open.fact.clone()], on)?
                .pop()
                .ok_or_else(|| Error::Refused(format!("no form for {}", open.fact)))?;
            if let Some(fields) = form["velden"].as_array_mut() {
                fields.retain(|f| {
                    f["naam"]
                        .as_str()
                        .is_none_or(|name| !open.given.contains_key(name))
                });
            }
            let bevindingen: Vec<Value> = vastlegger
                .act_findings(service, &open.fact, Some(&open.record), on)?
                .iter()
                .map(veld)
                .collect();
            form["bevindingen"] = json!(bevindingen);
            form["record"] = json!(open.record);
            form["from"] = json!(open.from);
            form["given"] = Value::Object(open.given);
            Ok(form)
        })
        .collect()
}

/// Whether the article that declares `fact` requires it only for the record
/// a hook fires on (`requires[].when`, RFC-060). Such a fact is recorded for
/// that record ([`crate::open_work`]), never on its own.
fn required_by_hook(service: &LawExecutionService, fact: &str, on: NaiveDate) -> bool {
    let Ok((basis, name)) = shape::split_fact(fact) else {
        return false;
    };
    let Some((law, number)) = basis.split_once('#') else {
        return false;
    };
    service
        .resolver()
        .get_law_for_date(law, Some(on))
        .and_then(|l| l.find_article_by_number(number))
        .and_then(|article| article.required_fact(name))
        .is_some_and(|r| r.when.is_some())
}

/// The facts whose executograms the reductions of `cell` read: a reduction
/// is the only regelwerk that reads a chronicle (RFC-048).
fn gelezen_feiten(service: &LawExecutionService, cell: &Cell, on: NaiveDate) -> Vec<String> {
    let mut feiten: Vec<String> = Vec::new();
    for (_, reduction) in reducties_in(&|id: &str| service.resolver().get_law(id), &[cell]) {
        for article in &reduction.articles {
            let gelezen = article
                .get_inputs()
                .iter()
                .filter_map(|input| input.source.as_ref()?.facts.clone());
            // The aggregates a read model reads, and a projection of the
            // reduction itself (schema v0.8.14 to v0.8.16).
            let gelezen_aggregaten: Vec<_> = article
                .get_inputs()
                .iter()
                .filter_map(|input| input.source.as_ref()?.projections.as_deref())
                .filter_map(|reference| aggregaat_artikelen(service, reference, on))
                .flat_map(|(_, artikelen)| artikelen)
                .collect();
            let gespeeld = std::iter::once(article)
                .chain(gelezen_aggregaten)
                .filter_map(|a| a.machine_readable.as_ref()?.projection.as_ref())
                .flat_map(|p| {
                    p.per_basis_and_kind()
                        .into_iter()
                        .chain(p.steps.iter().map(|s| s.basis_and_kind()))
                })
                .flat_map(|(basis, kind)| {
                    feiten_van_record(service, basis, kind, on).unwrap_or_default()
                });
            for f in gelezen.chain(gespeeld) {
                if !feiten.contains(&f) {
                    feiten.push(f);
                }
            }
        }
    }
    feiten
}

/// The facts of the regelwerken of the case in force on `on` that name
/// `cell` as who establishes them (`competent_authority`).
fn benoemde_feiten(
    service: &LawExecutionService,
    corpus: &Corpus,
    cell: &Cell,
    on: NaiveDate,
) -> Result<Vec<String>> {
    let mut feiten: Vec<String> = Vec::new();
    for (id, _, _) in &corpus.regelwerken {
        for article in service
            .resolver()
            .get_law_for_date(id, Some(on))
            .iter()
            .flat_map(|w| &w.articles)
        {
            for f in shape::facts_established_by(service, id, article, cell.authority(), on)? {
                if !feiten.contains(&f) {
                    feiten.push(f);
                }
            }
        }
    }
    Ok(feiten)
}

/// Each fact of `feiten` with the fields the article that requires it lists.
fn met_velden(
    service: &LawExecutionService,
    spec: &crate::ui_spec::UiSpec,
    feiten: Vec<String>,
    on: NaiveDate,
) -> Result<Vec<Value>> {
    feiten
        .into_iter()
        .map(|feit| {
            let velden = shape::fact_fields(service, &feit, on, None)?;
            let systeem: Map<String, Value> = feit_door_het_systeem(spec, &velden, on)
                .into_iter()
                .map(|(naam, (soort, waarde))| (naam, json!({ "soort": soort, "waarde": waarde })))
                .collect();
            let velden: Vec<Value> = velden.iter().map(veld).collect();
            Ok(json!({ "feit": feit, "velden": velden, "systeem": systeem }))
        })
        .collect()
}

/// Per field of a fact among `velden` that the UI spec `spec` has the
/// system fill with what the system knows itself, its kind and its value on
/// `on`: a fixed value (`waarde`), or the day the fact is recorded
/// (`datum`, from `submission: date`). A fact is recorded by an employee,
/// not by a citizen who logs in, so a fill from the login, from a source or
/// from what else the system knows of a submission fills nothing here: the
/// field stays the employee's.
fn feit_door_het_systeem(
    spec: &crate::ui_spec::UiSpec,
    velden: &[shape::Field],
    on: NaiveDate,
) -> BTreeMap<String, (&'static str, Value)> {
    systeemvulling(spec, velden.iter().map(|f| f.name.as_str()), on)
}

/// Per name of `namen` that the UI spec has the system fill with a fixed
/// value or the day of submission, how (`waarde`, `datum`) and with what.
fn systeemvulling<'n>(
    spec: &crate::ui_spec::UiSpec,
    namen: impl Iterator<Item = &'n str>,
    on: NaiveDate,
) -> BTreeMap<String, (&'static str, Value)> {
    use crate::ui_spec::{Indieningsgegeven, Systeemvulling};
    namen
        .filter_map(|naam| {
            let gevuld = match spec.systeem.get(naam)? {
                Systeemvulling::Waarde(waarde) => ("waarde", waarde.clone()),
                Systeemvulling::Indiening(Indieningsgegeven::Datum) => {
                    ("datum", json!(on.to_string()))
                }
                _ => return None,
            };
            Some((naam.to_string(), gevuld))
        })
        .collect()
}

/// The names of the findings the decision `besluit` asks of `wie` when the
/// case's own cell takes it, as its form asks them ([`besluit_vorm`]): the
/// findings of its own article, and every value the authority supplies that
/// no policy fills.
fn bevinding_namen(besluit: &decision::DecisionShape, wie: &Authority) -> Vec<String> {
    eigen_oordelen(besluit, wie)
        .map(|t| decision::finding_field(t).name)
        .chain(
            besluit
                .inputs
                .iter()
                .filter(|i| {
                    i.source == Source::Supplied
                        && i.field.type_ != ParameterType::Decision
                        && !besluit.filled(&i.field.name)
                        && besluit.finding(&i.field.name, wie).is_none()
                })
                .map(|i| i.field.name.clone()),
        )
        .collect()
}

/// Per finding in `namen` that the UI spec has the system fill with what it
/// knows itself, a value or the day (`fill: {by: system, value: ...}` or
/// `submission: date`): the kind of fill and its value on `on`. A finding is
/// a judgement of the authority, so the system fills only what does not
/// depend on the case, such as the provision a decision is taken under or on
/// whose behalf a mandated employee signs.
fn bevinding_door_het_systeem(
    spec: &crate::ui_spec::UiSpec,
    namen: &[String],
    on: NaiveDate,
) -> BTreeMap<String, (&'static str, Value)> {
    systeemvulling(spec, namen.iter().map(String::as_str), on)
}

/// What the system fills among the findings of the decision on the
/// submission `op`, taken on `on` by the case's own cell, as the UI spec
/// says ([`bevinding_door_het_systeem`]): per finding, its value. Nothing
/// for a submission another cell decides on, such as an appeal: what the
/// case's UI spec fills is the executor's. A caller that takes findings from
/// an employee refuses one that names such a finding itself.
///
/// # Errors
///
/// When `op` is no submission of this case, or its decision cannot be
/// derived on `on`.
pub fn besluit_systeemvelden(
    corpus: &Corpus,
    cellen: &Cellen,
    op: &str,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    let cel = cellen.houder(op)?;
    if cel != cellen.eigen.recording_actor() || corpus.ui_spec.systeem.is_empty() {
        return Ok(Map::new());
    }
    let (law, article) = corpus.gevraagd(cellen, op)?;
    let service = corpus.service()?;
    let besluit = decision::derive(service, law, article, on)?;
    let (beslisser, _) = cellen.voor(cel)?;
    let namen = bevinding_namen(&besluit, beslisser.authority());
    Ok(bevinding_door_het_systeem(&corpus.ui_spec, &namen, on)
        .into_iter()
        .map(|(naam, (_, waarde))| (naam, waarde))
        .collect())
}

/// What the system fills in the fact `feit` recorded on `on`, as the UI
/// spec of the case says ([`feit_door_het_systeem`]): per field, its value.
/// A caller that takes a fact from someone refuses one that names such a
/// field itself.
///
/// # Errors
///
/// When no article in force on `on` requires `feit`.
pub fn feit_systeemvelden(
    corpus: &Corpus,
    feit: &str,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    let service = corpus.service()?;
    let velden = shape::fact_fields(service, feit, on, None)?;
    Ok(feit_door_het_systeem(&corpus.ui_spec, &velden, on)
        .into_iter()
        .map(|(naam, (_, waarde))| (naam, waarde))
        .collect())
}

/// The facts (`<regulation>#<article>#<fact>`) whose executograms a step or
/// the `per` of a projection plays when it names the article `basis` and
/// the kind `kind`: the fact it names, or else the facts the article
/// requires, when the record is an executogram or the article takes no
/// decision. `None` when the article is not found on `on`.
fn feiten_van_record(
    service: &LawExecutionService,
    basis: &str,
    kind: Option<&str>,
    on: NaiveDate,
) -> Option<Vec<String>> {
    let (law, nummer) = basis.split_once('#')?;
    let article = service
        .resolver()
        .get_law_for_date(law, Some(on))?
        .find_article_by_number(nummer)?;
    // From v0.10.0 an act without `outputs` is recorded as a fact, but a
    // submission lists none either and is recorded on its own path; the
    // transitions tell them apart (RFC-062).
    let rollen = service.article_roles(law, article, Some(on)).ok();
    let feiten: Vec<&regelrecht_law_model::ArticleFact> = article
        .get_facts()
        .iter()
        .filter(|f| rollen.as_ref().is_none_or(|r| r.records_fact(f)))
        .collect();
    // A fact named by name (schema v0.8.18), or from v0.10.0 by its kind
    // (RFC-062), is that fact alone.
    let genoemd = kind.filter(|k| {
        regelrecht_law_model::names_fact(k) || feiten.iter().any(|f| f.fact.as_deref() == Some(*k))
    });
    let besluit = rollen.as_ref().is_some_and(|r| r.concluding().is_some());
    if genoemd.is_none() && kind != Some(EXECUTOGRAM) && besluit {
        return Some(Vec::new());
    }
    Some(
        feiten
            .iter()
            .filter_map(|r| r.fact.as_deref())
            .filter(|feit| genoemd.is_none_or(|g| g == *feit))
            .map(|feit| format!("{basis}#{feit}"))
            .collect(),
    )
}

/// What [`record`] is asked to do: the reference to an article or a fact,
/// and the values the caller gives. Built with
/// [`Recording::of`] or [`Recording::requested`], and narrowed with the
/// other methods.
#[derive(Debug, Clone, Copy)]
pub struct Recording<'a> {
    reference: Option<&'a str>,
    cell: Option<&'a str>,
    fields: &'a Map<String, Value>,
    refers_to: Option<&'a str>,
    after: Option<&'a str>,
    explanation: Uitleg,
    only: Option<Establishes>,
}

impl<'a> Recording<'a> {
    /// What the article at `reference` establishes: `<regelwerk>#<article>`
    /// for a submission it establishes or a decision it takes, and
    /// `<regelwerk>#<article>#<fact>` for a fact it requires. `fields` are
    /// the values the caller gives: the fields of a submission or a fact,
    /// or the findings of a decision, whose outcome the engine computes.
    pub fn of(reference: &'a str, fields: &'a Map<String, Value>) -> Self {
        Self {
            reference: Some(reference),
            ..Self::requested(None, fields)
        }
    }

    /// What the record `refers_to` asks for, at no reference of its own: the
    /// decision a submission asks for (`requests`), under the article that
    /// takes it. `fields` are its findings.
    pub fn requested(refers_to: Option<&'a str>, fields: &'a Map<String, Value>) -> Self {
        Self {
            reference: None,
            cell: None,
            fields,
            refers_to,
            after: None,
            explanation: Uitleg::MetSpoor,
            only: None,
        }
    }

    /// Recorded by the cell `cell`. For a fact it is the cell that records
    /// it, the case's own when none is given. For a submission or a
    /// decision the law says which cell records it; a cell given there has
    /// to be that one.
    #[must_use]
    pub fn by(self, cell: Option<&'a str>) -> Self {
        Self { cell, ..self }
    }

    /// About the earlier record `record`: the decision a submission refers
    /// to (RFC-045 §7), the submission a decision decides on, the record a
    /// decision taken ex officio is about, the record of the recording cell
    /// a fact is about (`refers_to`), by its id or by its kenmerk in the
    /// begin of that cell, or the record of another cell that requests the
    /// fact (`received`, RFC-061), by its id.
    #[must_use]
    pub fn referring_to(self, record: Option<&'a str>) -> Self {
        Self {
            refers_to: record,
            ..self
        }
    }

    /// For a decision only: taken once more, after the later record `after`
    /// that refers to the last decision on the same submission, such as the
    /// receipt of a judgment that annulled it ([`Cell::decide_after`]).
    #[must_use]
    pub fn after(self, after: Option<&'a str>) -> Self {
        Self { after, ..self }
    }

    /// For a decision on a submission only: with or without why it came out
    /// so ([`Uitleg`]); [`Uitleg::MetSpoor`] unless set. Any other record has
    /// no explanation, so there it changes nothing.
    #[must_use]
    pub fn explanation(self, explanation: Uitleg) -> Self {
        Self {
            explanation,
            ..self
        }
    }

    /// Only when the reference establishes `kind`, and refused otherwise: for
    /// a caller whose step has a kind of its own, such as a server that
    /// lets a person take some kinds and not others.
    #[must_use]
    pub fn only(self, kind: Establishes) -> Self {
        Self {
            only: Some(kind),
            ..self
        }
    }
}

/// What the article at a reference establishes in a case, and so what
/// [`record`] records there ([`Corpus::establishes`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Establishes {
    /// A fact the article requires: the reference names it
    /// (`<regelwerk>#<article>#<fact>`).
    Fact,
    /// A submission the article establishes (`produces`) that a cell of the
    /// case decides on.
    Submission,
    /// A decision a cell of the case takes ex officio under the article.
    ExOfficioDecision,
    /// Any other article: the decision a submission asks for, under that
    /// article. Which submission, the record it refers to says.
    Decision,
}

impl std::fmt::Display for Establishes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Fact => "a fact",
            Self::Submission => "a submission",
            Self::ExOfficioDecision => "a decision taken ex officio",
            Self::Decision => "a decision on a submission",
        })
    }
}

/// What [`record`] recorded. Serialized as the record itself, or for a
/// decision on a submission as the [`Besluit`] with why it came out so.
#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
pub enum Recorded {
    /// A submission, a fact, or a decision taken ex officio.
    Gram(Box<Gram>),
    /// A decision on a submission.
    Decision(Box<Besluit>),
}

impl Recorded {
    /// The record the cell made.
    pub fn into_gram(self) -> Gram {
        match self {
            Self::Gram(gram) => *gram,
            Self::Decision(decision) => decision.besluit,
        }
    }

    /// The decision on a submission, with why; none for any other record.
    pub fn into_decision(self) -> Option<Besluit> {
        match self {
            Self::Decision(decision) => Some(*decision),
            Self::Gram(_) => None,
        }
    }
}

/// Submits an application, takes a decision or records a fact, on `on`. The
/// caller gives a reference to an article (`<regelwerk>#<article>`) or to a
/// fact (`<regelwerk>#<article>#<fact>`) and the values; which of the three
/// it is follows from the article the reference points to, and so does the
/// cell, except for a fact: the cell the caller names records it, or the
/// case's own.
///
/// - A reference to a fact records that fact (RFC-051). When
///   [`Recording::referring_to`] names a record of another cell that asks
///   the recording cell for this fact (RFC-061), the fact answers that
///   request.
/// - A reference to an article that establishes a submission (`produces`)
///   submits it. When [`Recording::referring_to`] names a submission that
///   asks for this article's decision, it takes that decision instead.
/// - A reference to an article whose decision a cell takes ex officio takes
///   that decision.
/// - Any other article, or no reference, takes the decision that the
///   submission [`Recording::referring_to`] names asks for.
///
/// # Errors
///
/// Refused when the reference is no article or fact, when a cell or a later
/// record is given where the law leaves no room for one, and as the record
/// itself is refused: a fact as the cell refuses it
/// ([`Cell::record_executogram_referring`], [`Cell::record_requested_fact`]),
/// a submission as [`Cell::record_submission`] does, a decision on a
/// submission as [`Cell::decide`] or [`Cell::decide_after`] does, and one
/// taken ex officio as [`Cell::decide_ex_officio`] does.
pub fn record(
    corpus: &Corpus,
    cells: &mut Cellen,
    recording: Recording<'_>,
    on: NaiveDate,
) -> Result<Recorded> {
    let Recording {
        reference,
        cell,
        fields,
        refers_to,
        after,
        only,
        ..
    } = recording;
    let kind = match reference {
        // An article that establishes a submission may also take the
        // decision on it; a record about a submission that asks for its
        // decision is that decision, since a submission refers to a
        // decision, never to another submission.
        Some(reference) => match corpus.establishes(reference)? {
            Establishes::Submission
                if requests_decision_of(corpus, cells, refers_to, reference) =>
            {
                Establishes::Decision
            }
            kind => kind,
        },
        None => Establishes::Decision,
    };
    if let Some(only) = only.filter(|o| *o != kind) {
        return Err(Error::Refused(format!(
            "{} records {kind}, not {only}",
            reference.unwrap_or("no reference")
        )));
    }
    let Some(reference) = reference else {
        return decide_on_reference(corpus, cells, recording, on);
    };
    match kind {
        Establishes::Fact => {
            no_later_record(reference, after)?;
            let cell = cell.unwrap_or(cells.eigen.recording_actor()).to_string();
            let service = corpus.service()?;
            // Without a record named, a fact whose values answer exactly one
            // request of another cell answers that one (crate::open_work).
            let refers_to = match refers_to {
                Some(record) => Some(record.to_string()),
                None => {
                    crate::open_work::answered_record(service, cells, &cell, reference, fields, on)?
                }
            };
            let refers_to = refers_to.as_deref();
            let open = match request_for(service, cells, &cell, reference, refers_to)? {
                Some(request) => Some(OpenFact::Requested(request)),
                None => {
                    pending_for(service, cells, &cell, reference, refers_to)?.map(OpenFact::Pending)
                }
            };
            let gram = match open {
                Some(open) => record_open(service, cells, &cell, &open, fields, on)?,
                None => record_as_fact(corpus, cells, &cell, reference, fields, refers_to, on)?,
            };
            // A fact the system of this cell records after this one
            // (`after`) follows now. Another cell is not written to: a step
            // records in one chronicle.
            systeemfeiten_vastleggen(service, cells, &cell, on)?;
            Ok(Recorded::Gram(Box::new(gram)))
        }
        Establishes::Submission => {
            no_later_record(reference, after)?;
            same_cell(cell, &corpus.indiening(reference)?.cel, reference)?;
            let gram = record_as_submission(corpus, cells, reference, refers_to, fields, on)?;
            Ok(Recorded::Gram(Box::new(gram)))
        }
        Establishes::ExOfficioDecision => {
            no_later_record(reference, after)?;
            if let Some(a) = corpus
                .afleiding
                .ambtshalve
                .iter()
                .find(|a| a.artikel == reference)
            {
                same_cell(cell, &a.cel, reference)?;
            }
            let gram = record_as_ex_officio(corpus, cells, reference, refers_to, fields, on)?;
            Ok(Recorded::Gram(Box::new(gram)))
        }
        Establishes::Decision => {
            let submission = refers_to.ok_or_else(|| {
                Error::Refused(format!(
                    "{reference} establishes no submission, fact or decision taken ex officio in \
                     the case '{}', and no record is named whose decision it could take",
                    corpus.casus.id
                ))
            })?;
            let (law, article) = corpus.gevraagd(cells, submission)?;
            if reference != format!("{law}#{article}") {
                return Err(Error::Refused(format!(
                    "'{submission}' asks for the decision of {law}#{article}, not of {reference}"
                )));
            }
            decide_on_reference(corpus, cells, recording, on)
        }
    }
}

/// The decision on the submission [`Recording::referring_to`] names, as
/// [`record`] takes it.
fn decide_on_reference(
    corpus: &Corpus,
    cells: &mut Cellen,
    recording: Recording<'_>,
    on: NaiveDate,
) -> Result<Recorded> {
    let submission = recording.refers_to.ok_or_else(|| {
        Error::Refused(
            "neither a reference nor a record is given: there is nothing to record".to_string(),
        )
    })?;
    same_cell(recording.cell, cells.houder(submission)?, submission)?;
    let decision = record_as_decision(
        corpus,
        cells,
        submission,
        recording.after,
        recording.fields,
        on,
        recording.explanation,
    )?;
    Ok(Recorded::Decision(Box::new(decision)))
}

/// The request of another cell that `cell` records `fact` for its record
/// `record`, by its id ([`Cell::requests_due`], RFC-061): a fact that cell's
/// record requires and that `cell` establishes. None when `record` names a
/// record of `cell` itself or none, and the fact is then recorded as any
/// other.
///
/// # Errors
///
/// Refused when `record` names a record of another cell that does not
/// request `fact` of `cell`, such as one answered already.
fn request_for(
    service: &LawExecutionService,
    cells: &Cellen,
    cell: &str,
    fact: &str,
    record: Option<&str>,
) -> Result<Option<Request>> {
    let Some(record) = record else {
        return Ok(None);
    };
    let (recording_cell, sphere) = cells.voor(cell)?;
    let request = recording_cell
        .requests_due(service, &sphere)?
        .into_iter()
        .find(|r| r.pending.fact == fact && r.pending.refers_to == record);
    // A record of another cell that requests nothing (any more) of `cell`:
    // answered already, or never asked.
    match cells.houder(record) {
        Ok(holder) if request.is_none() && holder != cell => Err(Error::Refused(format!(
            "'{record}' of '{holder}' does not request {fact} of '{cell}': it is recorded \
             already, or the law does not ask it of that cell"
        ))),
        _ => Ok(request),
    }
}

/// A fact the law requires for one record and that a person records
/// (`requires[].when`, RFC-060 and RFC-061): one another cell requests of
/// the recording cell, or one a record of the recording cell itself requires.
enum OpenFact {
    /// Requested by another cell's record ([`Cell::requests_due`]).
    Requested(Request),
    /// Required by a record of the recording cell ([`Cell::pending_facts`]).
    Pending(PendingFact),
}

impl OpenFact {
    /// The pending fact, wherever it is required.
    fn pending(&self) -> &PendingFact {
        match self {
            Self::Requested(request) => &request.pending,
            Self::Pending(pending) => pending,
        }
    }
}

/// The fact `fact` that a record of `cell` itself requires and a person of
/// that cell records, for its record `record` ([`Cell::pending_facts`]),
/// such as a fact a hook on a decision requires with `when`. None when
/// `record` is not given or requires no such fact, and the fact is then
/// recorded as any other.
fn pending_for(
    service: &LawExecutionService,
    cells: &Cellen,
    cell: &str,
    fact: &str,
    record: Option<&str>,
) -> Result<Option<PendingFact>> {
    let Some(record) = record else {
        return Ok(None);
    };
    let (recording_cell, sphere) = cells.voor(cell)?;
    Ok(recording_cell
        .pending_facts(service, &sphere)?
        .into_iter()
        .find(|p| {
            p.fact == fact
                && p.refers_to == record
                && p.recorded_by == RecordedBy::Here(Executor::Person)
        }))
}

/// The cell `cell` records the open fact `open`: holding another cell's
/// record as `received` ([`Cell::record_requested_fact`]) or referring to its
/// own record ([`Cell::record_pending_fact`]). Only that cell's chronicle
/// changes: the cell that asked reads the fact by asking this one. A value
/// in `fields` that the fact takes from that record is left out when it is
/// the same, so a form may show it; when it differs, the cell refuses it.
fn record_open(
    service: &LawExecutionService,
    cells: &mut Cellen,
    cell: &str,
    open: &OpenFact,
    fields: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Gram> {
    let given = &open.pending().fields;
    let supplied: Map<String, Value> = fields
        .iter()
        .filter(|(k, v)| given.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let (recording_cell, sphere) = cells.splits_voor(cell)?;
    match open {
        OpenFact::Requested(request) => {
            recording_cell.record_requested_fact(service, &sphere, request, &supplied, on)
        }
        OpenFact::Pending(pending) => {
            recording_cell.record_pending_fact(service, &sphere, pending, &supplied, on)
        }
    }
}

/// Whether `record` names a submission that asks for the decision of the
/// article `reference` (`requests`): a record of the kind its article
/// establishes, not a decision under that same article.
fn requests_decision_of(
    corpus: &Corpus,
    cells: &Cellen,
    record: Option<&str>,
    reference: &str,
) -> bool {
    let Some(gram) = record.and_then(|id| cells.gram(id).ok()) else {
        return false;
    };
    corpus
        .afleiding
        .indiening(&gram.basis)
        .is_some_and(|i| i.soort == gram.kind && i.besluit == reference)
}

/// Refused when a later record `after` is given for what `reference` records:
/// only a decision on a submission is taken once more after one.
fn no_later_record(reference: &str, after: Option<&str>) -> Result<()> {
    match after {
        Some(after) => Err(Error::Refused(format!(
            "{reference} records no decision on a submission, so nothing is taken anew after \
             '{after}'"
        ))),
        None => Ok(()),
    }
}

/// Refused when the caller names a cell `given` other than the cell `cell`
/// that the law has record `what`.
fn same_cell(given: Option<&str>, cell: &str, what: &str) -> Result<()> {
    match given {
        Some(given) if given != cell => Err(Error::Refused(format!(
            "'{given}' does not record {what}: the law has '{cell}' record it"
        ))),
        _ => Ok(()),
    }
}

/// The cell `cel` of the case records an executogram of the fact `feit`
/// (`<regulation>#<article>#<fact>`) on `on` (RFC-051), for [`record`]:
/// another cell of the sphere, such as the GGD recording its advice, or the
/// case's own cell while it handles the case, such as a payment on its
/// decision. Only the chronicle of `cel` changes. `verwijst_naar` is the
/// earlier record in the chronicle of `cel` the fact is about (`refers_to`,
/// schema v0.8.17), as a correction refers to the registration it corrects
/// and a payment to the decision it is made on: by its id, or by the kenmerk
/// the case gives it in the begin of `cel`
/// ([`crate::casus::BeginExecutogram::kenmerk`]).
///
/// # Errors
///
/// Refused when the form offers `cel` no such fact ([`vormen`]): a cell
/// not of the case, a fact that names another authority, or for the case's
/// own cell a fact that names no one or that it records as a receipt. Also
/// when `verwijst_naar` names no record of `cel`, or names a submission, and
/// whatever the cell refuses ([`Cell::record_executogram_referring`]).
fn record_as_fact(
    corpus: &Corpus,
    cellen: &mut Cellen,
    cel: &str,
    feit: &str,
    velden: &Map<String, Value>,
    verwijst_naar: Option<&str>,
    on: NaiveDate,
) -> Result<Gram> {
    let service = corpus.service()?;
    // Only a fact the form offers this cell.
    let eigen = cel == cellen.eigen.recording_actor();
    let aangeboden = if eigen {
        vec![eigen_handelingen(service, corpus, cellen, on)?]
    } else {
        // Only which facts are offered counts here, not the open work.
        handelingen(service, corpus, cellen, None, on)?
    };
    let mag = aangeboden.iter().any(|c| {
        c["cel"] == cel
            && c["handelingen"]
                .as_array()
                .is_some_and(|h| h.iter().any(|h| h["feit"] == feit))
    });
    if !mag {
        return Err(Error::Refused(format!(
            "'{cel}' records no fact '{feit}': it is no cell of this case, or the law does not \
             give that cell that fact to record"
        )));
    }
    let refers_to = match verwijst_naar {
        Some(naar) => Some(verwezen(corpus, cellen, cel, naar)?),
        None => None,
    };
    leg_vast(service, cellen, cel, feit, velden, refers_to.as_deref(), on)
}

/// The id of the record of `cel` that `naar` names: a record of its
/// chronicle by its id, or else the record that cell made of the executogram
/// of its begin with the kenmerk `naar`. A chronicle starts with its begin
/// ([`Corpus::cell`]), so that record is at the executogram's place in it; a
/// record there of another fact or with other values is a chronicle of
/// another begin, such as a game saved before the case file changed. A
/// submission is refused: a record that refers to one reads as a decision on
/// it.
fn verwezen(corpus: &Corpus, cellen: &Cellen, cel: &str, naar: &str) -> Result<String> {
    let (cell, _) = cellen.voor(cel)?;
    if let Some(g) = cell.grams().iter().find(|g| g.id == naar) {
        let indiening = corpus
            .afleiding
            .indieningen
            .iter()
            .any(|i| i.artikel == g.basis && i.soort == g.kind);
        if indiening {
            return Err(Error::Refused(format!(
                "'{naar}' is a submission ({}); a fact refers to a decision or to another \
                 record, since one that refers to a submission would read as a decision on it",
                g.kind
            )));
        }
        return Ok(g.id.clone());
    }
    let (i, e) = corpus.casus.met_kenmerk(cel, naar).ok_or_else(|| {
        Error::Refused(format!(
            "'{naar}' is no record in the chronicle of '{cel}' and the kenmerk of no executogram \
             in its begin"
        ))
    })?;
    cell.grams()
        .get(i)
        .filter(|g| {
            g.fact
                .as_ref()
                .is_some_and(|f| format!("{}#{f}", g.basis) == e.feit)
                && e.velden.iter().all(|(k, v)| g.fields.get(k) == Some(v))
        })
        .map(|g| g.id.clone())
        .ok_or_else(|| {
            Error::Refused(format!(
                "the chronicle of '{cel}' does not start with its begin: no record of '{}' for \
                 '{naar}'",
                e.feit
            ))
        })
}

/// The cell `cel` records `feit` in its own chronicle, and in no other.
pub(crate) fn leg_vast(
    service: &LawExecutionService,
    cellen: &mut Cellen,
    cel: &str,
    feit: &str,
    velden: &Map<String, Value>,
    refers_to: Option<&str>,
    on: NaiveDate,
) -> Result<Gram> {
    // The other cells answer the hooks on a fact recorded as an act of a
    // kind (an act of a declared kind), as they do for a fact the law required.
    let (cell, sphere) = cellen.splits_voor(cel)?;
    cell.record_fact_referring(service, &sphere, feit, velden, refers_to, on)
}

/// A submission under `artikel` (`<law>#<article>`), received on `on`, in
/// the chronicle of the cell that decides on it ([`Indiening::cel`]). It
/// refers to the decision `op` when given (RFC-045 §7): one in the same
/// chronicle, or else a copy of it that the cell holding it makes
/// ([`Cell::afschrift`], RFC-053), as an appeal reaches the court with a
/// copy of the contested decision. Which submissions there are, and who
/// decides on each, follows from the law ([`crate::casus::afleiden`]); the
/// harness names none of them. Whether such a submission is admissible, the
/// decision on it says, not this step.
///
/// # Errors
///
/// Refused when `artikel` establishes no submission a cell of the case
/// decides on, when no cell holds `op`, when a field does not have the
/// shape the UI spec gives it ([`crate::aanvraagregels::in_vorm`]), and
/// whatever the cell refuses ([`Cell::record_submission`],
/// [`Cell::afschrift`]).
fn record_as_submission(
    corpus: &Corpus,
    cellen: &mut Cellen,
    artikel: &str,
    op: Option<&str>,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Gram> {
    let cel = corpus.indiening(artikel)?.cel.clone();
    let (law, article) = basis(artikel)?;
    let service = corpus.service()?;
    let houder = op.map(|op| cellen.houder(op)).transpose()?;
    let afschrift = match (op, houder) {
        (Some(op), Some(houder)) if houder != cel => {
            let (cell, sfeer) = cellen.voor(houder)?;
            Some(cell.afschrift(service, &sfeer, op)?)
        }
        _ => None,
    };
    let reference = match (&afschrift, op) {
        (Some(afschrift), _) => Some(Reference::Received(afschrift)),
        (None, Some(op)) => Some(Reference::Local(op)),
        (None, None) => None,
    };
    // A field of a shape (`format`) is recorded as the shape holds it, or
    // refused.
    let mut velden = velden.clone();
    crate::aanvraagregels::in_vorm(corpus, &mut velden)?;
    let (cell, sfeer) = cellen.splits_voor(&cel)?;
    let gram = cell.record_submission(service, &sfeer, law, article, reference, &velden, on)?;
    systeemfeiten_vastleggen(service, cellen, &cel, on)?;
    Ok(gram)
}

/// The cell `cel` records every pending fact it gives to a system
/// (`requires[].when`, `executors`, RFC-060), through a simulated system that
/// lets each succeed at once: the poc has no real coupling. Each fact lands
/// in the chronicle of `cel` and in no other. A fact for a person stays
/// pending until that person records it.
///
/// # Errors
///
/// Whatever the cell refuses ([`Cell::record_system_facts`]), and a pending
/// fact the cell could not record with what the simulated system returned:
/// under a simulation that is an error in the rulework or the case.
pub fn systeemfeiten_vastleggen(
    service: &LawExecutionService,
    cellen: &mut Cellen,
    cel: &str,
    on: NaiveDate,
) -> Result<Vec<Gram>> {
    let (cell, sfeer) = cellen.splits_voor(cel)?;
    let run = cell.record_system_facts(service, &sfeer, &mut Simulated, on)?;
    if let Some((pending, _, why)) = run.unrecorded.first() {
        return Err(Error::Refused(format!(
            "the system did the work for {} on '{}', but the fact is not recorded: {why}",
            pending.fact, pending.refers_to
        )));
    }
    Ok(run.recorded)
}

/// What the sources give for fields of the application before it is
/// submitted, as the case's cell and the other cells of the case know things
/// on `on`. `bronnen` names per field its source, an output of an article as
/// `<regelwerk>#<article>#<output>`; `velden` are what the form holds so far,
/// such as the number the applicant logged in with, and the source gets those
/// that are among its parameters ([`Cell::consult`]). Per field the value and
/// where it comes from: the source, and each cell that answered with the
/// answer, the reduction and its version, and how far it read its chronicle.
/// A cell that gives nothing leaves the value empty and the origin too.
/// Nothing is recorded: what the applicant submits is what the application
/// holds, prefilled or not.
///
/// A field the form leaves empty and the law lets be absent reaches the
/// sources as `null`, as the cell records it in the application
/// ([`met_lege_velden`]): an empty abbreviation is no abbreviation, not an
/// unknown value. A field that cannot be absent stays out, and a source that
/// reads it gives an unknown value (RFC-036). So does the login field: an
/// applicant who has not logged in is no applicant without a number.
///
/// A source that gives nothing on what the form holds leaves its field empty
/// with the reason (`fout`), and the other fields are filled: one the engine
/// cannot run yet, such as without the number the applicant has not logged
/// in with, and one the cell refuses ([`Cell::consult`]), such as an output
/// its article does not have. The sources come from a UI spec the poc does
/// not keep, so one wrong source does not take the form down.
///
/// # Errors
///
/// Refused when a source is no text; when the article of the case
/// establishes no submission on `on`; and when the corpus does not load or
/// a value a source gave cannot be stored.
pub fn voorinvullen(
    corpus: &Corpus,
    cellen: &Cellen,
    bronnen: &Map<String, Value>,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Value> {
    let service = corpus.service()?;
    let inloggen = corpus.casus.inloggen.as_ref().map(|i| i.veld.as_str());
    let velden = met_lege_velden(service, &corpus.casus.artikel, inloggen, velden, on)?;
    let bronnen = bronnen
        .iter()
        .map(|(veld, bron)| match bron.as_str() {
            Some(b) => Ok((veld.clone(), b.to_string())),
            None => Err(Error::Refused(format!(
                "the source of '{veld}' is {bron}, not '<regelwerk>#<article>#<output>'"
            ))),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Object(uit_bronnen(
        service,
        cellen,
        bronnen.into_iter(),
        &velden,
        &BTreeSet::new(),
        on,
    )?))
}

/// Per field of `bronnen`, what its source (`<regelwerk>#<article>#<output>`)
/// gives with `velden` on `on`, as the case's cell knows things then
/// ([`Cell::consult`]): the value and each cell that answered with
/// something ([`uit_bron`]). A value in `velden` under the name of an input
/// in `invoer` stands for that input's source
/// ([`Cell::consult_with_inputs`]). A source the cell cannot answer leaves
/// its field empty, with the reason (`fout`); the others are filled.
///
/// # Errors
///
/// When a value a source gave cannot be stored.
fn uit_bronnen(
    service: &LawExecutionService,
    cellen: &Cellen,
    bronnen: impl Iterator<Item = (String, String)>,
    velden: &Map<String, Value>,
    invoer: &BTreeSet<String>,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    let sfeer = cellen.sfeer();
    let mut uit = Map::new();
    for (veld, bron) in bronnen {
        let ingevuld = match cellen
            .eigen
            .consult_with_inputs(service, &sfeer, &bron, velden, invoer, on)
        {
            Ok(result) => uit_bron(&result, &bron)?,
            // This field stays empty, with the reason; the others are filled.
            Err(e) => {
                json!({ "bron": bron, "waarde": null, "herkomst": [], "fout": e.to_string() })
            }
        };
        uit.insert(veld, ingevuld);
    }
    Ok(uit)
}

/// What the cell `cel` of the case answers on `on` for the output `bron`
/// (`<regelwerk>#<article>#<output>`) with the parameters `invoer`, as a
/// form is prefilled ([`Cell::consult`]): the value, and each cell that
/// answered with something. A scenario checks such an answer, such as what
/// a payment leaves outstanding, where no decision holds it.
///
/// # Errors
///
/// Refused when `cel` is no cell of the case, and whatever
/// [`Cell::consult`] refuses: a reduction or the policy of another
/// authority as the source (RFC-056), an output or article that does not
/// exist on `on`, or a parameter the engine misses.
pub fn antwoord(
    corpus: &Corpus,
    cellen: &Cellen,
    cel: &str,
    bron: &str,
    invoer: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Value> {
    let service = corpus.service()?;
    let (cell, sfeer) = cellen.voor(cel)?;
    let result = cell.consult(service, &sfeer, bron, invoer, on)?;
    uit_bron(&result, bron)
}

/// `velden` with each field of the form of the application under `artikel`
/// that it leaves out and that the law lets be absent, as `null`: what the cell
/// records for such a field when the application comes in
/// ([`Cell::record_submission`]). A field that cannot be absent stays out.
/// Two fields stay out as well: one of type `decision`, which the form does
/// not ask (`in_te_vullen`), and the login field `inloggen`, which is empty
/// until the applicant logs in.
fn met_lege_velden(
    service: &LawExecutionService,
    artikel: &str,
    inloggen: Option<&str>,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Map<String, Value>> {
    let (law, article) = basis(artikel)?;
    let vorm = shape::derive(service, law, article, on)?;
    let mut uit = velden.clone();
    for veld in vorm.fields.iter().filter(|f| {
        f.nullable && f.type_ != ParameterType::Decision && Some(f.name.as_str()) != inloggen
    }) {
        uit.entry(veld.name.clone()).or_insert(Value::Null);
    }
    Ok(uit)
}

/// What `result`, the output `bron` consulted ([`Cell::consult`]), gives a
/// field: the value, and each cell that answered with something.
fn uit_bron(result: &ArticleResult, bron: &str) -> Result<Value> {
    // `consult` checked the source, so its last part is the output.
    let output = bron.rsplit_once('#').map_or(bron, |(_, o)| o);
    let waarde = result
        .outputs
        .get(output)
        .map(stored::to_stored)
        .transpose()?
        .unwrap_or(Value::Null);
    let herkomst: Vec<Value> = result
        .trace
        .as_ref()
        .map(beantwoord)
        .unwrap_or_default()
        .into_iter()
        .filter(|node| node.result.as_ref().is_some_and(|r| !r.is_null()))
        .filter_map(|node| node.answer.as_ref())
        .map(herkomst)
        .collect();
    Ok(json!({ "bron": bron, "waarde": waarde, "herkomst": herkomst }))
}

/// Where a cell's answer comes from, as the app shows it: the cell, the
/// answer, the reduction with its article and version, and how far the cell
/// read its chronicle.
pub(crate) fn herkomst(answer: &AnswerProvenance) -> Value {
    json!({
        "door": answer.answerer,
        "antwoord": answer.answer,
        "reductie": answer.law_id,
        "artikel": answer.article,
        "geldig_vanaf": answer.valid_from,
        "gelezen": answer.records_read,
        "tot_en_met": answer.last_record,
    })
}

/// Why a decision came out as it did, as the cell explains it
/// ([`Cell::explain`]): the engine's trace, in full and condensed to its
/// steps, every open term with who filled it, the terms the cell answered
/// from its chronicle (one trace node each) and the findings of the authority
/// the decision used ([`Cell::findings`]).
#[derive(Debug, serde::Serialize)]
pub struct Waarom {
    /// The whole trace as text; empty, and left out, when not asked
    /// ([`waarom_met`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spoor: String,
    /// The trace condensed ([`keten`]): the article the decision ran, and
    /// in it what came out, the open terms and who filled them, the
    /// articles it called and the hooks that fired.
    pub keten: Vec<Stap>,
    /// The engine's report per open term (`ArticleResult::open_terms`):
    /// a finding, a regulation, or the cell's answer.
    pub ingevuld: Vec<regelrecht_engine::OpenTermFilled>,
    pub antwoorden: Vec<Value>,
    pub bevindingen: Vec<String>,
}

/// The nodes of `node` and below where the cell answered an open term, not
/// those in how a cell came to an answer.
fn beantwoord(node: &PathNode) -> Vec<&PathNode> {
    // Under an answer hangs how the cell came to it: its own account, not
    // part of the decision.
    if node.answer.is_some() {
        return vec![node];
    }
    node.children.iter().flat_map(beantwoord).collect()
}

/// The nodes of `node` and below where a cell gave an answer, as
/// [`beantwoord`], each with the open term its binding filled: the nearest
/// term above it. The answer has its own name, which need not be the
/// term's (RFC-048).
fn beantwoord_per_begrip(node: &PathNode) -> Vec<(&PathNode, &str)> {
    fn onder<'n>(node: &'n PathNode, begrip: &'n str, uit: &mut Vec<(&'n PathNode, &'n str)>) {
        let begrip = if node.node_type == PathNodeType::OpenTermResolution {
            node.name.as_str()
        } else {
            begrip
        };
        if node.answer.is_some() {
            // What hangs under it is the cell's own account ([`beantwoord`]).
            uit.push((node, begrip));
            return;
        }
        for child in &node.children {
            onder(child, begrip, uit);
        }
    }
    let mut uit = Vec::new();
    onder(node, node.name.as_str(), &mut uit);
    uit
}

/// How many times before `node` the decision asked the same cell the same
/// term, in trace order: the index of its explanation among those
/// [`hoe_beantwoord`] gives. `None` when no cell answered at `node`.
fn keer(beantwoord: &[&PathNode], node: &PathNode) -> Option<usize> {
    let i = beantwoord.iter().position(|n| std::ptr::eq(*n, node))?;
    let door = |n: &PathNode| n.answer.as_ref().map(|a| a.answerer.clone());
    Some(
        beantwoord[..i]
            .iter()
            .filter(|n| n.name == node.name && door(n) == door(node))
            .count(),
    )
}

/// The nodes under the open term `node` where a cell gave the answer its
/// binding took (RFC-048): one per answer, under the binding's input. Not
/// those of a term below it, which have their own node.
fn antwoorden_van(node: &PathNode) -> Vec<&PathNode> {
    fn onder<'n>(node: &'n PathNode, uit: &mut Vec<&'n PathNode>) {
        for child in &node.children {
            if child.answer.is_some() {
                uit.push(child);
            } else if child.node_type != PathNodeType::OpenTermResolution {
                onder(child, uit);
            }
        }
    }
    let mut uit = Vec::new();
    onder(node, &mut uit);
    uit
}

/// Why the decision `id` came out as it did ([`Waarom`]).
pub fn waarom(corpus: &Corpus, cellen: &Cellen, id: &str) -> Result<Waarom> {
    waarom_met(corpus, cellen, id, Spoortekst::Met)
}

/// Whether why a decision came out so holds the whole trace as text
/// ([`Waarom::spoor`]). For a large case that text runs to tens of
/// megabytes, and a screen that shows the chain ([`Waarom::keten`]) does not
/// read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spoortekst {
    Met,
    Zonder,
}

/// [`waarom`], with the whole trace as text only with [`Spoortekst::Met`].
///
/// # Errors
///
/// As [`waarom`]: refused when no cell holds `id` or it is no decision, and
/// when taken again it does not come out as recorded.
pub fn waarom_met(
    corpus: &Corpus,
    cellen: &Cellen,
    id: &str,
    spoortekst: Spoortekst,
) -> Result<Waarom> {
    let (cell, sfeer) = cellen.voor(cellen.houder(id)?)?;
    waarom_in(corpus, cell, &sfeer, id, spoortekst)
}

/// What follows from the submission `id`, in the chronicle of any cell of
/// the case: the outputs of the article that established it and of the hooks
/// on it, such as the last day of the decision period (Awb 4:13). The
/// chronolexogram holds what was submitted; the cell computes these when
/// asked, in the law in force on the day it was recorded.
pub fn wat_volgt(corpus: &Corpus, cellen: &Cellen, id: &str) -> Result<Value> {
    let service = corpus.service()?;
    let houder = std::iter::once(&cellen.eigen)
        .chain(&cellen.andere)
        .find(|c| c.grams().iter().any(|g| g.id == id))
        .ok_or_else(|| Error::Refused(format!("no cell of this case holds '{id}'")))?;
    let uitvoer = if houder.recording_actor() == cellen.eigen.recording_actor() {
        cellen
            .eigen
            .submission_outputs(service, &cellen.sfeer(), id)?
    } else {
        let (cell, sfeer) = cellen.op(houder.recording_actor())?;
        cell.submission_outputs(service, &sfeer, id)?
    };
    Ok(json!(uitvoer))
}

/// [`waarom`] for the decision `id` of `cell`, with the other cells of
/// `sfeer`: the case's cell, or another cell of the case such as the court.
fn waarom_in(
    corpus: &Corpus,
    cell: &Cell,
    sfeer: &[&dyn SphereCell],
    id: &str,
    spoortekst: Spoortekst,
) -> Result<Waarom> {
    let service = corpus.service()?;
    // One replay gives both: taken again twice, the first trace would still
    // be in memory while the second is built.
    let (result, bevindingen) = cell.explain_with_findings(service, sfeer, id)?;
    let mut antwoorden = Vec::new();
    if let Some(root) = &result.trace {
        let gevraagd = beantwoord(root);
        for (node, begrip) in beantwoord_per_begrip(root) {
            let Some(answer) = &node.answer else {
                continue;
            };
            let waarde = node.result.as_ref().map(stored::to_stored).transpose()?;
            // The case's cell explains its own answers; another cell's
            // reasoning is its own (RFC-048).
            let keer = keer(&gevraagd, node).filter(|_| answer.answerer == cell.recording_actor());
            let mut antwoord = herkomst(answer);
            antwoord["begrip"] = json!(begrip);
            antwoord["keer"] = json!(keer);
            antwoord["waarde"] = json!(waarde);
            antwoorden.push(antwoord);
        }
    }
    Ok(Waarom {
        spoor: result
            .trace
            .as_ref()
            .filter(|_| spoortekst == Spoortekst::Met)
            .map(PathNode::render_box_drawing)
            .unwrap_or_default(),
        keten: keten(&result, cell.recording_actor())?,
        ingevuld: result.open_terms,
        antwoorden,
        bevindingen,
    })
}

/// One step of a decision, condensed from the engine's trace ([`keten`]).
/// A value is in the form the chronicle stores it; a value the engine could
/// not determine is `null`, with the facts it missed in `ontbreekt`.
#[derive(Debug, serde::Serialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Stap {
    /// An article runs: the one that decides, or one it calls. A call
    /// under which no article ran (a cached result) names the output it
    /// asked for instead (`uitvoer`), and `artikel` is empty.
    Artikel {
        wet: String,
        artikel: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        uitvoer: Option<String>,
        stappen: Vec<Stap>,
    },
    /// An article that grounds the act: it declares the act's kind
    /// (`wat` is `soort`) or its variant (`variant`), or it leads the act
    /// to its stage (`overgang`). `naam` is the kind, the variant as the
    /// engine names it (a variant of another regelwerk in full,
    /// `<$id>#<NAAM>`) or the stage.
    Grondslag {
        wat: &'static str,
        naam: String,
        wet: String,
        artikel: String,
    },
    /// A hook fires: an article that runs at a stage of the decision.
    Hook {
        wet: String,
        artikel: String,
        stappen: Vec<Stap>,
    },
    /// An output of the article that runs, and what it needed.
    Uitkomst {
        naam: String,
        waarde: Value,
        ontbreekt: Vec<String>,
        stappen: Vec<Stap>,
    },
    /// An open term, and who filled it (`ArticleResult::open_terms`). For
    /// the cell's answer, `keer` is how many times the decision asked the
    /// cell this term before, over the whole trace: the index into the
    /// answers of [`hoe_beantwoord`]. `stappen` are those of the regulation
    /// that filled it, only when the cell answered a term in it (the
    /// municipality's policy on the parkeerkaart asks the cell whether the
    /// applicant holds a valid card).
    Begrip {
        naam: String,
        wet: String,
        artikel: String,
        waarde: Value,
        ontbreekt: Vec<String>,
        ingevuld_door: Option<FilledBy>,
        #[serde(skip_serializing_if = "Option::is_none")]
        keer: Option<usize>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        stappen: Vec<Stap>,
    },
}

/// What condensing a trace needs besides the node: who filled each open
/// term, and the nodes where the cell answered one, in trace order.
struct Spoor<'a> {
    ingevuld: &'a [OpenTermFilled],
    beantwoord: Vec<&'a PathNode>,
    /// The case's cell: only its answers have an explanation here.
    eigen: &'a str,
}

/// The decision's trace condensed to the steps a reader follows: the
/// article that ran, per output what came out, and under it the open terms,
/// the articles called and the hooks fired. Resolving a variable and the
/// arithmetic leave no step; what is found under them belongs to the step
/// above. Under an open term nothing more: how a regulation or the cell
/// filled it is their own account, unless the cell answered a term in that
/// regulation; then its steps follow, down to that answer. A hook that determined nothing at the
/// decision leaves no step either; the full trace still has it.
pub fn keten<'a>(result: &'a ArticleResult, eigen: &'a str) -> Result<Vec<Stap>> {
    let Some(root) = &result.trace else {
        return Ok(Vec::new());
    };
    let spoor = Spoor {
        ingevuld: &result.open_terms,
        beantwoord: beantwoord(root),
        eigen,
    };
    Ok(vec![Stap::Artikel {
        wet: result.law_id.clone(),
        artikel: result.article_number.clone(),
        uitvoer: None,
        stappen: stappen_onder(root, &spoor)?,
    }])
}

fn stappen_onder(node: &PathNode, spoor: &Spoor<'_>) -> Result<Vec<Stap>> {
    let mut uit = Vec::new();
    for child in &node.children {
        uit.extend(stappen_van(child, spoor)?);
    }
    Ok(uit)
}

/// What a trace node gives: one step, or the steps under it.
fn stappen_van(node: &PathNode, spoor: &Spoor<'_>) -> Result<Vec<Stap>> {
    // How a cell came to its answer is its own account ([`hoe_beantwoord`]),
    // no step of the decision.
    if node.answer.is_some() {
        return Ok(Vec::new());
    }
    let stap = match node.node_type {
        PathNodeType::Article | PathNodeType::CrossLawReference => {
            // A ground of the act names its article on itself, not on an
            // output or hook below it.
            if let Some(grond) = grondslag(node) {
                return Ok(grond);
            }
            match waar(node) {
                Some((wet, artikel)) => Stap::Artikel {
                    wet,
                    artikel,
                    uitvoer: None,
                    stappen: stappen_onder(node, spoor)?,
                },
                // A call named `<law>#<output>` under which no article
                // ran: a cached result, or one that failed. A cached
                // result is a node of its own under the call, and leaves no
                // step besides the call's.
                None => match node.name.split_once('#') {
                    Some((wet, uitvoer)) => Stap::Artikel {
                        wet: wet.to_string(),
                        artikel: String::new(),
                        uitvoer: Some(uitvoer.to_string()),
                        stappen: stappen_onder(node, spoor)?,
                    },
                    // An article node that names no call, such as the
                    // marking of a construct the engine cannot translate:
                    // no step of its own.
                    None => return stappen_onder(node, spoor),
                },
            }
        }
        PathNodeType::HookResolution => {
            let (wet, artikel) = waar(node).unwrap_or_else(|| (node.name.clone(), String::new()));
            let stappen = stappen_onder(node, spoor)?;
            // A hook that fires at every stage of a submission also fires at
            // the decision, where the facts it reads (those of the
            // submission) are not passed. It determines nothing there, and
            // is left out: what it gave is in the submission's
            // chronolexogram.
            let niets = stappen
                .iter()
                .all(|s| matches!(s, Stap::Uitkomst { ontbreekt, .. } if !ontbreekt.is_empty()));
            if niets {
                return Ok(Vec::new());
            }
            Stap::Hook {
                wet,
                artikel,
                stappen,
            }
        }
        PathNodeType::Action => {
            let (waarde, ontbreekt) = uitkomst(node)?;
            Stap::Uitkomst {
                naam: node.name.clone(),
                waarde,
                ontbreekt,
                stappen: stappen_onder(node, spoor)?,
            }
        }
        PathNodeType::OpenTermResolution => {
            let (waarde, ontbreekt) = uitkomst(node)?;
            let (wet, artikel) = node
                .anchor
                .as_ref()
                .map(|a| {
                    (
                        a.law_id.clone().unwrap_or_default(),
                        a.article.clone().unwrap_or_default(),
                    )
                })
                .unwrap_or_default();
            let ingevuld_door = spoor
                .ingevuld
                .iter()
                .find(|f| f.term == node.name && f.law_id == wet && f.article == artikel)
                .map(|f| f.filled_by.clone());
            // The policy bound the term to the answer of one or more cells
            // (RFC-048): each answer has a node below this one. The
            // explanation is of the case's own cell, and only where its
            // answer counted (not silent).
            let antwoorden = antwoorden_van(node);
            let eigen_antwoord = antwoorden.iter().copied().find(|c| {
                c.answer.as_ref().is_some_and(|a| a.answerer == spoor.eigen)
                    && c.result.as_ref().is_some_and(|r| !r.is_null())
            });
            let keer = eigen_antwoord.and_then(|n| keer(&spoor.beantwoord, n));
            // The cell answered a term below this one, in the regulation that
            // filled it: the steps there lead to that answer.
            let onder = beantwoord(node).len() > antwoorden.len();
            let stappen = if onder {
                stappen_onder(node, spoor)?
            } else {
                Vec::new()
            };
            Stap::Begrip {
                naam: node.name.clone(),
                wet,
                artikel,
                waarde,
                ontbreekt,
                ingevuld_door,
                keer,
                stappen,
            }
        }
        _ => return stappen_onder(node, spoor),
    };
    Ok(vec![stap])
}

/// The ground of an act the engine traced ([`regelrecht_engine::trace::ACT_KIND_GROUND`]):
/// a childless article node named after what it grounds, anchored at the
/// article that does. `None` for any other node; no step for a ground whose
/// article the engine could not anchor, rather than one read from its name.
fn grondslag(node: &PathNode) -> Option<Vec<Stap>> {
    use regelrecht_engine::trace::{ACT_KIND_GROUND, ACT_VARIANT_GROUND, TRANSITION_GROUND};
    if !node.children.is_empty() {
        return None;
    }
    let (wat, naam) = [
        (ACT_KIND_GROUND, "soort"),
        (ACT_VARIANT_GROUND, "variant"),
        (TRANSITION_GROUND, "overgang"),
    ]
    .into_iter()
    .find_map(|(prefix, wat)| {
        let naam = node.name.strip_prefix(prefix)?.strip_prefix(' ')?;
        Some((wat, naam))
    })?;
    let stap = node.anchor.as_ref().and_then(|anker| {
        Some(Stap::Grondslag {
            wat,
            naam: naam.to_string(),
            wet: anker.law_id.clone()?,
            artikel: anker.article.clone()?,
        })
    });
    Some(stap.into_iter().collect())
}

/// The law and article an article step runs: where the engine was at the
/// first output or hook under it. Resolving the parameters of a call
/// happens where the caller is, so those steps do not count, and neither
/// does a call nested in them. `None` when no article ran under it.
fn waar(node: &PathNode) -> Option<(String, String)> {
    fn eerste(node: &PathNode) -> Option<(String, String)> {
        node.children.iter().find_map(|c| match c.node_type {
            PathNodeType::Action | PathNodeType::HookResolution => c
                .anchor
                .as_ref()
                .and_then(|a| Some((a.law_id.clone()?, a.article.clone()?))),
            PathNodeType::Article | PathNodeType::CrossLawReference | PathNodeType::Cached => None,
            _ => eerste(c),
        })
    }
    eerste(node)
}

/// What a step came to, as stored, and the facts it missed when the engine
/// could not determine it.
fn uitkomst(node: &PathNode) -> Result<(Value, Vec<String>)> {
    match &node.result {
        Some(v) if v.is_unknown() => Ok((
            Value::Null,
            v.missing_facts().iter().map(|m| m.name.clone()).collect(),
        )),
        Some(v) => Ok((stored::to_stored(v)?, Vec::new())),
        None => Ok((Value::Null, Vec::new())),
    }
}

/// One action in the log: a chronolexogram as the cell recorded it. Its
/// reason is what it refers to (`refers_to`); `leidde_tot` are the later
/// ones that refer to it. A new decision in the place of a revoked one is a
/// decision of its own that refers to the decision on the objection that
/// took it, and an announcement refers to the decision it makes known. For
/// a decision, why it came out so ([`waarom`]), from the decision taken
/// again.
#[derive(Debug, serde::Serialize)]
pub struct Handeling {
    pub gram: Gram,
    pub leidde_tot: Vec<String>,
    pub waarom: Option<Waarom>,
}

/// The log of the case, newest first: every chronolexogram of the case's
/// cell as an action ([`Handeling`]), and the executograms of the other
/// cells of the sphere, such as a registration by the Chamber of Commerce
/// or an examination by the GGD (RFC-051). They are facts the
/// decisions read through the answers of those cells. The other cells'
/// decisions stay out: why they came out so, is their own reasoning. Nothing
/// of it is stored apart from the chronicles; a refused step recorded
/// nothing, so it is not in the log. The chronicles are merged by the day
/// each chronolexogram was recorded on, each in its own order.
pub fn logboek(corpus: &Corpus, cell: &Cellen) -> Result<Vec<Handeling>> {
    let service = corpus.service()?;
    let grams = cell.grams();
    // The other cells' facts first, then the case's own steps, and a
    // stable sort by day: on one day a fact of another cell counts as
    // earlier than a step of the case's cell, which may have read it, and
    // each cell keeps the order it recorded in. Newest first, as the log
    // shows it, puts the case's own step of that day above the fact.
    let mut alle: Vec<&Gram> = Vec::new();
    for andere in &cell.andere {
        alle.extend(andere.grams().iter().filter(|g| g.is_fact()));
    }
    alle.extend(grams.iter());
    alle.sort_by_key(|g| g.recorded_on);
    let mut uit = Vec::new();
    for gram in alle.into_iter().rev() {
        let leidde_tot = grams
            .iter()
            .filter(|g| g.refers_to.as_deref() == Some(gram.id.as_str()))
            .map(|g| g.id.clone())
            .collect();
        let waarom = if crate::stand::is_besluit(service, gram)? {
            Some(waarom(corpus, cell, &gram.id)?)
        } else {
            None
        };
        uit.push(Handeling {
            gram: gram.clone(),
            leidde_tot,
            waarom,
        });
    }
    Ok(uit)
}

/// The reductions the catalogues of `cells` name, each once, as `law`
/// finds them by `$id`: the corpus holds them with their cells (RFC-048).
/// A reduction it does not find is left out.
pub(crate) fn reducties_in<'l>(
    law: &dyn Fn(&str) -> Option<&'l regelrecht_engine::ArticleBasedLaw>,
    cells: &[&Cell],
) -> Vec<(String, &'l regelrecht_engine::ArticleBasedLaw)> {
    let mut uit: Vec<(String, &regelrecht_engine::ArticleBasedLaw)> = Vec::new();
    for id in cells.iter().flat_map(|cell| cell.answers().values()) {
        if uit.iter().any(|(gezien, _)| gezien == id) {
            continue;
        }
        if let Some(found) = law(id) {
            uit.push((id.clone(), found));
        }
    }
    uit
}

/// What `reduction` reads from other rulework (`source.regulation` with
/// `output`), and what a step of its projection calls: per input the
/// regelwerk and the output.
fn leest_uit(reduction: &regelrecht_engine::ArticleBasedLaw) -> Vec<(String, String)> {
    // A step of a projection (schema v0.8.14) calls a law as an input does.
    let steps = reduction
        .articles
        .iter()
        .filter_map(|a| a.machine_readable.as_ref()?.projection.as_ref())
        .flat_map(|p| &p.steps)
        .flat_map(|step| &step.input);
    reduction
        .articles
        .iter()
        .flat_map(|a| a.get_inputs())
        .chain(steps)
        .filter_map(|i| i.source.as_ref())
        .filter_map(|s| Some((s.regulation.clone()?, s.output.clone()?)))
        .collect()
}

/// The articles that `reduction` calls for a norm (RFC-048), also through
/// the aggregates it reads: per regelwerk of
/// `UITVOERINGSBELEID` or `REDUCTIE` it reads with `source.regulation`, the
/// articles that give the output it reads ([`artikelen_voor`]), with that
/// regelwerk. Any called reduction counts, of the cell or of no cell, such
/// as that of the Awb. Each article once.
pub(crate) fn beleid_van<'s>(
    service: &'s LawExecutionService,
    reduction: &regelrecht_engine::ArticleBasedLaw,
) -> Vec<(
    &'s regelrecht_engine::ArticleBasedLaw,
    &'s regelrecht_engine::Article,
)> {
    let mut uit: Vec<(
        &'s regelrecht_engine::ArticleBasedLaw,
        &'s regelrecht_engine::Article,
    )> = Vec::new();
    // The aggregates the reduction reads (`source.projections`, schema
    // v0.8.17) call laws in their steps too.
    let aggregaten = reduction
        .articles
        .iter()
        .flat_map(|a| a.get_inputs())
        .filter_map(|i| i.source.as_ref()?.projections.as_deref())
        .filter_map(|reference| {
            let (id, _) = regelrecht_law_model::split_projections(reference);
            service.resolver().get_law(id)
        })
        .flat_map(leest_uit);
    let gelezen: Vec<(String, String)> =
        leest_uit(reduction).into_iter().chain(aggregaten).collect();
    for (regelwerk, output) in gelezen {
        let Some(law) = service.resolver().get_law(&regelwerk).filter(|law| {
            matches!(
                law.regulatory_layer,
                regelrecht_engine::RegulatoryLayer::Uitvoeringsbeleid
                    | regelrecht_engine::RegulatoryLayer::Reductie
            )
        }) else {
            continue;
        };
        for article in artikelen_voor(law, &output) {
            if !uit
                .iter()
                .any(|(l, a)| l.id == law.id && a.number == article.number)
            {
                uit.push((law, article));
            }
        }
    }
    uit
}

/// The article of `law` that gives `output`, then the articles of `law` it
/// reads in turn (`source.output` without `regulation`), each once, in the
/// order they are reached.
fn artikelen_voor<'l>(
    law: &'l regelrecht_engine::ArticleBasedLaw,
    output: &str,
) -> Vec<&'l regelrecht_engine::Article> {
    let mut uit: Vec<&regelrecht_engine::Article> = Vec::new();
    let mut te_doen = vec![output.to_string()];
    while let Some(output) = te_doen.pop() {
        let Some(article) = law
            .articles
            .iter()
            .find(|a| a.get_outputs().iter().any(|o| o.name == output))
        else {
            continue;
        };
        if uit.iter().any(|a| a.number == article.number) {
            continue;
        }
        uit.push(article);
        let eigen: Vec<String> = article
            .get_inputs()
            .iter()
            .filter_map(|i| i.source.as_ref())
            .filter(|s| s.regulation.is_none())
            .filter_map(|s| s.output.clone())
            .collect();
        te_doen.extend(eigen.into_iter().rev());
    }
    uit
}

/// The version of the reduction `id` in `service` valid from `valid_from`,
/// or its newest without one.
fn versies_van<'s>(
    service: &'s LawExecutionService,
    id: &str,
    valid_from: Option<&str>,
) -> Vec<&'s regelrecht_engine::ArticleBasedLaw> {
    let day = valid_from.and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok());
    let law = match day {
        Some(day) => service.resolver().get_law_for_date(id, Some(day)),
        None => service.resolver().get_law(id),
    };
    law.into_iter()
        .filter(|l| valid_from.is_none_or(|v| l.valid_from.as_deref() == Some(v)))
        .collect()
}

/// The output names of the version of the reduction `id` of the cell that
/// is valid from `valid_from`, as written, and those of the articles of
/// policy it calls for a norm (RFC-048).
fn uitvoer_van(service: &LawExecutionService, id: &str, valid_from: Option<&str>) -> Vec<String> {
    let mut namen = Vec::new();
    for reduction in versies_van(service, id, valid_from) {
        let beleid = beleid_van(service, reduction);
        for article in reduction
            .articles
            .iter()
            .chain(beleid.iter().map(|(_, a)| *a))
        {
            for output in article.get_outputs() {
                if !namen.contains(&output.name) {
                    namen.push(output.name.clone());
                }
            }
        }
    }
    namen
}

/// The inputs of the version of the reduction `id` valid from `valid_from`
/// and of the articles of policy it calls for a norm, that come from other
/// rulework (`source.regulation`): per input its name, the regelwerk and the
/// output it reads. The reduction's own reading of the policy is left out:
/// the policy is named apart ([`beleid_van`]).
fn uit_regelgeving(
    service: &LawExecutionService,
    id: &str,
    valid_from: Option<&str>,
) -> Vec<(String, String, String)> {
    let mut uit = Vec::new();
    for reduction in versies_van(service, id, valid_from) {
        let beleid = beleid_van(service, reduction);
        let articles = reduction
            .articles
            .iter()
            .chain(beleid.iter().map(|(_, a)| *a));
        for input in articles.flat_map(|a| a.get_inputs()) {
            let Some(source) = input.source.as_ref() else {
                continue;
            };
            if let (Some(regelwerk), Some(output)) = (&source.regulation, &source.output) {
                if beleid.iter().any(|(b, _)| &b.id == regelwerk) {
                    continue;
                }
                uit.push((input.name.clone(), regelwerk.clone(), output.clone()));
            }
        }
    }
    uit
}

/// The value of the input `naam` in the trace under `node`: where the
/// engine resolved it by calling `aanroep` (`<regelwerk>#<output>`), the
/// first value `output` came to under that call. Two inputs may read one
/// output with other parameters (this summer and the one before), so the
/// call is found under the input's own resolution.
fn invoerwaarde<'a>(
    node: &'a PathNode,
    naam: &str,
    aanroep: &str,
    output: &str,
) -> Option<&'a regelrecht_engine::Value> {
    fn onder<'a>(node: &'a PathNode, pred: &dyn Fn(&PathNode) -> bool) -> Option<&'a PathNode> {
        if pred(node) {
            return Some(node);
        }
        node.children.iter().find_map(|c| onder(c, pred))
    }
    let resolutie = onder(node, &|n| {
        n.node_type == PathNodeType::Resolve
            && n.name.eq_ignore_ascii_case(naam)
            && onder(n, &|c| c.name == aanroep).is_some()
    })?;
    let call = onder(resolutie, &|c| c.name == aanroep)?;
    // A call the engine had made before with the same parameters has a
    // cached node, named as the call, in place of the article's output.
    onder(call, &|c| {
        c.result.is_some()
            && (c.name == output || (c.node_type == PathNodeType::Cached && c.name == aanroep))
    })?
    .result
    .as_ref()
}

/// The first value the trace under `node` gives each of `namen`.
fn eerste_waarden(node: &PathNode, namen: &[String], uit: &mut Map<String, Value>) -> Result<()> {
    if let Some(waarde) = &node.result
        && namen.contains(&node.name)
        && !uit.contains_key(&node.name)
    {
        uit.insert(node.name.clone(), stored::to_stored(waarde)?);
    }
    for child in &node.children {
        eerste_waarden(child, namen, uit)?;
    }
    Ok(())
}

/// How the cell came to its answer `antwoord` (its name in the catalogue,
/// RFC-048) in the decision `id` ([`Cell::explain_answer`]): per time the
/// decision asked it, the reduction and its version, what its outputs came to (the
/// answer, and an output it computes on the way, such as the revoked
/// decisions), what it read from other rulework (such as the region of the
/// school from the regeling), the answers the cell gave within it (such
/// as where the school is established), and its own trace.
pub fn hoe_beantwoord(corpus: &Corpus, cell: &Cellen, id: &str, antwoord: &str) -> Result<Value> {
    let service = corpus.service()?;
    let mut uit = Vec::new();
    // Per nested answer, how many times the explanations before this one
    // asked it. `keer` indexes the cell's explanations of that answer, which
    // count every time the decision asked it; this assumes it is asked only
    // inside the reductions for `antwoord`, as the answers on where the
    // school is established are now.
    let mut eerder: BTreeMap<String, usize> = Default::default();
    for result in cell.explain_answer(service, &cell.sfeer(), id, antwoord)? {
        let mut uitvoer = Map::new();
        let mut gelezen = Vec::new();
        if let Some(root) = &result.trace {
            let versie = result.regulation_valid_from.as_deref();
            let namen = uitvoer_van(service, &result.law_id, versie);
            eerste_waarden(root, &namen, &mut uitvoer)?;
            // What it read from other rulework, such as the region of the
            // school from the regeling: per input the value its call gave.
            for (naam, regelwerk, output) in uit_regelgeving(service, &result.law_id, versie) {
                let aanroep = format!("{regelwerk}#{output}");
                let waarde = invoerwaarde(root, &naam, &aanroep, &output)
                    .map(stored::to_stored)
                    .transpose()?;
                gelezen.push(json!({
                    "naam": naam,
                    "regelwerk": regelwerk,
                    "waarde": waarde,
                }));
            }
        }
        for (naam, waarde) in &result.outputs {
            uitvoer.insert(naam.clone(), stored::to_stored(waarde)?);
        }
        // Where the reduction called rulework whose open term a policy binds
        // to an answer of the cell, such as the regeling asking where the
        // school is established: per answer the term, the answer, its value
        // and the reduction, and `keer`, the index into the explanations of
        // that answer.
        let mut genest = Vec::new();
        if let Some(root) = &result.trace {
            let gevraagd = beantwoord(root);
            for (node, begrip_daar) in beantwoord_per_begrip(root) {
                let Some(answer) = &node.answer else {
                    continue;
                };
                let vooraf = eerder.get(&node.name).copied().unwrap_or(0);
                genest.push(json!({
                    "begrip": begrip_daar,
                    "antwoord": answer.answer,
                    "keer": keer(&gevraagd, node).map(|k| k + vooraf),
                    "waarde": node.result.as_ref().map(stored::to_stored).transpose()?,
                    "reductie": answer.law_id,
                    "geldig_vanaf": answer.valid_from,
                }));
            }
            for node in gevraagd {
                *eerder.entry(node.name.clone()).or_default() += 1;
            }
        }
        uit.push(json!({
            "reductie": result.law_id,
            "geldig_vanaf": result.regulation_valid_from,
            "uitvoer": uitvoer,
            "uit_regelgeving": gelezen,
            "antwoorden": genest,
            "spoor": result
                .trace
                .as_ref()
                .map(PathNode::render_box_drawing)
                .unwrap_or_default(),
        }));
    }
    Ok(json!({ "besluit": id, "antwoord": antwoord, "antwoorden": uit }))
}

/// A decision, and why it came out so: the one record the cell keeps, the
/// decisions it took in turn and holds as its values (`in_de_plaats`), the
/// findings the engine reported as asked by no article and that were left
/// out (`niet_gevraagd`), and the explanation ([`waarom`]).
#[derive(Debug, serde::Serialize)]
pub struct Besluit {
    pub besluit: Gram,
    /// Its announcement, a record of its own that refers to it (Awb 3:40,
    /// RFC-062), where its procedure records one: the poc announces a
    /// decision on the day it is taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bekendmaking: Option<Gram>,
    /// Per output of type `decision` that holds a decision: that decision,
    /// with the day of the decision that holds it, as a decision of its own
    /// would have. Such as the new decision a decision on objection puts in
    /// the place of the revoked one (Awb 7:11 lid 2): which output that is,
    /// the law says by its type, not the harness by its name.
    pub in_de_plaats: Map<String, Value>,
    pub niet_gevraagd: Vec<String>,
    /// Why it came out so. [`record`] gives it unless the decision was
    /// taken without ([`Uitleg::Zonder`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waarom: Option<Waarom>,
}

/// Whether a decision is taken with why it came out so ([`Waarom`]).
/// Explaining takes the decision again with the engine's trace, which holds
/// every article it ran and what each read: for a large case many times the
/// memory and time of the decision itself. A preview that only shows the
/// outcome goes without; the explanation is asked for on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uitleg {
    /// Without why.
    Zonder,
    /// With why, without the whole trace as text ([`Waarom::spoor`]): the
    /// chain says the same in steps.
    Met,
    /// With why and the whole trace as text, as the poc shows it.
    MetSpoor,
}

/// Decide on the submission `op` under `law_id#article`, after `after` when
/// it is given ([`Cell::decide_after`]), with what the deciding authority
/// gives: the cell splits it into what it supplies and its findings, as the
/// decision asks them ([`decision::DecisionShape::split`]).
#[allow(clippy::too_many_arguments)]
fn decide(
    cell: &mut Cell,
    service: &LawExecutionService,
    sfeer: &[&dyn SphereCell],
    law_id: &str,
    article: &str,
    op: &str,
    after: Option<&str>,
    gegeven: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Vec<Gram>> {
    let shape = decision::derive(service, law_id, article, on)?;
    let (gegeven, bekendmaking) = shape.split_announcement(gegeven);
    // Checked before the decision is recorded: a decision whose announcement
    // the cell refuses would stay in the chronicle and never count.
    shape.refuse_announcement_supplied(&bekendmaking, on, on)?;
    let (supplied, findings) = shape.split(&gegeven);
    let mut grams = match after {
        None => cell.decide(
            service, sfeer, law_id, article, op, &supplied, &findings, on,
        )?,
        Some(after) => cell.decide_after(
            service, sfeer, law_id, article, op, after, &supplied, &findings, on,
        )?,
    };
    bekendmaken(cell, service, sfeer, &shape, &mut grams, &bekendmaking, on)?;
    Ok(grams)
}

/// Announce the decision first in `grams` on the day it is taken, where
/// its procedure records the announcement apart ([`Cell::announce`]), and
/// add the announcement to `grams`. The poc announces on the same day.
fn bekendmaken(
    cell: &mut Cell,
    service: &LawExecutionService,
    sfeer: &[&dyn SphereCell],
    shape: &decision::DecisionShape,
    grams: &mut Vec<Gram>,
    gegeven: &Map<String, Value>,
    on: NaiveDate,
) -> Result<()> {
    if shape.announcement.is_none() {
        return Ok(());
    }
    let Some(besluit) = grams.first() else {
        return Ok(());
    };
    let bekendmaking = cell.announce(service, sfeer, &besluit.id, gegeven, on)?;
    grams.push(bekendmaking);
    Ok(())
}

/// The cell that holds the submission `op` decides on it, under the article
/// whose decision it asks for ([`Corpus::gevraagd`]), after `na` when given
/// ([`Cell::decide_after`]): once more, after a later record that refers to
/// the last decision on it, such as the receipt of a judgment that annulled
/// that decision. `bevindingen` is what the authority gives, and `uitleg`
/// says whether why the decision came out so comes with it; the decision is
/// the same either way.
///
/// For another cell than the case's own, a finding the engine reports as
/// asked by no article is left out and named under `niet_gevraagd`: its
/// form asks the findings of every article its decision may read, and of
/// the decisions of the case's cell it may take anew ([`besluit_vorm`]),
/// while the decision reads some only in some cases, as Awb 8:70 reads 8:72
/// only for a well-founded appeal. The form of the case's own cell asks
/// only what its deciding article asks, so there such a finding is the
/// authority's mistake, and the cell refuses it. Any refusal records
/// nothing.
///
/// # Errors
///
/// Refused when no cell holds `op` or it is no submission of this case, and
/// whatever the cell refuses ([`Cell::decide`], [`Cell::decide_after`]).
fn record_as_decision(
    corpus: &Corpus,
    cellen: &mut Cellen,
    op: &str,
    na: Option<&str>,
    bevindingen: &Map<String, Value>,
    on: NaiveDate,
    uitleg: Uitleg,
) -> Result<Besluit> {
    let (law, article) = corpus.gevraagd(cellen, op)?;
    let cel = cellen.houder(op)?.to_string();
    let laat_weg = cel != cellen.eigen.recording_actor();
    let mut gegeven = bevindingen.clone();
    let besluit = loop {
        let (cell, sfeer) = cellen.splits_voor(&cel)?;
        let genomen = decide(
            cell,
            corpus.service()?,
            &sfeer,
            law,
            article,
            op,
            na,
            &gegeven,
            on,
        );
        match genomen {
            Ok(genomen) => {
                systeemfeiten_vastleggen(corpus.service()?, cellen, &cel, on)?;
                let mut genomen = genomen.into_iter();
                let besluit = genomen.next().ok_or_else(|| {
                    Error::Refused(format!("the cell recorded no decision on '{op}'"))
                })?;
                // Its announcement, apart from a decision it took in turn.
                let bekendmaking = genomen.find(|g| {
                    g.refers_to.as_deref() == Some(besluit.id.as_str()) && g.basis == besluit.basis
                });
                break (besluit, bekendmaking);
            }
            Err(Error::Engine(EngineError::FindingsNotAsked { findings })) if laat_weg => {
                let voor = gegeven.len();
                for k in &findings {
                    gegeven.remove(k);
                }
                if gegeven.len() == voor {
                    return Err(Error::Engine(EngineError::FindingsNotAsked { findings }));
                }
            }
            Err(e) => return Err(e),
        }
    };
    let niet_gevraagd = bevindingen
        .keys()
        .filter(|k| !gegeven.contains_key(*k))
        .cloned()
        .collect();
    let (besluit, bekendmaking) = besluit;
    let in_de_plaats = in_de_plaats(corpus.service()?, &besluit)?;
    let waarom = match uitleg {
        Uitleg::Zonder => None,
        Uitleg::Met => Some(waarom_met(corpus, cellen, &besluit.id, Spoortekst::Zonder)?),
        Uitleg::MetSpoor => Some(waarom_met(corpus, cellen, &besluit.id, Spoortekst::Met)?),
    };
    Ok(Besluit {
        besluit,
        bekendmaking,
        in_de_plaats,
        niet_gevraagd,
        waarom,
    })
}

/// The decisions `besluit` took in turn: per output its article declares of
/// type `decision`, the decision it holds, with the day of `besluit`. The
/// cell records each also as a decision of its own (`Cell::decide`).
pub(crate) fn in_de_plaats(
    service: &LawExecutionService,
    besluit: &Gram,
) -> Result<Map<String, Value>> {
    let (law, article) = basis(&besluit.basis)?;
    let Some(artikel) = service
        .resolver()
        .get_law_for_date(law, Some(besluit.recorded_on))
        .and_then(|l| l.find_article_by_number(article))
    else {
        return Ok(Map::new());
    };
    let mut uit = Map::new();
    for output in artikel
        .get_outputs()
        .iter()
        .filter(|o| o.output_type == ParameterType::Decision)
    {
        if let Some(Value::Object(waarde)) = besluit.outputs.get(&output.name) {
            let mut genomen = waarde.clone();
            genomen.insert("recorded_on".into(), json!(besluit.recorded_on));
            uit.insert(output.name.clone(), Value::Object(genomen));
        }
    }
    Ok(uit)
}

/// The cell `cel` takes the decision of `artikel` ex officio, on no
/// submission (schema v0.8.17), about the record `over` when given, such as
/// the decision a withdrawal withdraws ([`Cell::decide_ex_officio`]).
/// Which articles a cell takes ex officio follows from the law
/// ([`crate::casus::Ambtshalve`]). `gegeven` is what the authority gives,
/// split as for any decision. Where the decision revokes the record a
/// parameter names (`effects`, `revokes`) and the authority leaves that
/// parameter out, it is `over`: the cell refuses an effect on a record the
/// decision is not about anyway.
///
/// # Errors
///
/// Refused when no cell of the case takes `artikel` ex officio, and whatever
/// the cell refuses ([`Cell::decide_ex_officio`]).
fn record_as_ex_officio(
    corpus: &Corpus,
    cellen: &mut Cellen,
    artikel: &str,
    over: Option<&str>,
    gegeven: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Gram> {
    let cel = corpus
        .afleiding
        .ambtshalve
        .iter()
        .find(|a| a.artikel == artikel)
        .ok_or_else(|| {
            Error::Refused(format!(
                "no cell of the case '{}' takes the decision of {artikel} ex officio",
                corpus.casus.id
            ))
        })?
        .cel
        .clone();
    let (law, article) = basis(artikel)?;
    let service = corpus.service()?;
    let mut gegeven = gegeven.clone();
    if let Some(over) = over {
        for parameter in herroept(service, law, article, on)? {
            gegeven.entry(parameter).or_insert_with(|| json!(over));
        }
    }
    let shape = decision::derive_ex_officio(service, law, article, on)?;
    let (gegeven, bekendmaking) = shape.split_announcement(&gegeven);
    shape.refuse_announcement_supplied(&bekendmaking, on, on)?;
    let (supplied, findings) = shape.split(&gegeven);
    let (cell, sfeer) = cellen.splits_voor(&cel)?;
    let mut grams = cell.decide_ex_officio(
        service, &sfeer, law, article, over, &supplied, &findings, on,
    )?;
    bekendmaken(cell, service, &sfeer, &shape, &mut grams, &bekendmaking, on)?;
    let besluit = grams.remove(0);
    systeemfeiten_vastleggen(service, cellen, &cel, on)?;
    Ok(besluit)
}

/// The parameters whose record the decision of `law#article` revokes
/// (`effects`, `revokes`), in the law in force on `on`.
fn herroept(
    service: &LawExecutionService,
    law: &str,
    article: &str,
    on: NaiveDate,
) -> Result<Vec<String>> {
    let Some(a) = service
        .resolver()
        .get_law_for_date(law, Some(on))
        .and_then(|l| l.find_article_by_number(article))
    else {
        return Ok(Vec::new());
    };
    Ok(service
        .article_roles(law, a, Some(on))?
        .concluding()
        .map(|d| {
            d.effects()
                .iter()
                .map(|e| e.revoked().to_string())
                .collect()
        })
        .unwrap_or_default())
}

/// Before the cell that holds the submission `op` decides on it, after `na`
/// when given: what the decision would come to with what the authority
/// judges on the deciding article itself and nothing anew, taken on a copy
/// of the cells, so the law decides it and nothing is kept. Its fields
/// (`velden`, such as whether an objection came in time, Awb 6:9) and
/// outputs (`uitvoer`, such as whether it is admissible, 7:11).
///
/// `oordeel` holds what the authority gives; only its findings on the open
/// terms of the deciding article itself are taken (for Awb 7:11, whether
/// the objector is an interested party and was not at fault, 1:2 and 6:11),
/// the rest is left out here. Also when `op` was decided on before: a
/// decision taken again records its own judgements, and the cell refuses it
/// without one.
///
/// Where `op` refers to a decision in the same chronicle (`verwezen`, with
/// its article as `verwezen_basis`), and that decision read it anew
/// (`leest_opnieuw`), as the decision on an admissible objection
/// reconsiders the contested decision, the findings that decision used are
/// what the authority can find anew (`bevindingen`), each with what it
/// found then ([`opnieuw_te_vinden`]). Whether it does, the trace says: the
/// decision called the article of the decision `op` refers to. A term the
/// cell answered is none of them.
///
/// # Errors
///
/// As [`record`]: the trial is that decision, on a copy, so the cell
/// refuses it for a finding of the deciding article that `oordeel` leaves
/// out.
pub fn voor_beslissen(
    corpus: &Corpus,
    cellen: &Cellen,
    op: &str,
    na: Option<&str>,
    oordeel: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Value> {
    let (law, article) = corpus.gevraagd(cellen, op)?;
    let cel = cellen.houder(op)?.to_string();
    let service = corpus.service()?;
    let shape = decision::derive(service, law, article, on)?;
    let (beslisser, _) = cellen.voor(&cel)?;
    // A decision taken again records judgements of its own: the earlier
    // one on `op` may be annulled for just those.
    let eigen: Map<String, Value> = eigen_oordelen(&shape, beslisser.authority())
        .filter_map(|t| oordeel.get(&t.id).map(|v| (t.id.clone(), v.clone())))
        .collect();
    let mut proef = cellen.sandbox();
    let toets = {
        let (cell, sfeer) = proef.splits_voor(&cel)?;
        decide(
            cell,
            corpus.service()?,
            &sfeer,
            law,
            article,
            op,
            na,
            &eigen,
            on,
        )?
        .remove(0)
    };
    let verwezen = verwezen_besluit(cellen, &cel, op)?;
    let leest_opnieuw = match verwezen {
        Some(v) => {
            let (cell, sfeer) = proef.voor(&cel)?;
            let result = cell.explain(corpus.service()?, &sfeer, &toets.id)?;
            let gezocht = basis(&v.basis)?;
            result.trace.as_ref().is_some_and(|t| roept(t, gezocht))
        }
        None => false,
    };
    let bevindingen = match verwezen {
        Some(v) if leest_opnieuw => {
            let (cell, sfeer) = cellen.voor(&cel)?;
            opnieuw_te_vinden(corpus, cell, &sfeer, v)?
        }
        _ => Vec::new(),
    };
    Ok(json!({
        "op": op,
        "verwezen": verwezen.map(|v| v.id.clone()),
        "verwezen_basis": verwezen.map(|v| v.basis.clone()),
        "velden": toets.fields,
        "uitvoer": toets.outputs,
        "leest_opnieuw": leest_opnieuw,
        "bevindingen": bevindingen,
    }))
}

/// The cell that holds the submission `op` decides on it, after `na` when
/// given, in the two steps the page takes ([`voor_beslissen`], then
/// [`record`]). The authority judges every open term of the deciding
/// article itself, with its value in `gegeven` and `false` where `gegeven`
/// has none or `null`: a switch left off says no, so a late objection never
/// turns excused by silence. The rest of `gegeven` goes in, except when `op`
/// refers to a decision that the decision does not read anew (`verwezen`
/// without `leest_opnieuw`), as for an objection that is not admissible:
/// then there is nothing to find anew. The answer is that of [`record`],
/// with the check under `toets`.
///
/// This mirrors `toets` and `beslisOpBezwaar` in
/// `frontend/src/components/BestuursorgaanTab.vue`, which make the same two
/// calls through the WASM API; a change to one is a change to the other.
/// The scenario test plays a decision on a submission through this
/// function, so a source that plays its scenarios needs no copy of it.
///
/// # Errors
///
/// As [`voor_beslissen`] and [`record`].
pub fn toetsen_en_beslissen(
    corpus: &Corpus,
    cellen: &mut Cellen,
    op: &str,
    na: Option<&str>,
    gegeven: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Value> {
    let (law, article) = corpus.gevraagd(cellen, op)?;
    let cel = cellen.houder(op)?.to_string();
    let service = corpus.service()?;
    let shape = decision::derive(service, law, article, on)?;
    let (beslisser, _) = cellen.voor(&cel)?;
    let oordelen: Map<String, Value> = eigen_oordelen(&shape, beslisser.authority())
        .map(|t| {
            let waarde = gegeven
                .get(&t.id)
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or(json!(false));
            (t.id.clone(), waarde)
        })
        .collect();
    let toets = voor_beslissen(corpus, cellen, op, na, &oordelen, on)?;
    let niets_opnieuw = !toets["verwezen"].is_null() && toets["leest_opnieuw"] != json!(true);
    let mut bevindingen = if niets_opnieuw {
        Map::new()
    } else {
        gegeven.clone()
    };
    bevindingen.extend(oordelen);
    let decision = record_as_decision(corpus, cellen, op, na, &bevindingen, on, Uitleg::MetSpoor)?;
    let mut genomen = serde_json::to_value(&decision).map_err(|e| Error::Setup(e.to_string()))?;
    genomen["toets"] = toets;
    Ok(genomen)
}

/// Whether the trace under `node` calls the article `(law, article)` of
/// another law, as a decision on objection calls the article of the
/// contested decision anew.
fn roept(node: &PathNode, (law, article): (&str, &str)) -> bool {
    let hier = matches!(node.node_type, PathNodeType::CrossLawReference)
        && waar(node).is_some_and(|(l, a)| l == law && a == article);
    hier || node.children.iter().any(|c| roept(c, (law, article)))
}

/// The decision the submission `op` in the chronicle of `cel` refers to, if
/// it refers to one there (`refers_to`); a copy of another cell's decision
/// it holds as `received` is none.
fn verwezen_besluit<'c>(cellen: &'c Cellen, cel: &str, op: &str) -> Result<Option<&'c Gram>> {
    let (cell, _) = cellen.voor(cel)?;
    let ingediend = cellen.gram(op)?;
    Ok(ingediend
        .refers_to
        .as_deref()
        .and_then(|id| cell.grams().iter().find(|g| g.id == id)))
}

/// The names of the findings the authority can give anew on the submission
/// `op` ([`opnieuw_te_vinden`]) for a preview with `bevindingen`: those of
/// the decision `op` refers to. Without any finding there is nothing to
/// pass on, and that decision is not looked up.
fn opnieuw_gevraagd(
    corpus: &Corpus,
    cellen: &Cellen,
    op: &str,
    bevindingen: &Map<String, Value>,
) -> Result<Vec<String>> {
    if bevindingen.is_empty() {
        return Ok(Vec::new());
    }
    let cel = cellen.houder(op)?.to_string();
    let Some(verwezen) = verwezen_besluit(cellen, &cel, op)? else {
        return Ok(Vec::new());
    };
    let (cell, sfeer) = cellen.voor(&cel)?;
    Ok(opnieuw_te_vinden(corpus, cell, &sfeer, verwezen)?
        .iter()
        .filter_map(|v| v["naam"].as_str().map(str::to_string))
        .collect())
}

/// What the authority of `cell` can find anew on a submission against
/// `bestreden`: the findings that decision used ([`Cell::findings`]), each
/// with what the authority found then (`eerder`).
fn opnieuw_te_vinden(
    corpus: &Corpus,
    cell: &Cell,
    sfeer: &[&dyn SphereCell],
    bestreden: &Gram,
) -> Result<Vec<Value>> {
    let (law_id, article) = basis(&bestreden.basis)?;
    let service = corpus.service()?;
    let shape = decision::derive(service, law_id, article, bestreden.recorded_on)?;
    let mut bevindingen = Vec::new();
    for naam in cell.findings(service, sfeer, &bestreden.id)? {
        let Some(term) = shape.finding(&naam, cell.authority()) else {
            continue;
        };
        let mut v = veld(&decision::finding_field(term));
        v["eerder"] = bestreden.fields.get(&naam).cloned().unwrap_or(Value::Null);
        bevindingen.push(v);
    }
    Ok(bevindingen)
}

/// A preview of a decision ([`voorvertoning`]): what it would come
/// to, or the cell's refusal, and the terms the authority must judge
/// because a policy leaves them to it for this case.
#[derive(Debug, serde::Serialize)]
pub struct Voorvertoning<T> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voorlopig: Option<T>,
    /// What the cell refuses, in its own words: a finding not given yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geweigerd: Option<String>,
    /// The same refusal structured, for a screen to say in its own words
    /// and to mark the field it is about ([`regelrecht_cel::Weigering`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weigering: Option<regelrecht_cel::Weigering>,
    /// The findings a policy leaves to the authority for this case, with an
    /// open term of its own (RFC-048 §2), as fields of the form: the
    /// authority judges them. Such a field says so (`beleid`).
    pub stil: Vec<Value>,
    /// Every finding a policy that fills a term of the decision may leave to
    /// the authority, whether or not this case reaches it, as fields of the
    /// form: so a screen can say up front what may still be asked. Only an
    /// execution says which are (`stil`); a policy that fills a term of a
    /// regulation the decision reads is not among these.
    pub mogelijk: Vec<Value>,
}

/// The open term that the engine says is required and has no judgement, in
/// its own message: `Required open term '<term>' on <law>#<article> ...`.
fn zonder_oordeel(e: &Error) -> Option<(String, String)> {
    let Error::Engine(regelrecht_engine::EngineError::ResolutionError(m)) = e else {
        return None;
    };
    let rest = m.strip_prefix("Required open term '")?;
    let (term, rest) = rest.split_once("' on ")?;
    let (waar, _) = rest.split_once(' ')?;
    m.contains("no judgement was given")
        .then(|| (term.to_string(), waar.to_string()))
}

/// Take a decision on a copy of the cell ([`Cell::sandbox`]) with
/// `bevindingen`, and find which findings a policy leaves to the authority
/// for this case. The form asks the findings of the deciding article
/// itself; a policy that fills a term may leave a case to the authority with
/// an open term of its own (RFC-048 §2): the school's holiday rooster does
/// not reach that school year, and without an advice of the GGD the parking
/// card's policy leaves the four criteria to the college. Whether a case
/// reaches such a term shows only by asking: the decision is taken without a
/// finding on any of them, and each the engine then misses is asked. With
/// the authority's finding on it, the next one may surface; without, that
/// is where it stops. Nothing is kept.
///
/// `gevraagd` are the findings the form already asks, whether or not a
/// policy declares them: on an objection those of the contested decision
/// ([`opnieuw_te_vinden`]). The decision on objection takes the earlier
/// finding on such a term when none is given anew, so the engine never
/// misses it; a finding the authority gives on it goes in as given.
fn voorvertonen<T>(
    corpus: &Corpus,
    cell: &Cellen,
    bevindingen: &Map<String, Value>,
    gevraagd: &[String],
    on: NaiveDate,
    neem: impl Fn(&mut Cellen, &Map<String, Value>) -> Result<T>,
) -> Result<(Voorvertoning<T>, Option<Cellen>)> {
    let service = corpus.service()?;
    // A term a policy binds to the answer of a cell of the case takes no
    // finding.
    let beantwoord = cell.gebonden(service, on);
    let van_cel = |naam: &str| beantwoord.iter().any(|b| b.term.open_term == naam);
    // The decision the application asks for must derive: its error is the
    // step's error.
    let eigen_shape = decision::derive(service, corpus.decision_law(), corpus.decision(), on)?;
    // A term the policy fills takes no finding; one a policy leaves to the
    // authority is given once the case reaches it.
    let wie = cell.eigen.authority();
    let van_beleid = |naam: &str| {
        eigen_shape.filled(naam)
            || eigen_shape.terms.iter().any(|t| {
                t.id == naam && t.is_finding(wie) && t.declared_by() != eigen_shape.basis()
            })
    };
    let mut gegeven: Map<String, Value> = Map::new();
    for (naam, waarde) in bevindingen {
        if gevraagd.contains(naam) || (!van_cel(naam) && !van_beleid(naam)) {
            gegeven.insert(naam.clone(), waarde.clone());
        }
    }
    // Per term asked its name, the article it is open on, and whether a
    // policy leaves it to the authority.
    let mut stil: Vec<(String, String, bool)> = Vec::new();
    let uitkomst = loop {
        let mut proef = cell.sandbox();
        let e = match neem(&mut proef, &gegeven) {
            Ok(v) => break Ok((v, proef)),
            Err(e) => e,
        };
        let Some((term, waar)) = zonder_oordeel(&e) else {
            break Err(e);
        };
        let beleid = beleid_laat_oordelen(service, &term, &waar, on).is_some();
        // A judgement of the authority that shares its name with a term
        // of the cell elsewhere: give it back, as the real decision would.
        if !gegeven.contains_key(&term) && bevindingen.contains_key(&term) && !beleid {
            gegeven.insert(term.clone(), bevindingen[&term].clone());
            continue;
        }
        if !beleid || stil.iter().any(|(t, _, _)| *t == term) {
            break Err(e);
        }
        stil.push((term.clone(), waar, beleid));
        match bevindingen.get(&term) {
            Some(oordeel) => {
                gegeven.insert(term, oordeel.clone());
            }
            None => break Err(e),
        }
    };
    let (voorlopig, geweigerd, weigering, proef) = match uitkomst {
        Ok((v, proef)) => (Some(v), None, None, Some(proef)),
        Err(e) if toont(&e, &stil, bevindingen) => (
            None,
            Some(geweigerd_om(&e, &stil)),
            weigering_om(&e, &stil),
            None,
        ),
        Err(e) => return Err(e),
    };
    let stil = stil
        .iter()
        .map(|(term, waar, beleid)| {
            let mut veld = stil_veld(service, term, waar, on);
            if *beleid {
                veld["beleid"] = json!(true);
            }
            veld
        })
        .collect();
    let mogelijk = eigen_shape
        .terms
        .iter()
        .filter(|t| {
            t.is_finding(wie)
                && t.declared_by() != eigen_shape.basis()
                && !gevraagd.contains(&t.id)
                && !van_cel(&t.id)
        })
        .map(|t| {
            let mut veld = veld(&decision::finding_field(t));
            veld["beleid"] = json!(true);
            veld
        })
        .collect();
    Ok((
        Voorvertoning {
            voorlopig,
            geweigerd,
            weigering,
            stil,
            mogelijk,
        },
        proef,
    ))
}

/// The field for the silent term `term`, open on `waar` (`<law>#<article>`),
/// as a decision takes the finding on it ([`decision::finding_field`]), and
/// otherwise with only its name and where it is open, so the form still
/// asks it.
fn stil_veld(service: &LawExecutionService, term: &str, waar: &str, on: NaiveDate) -> Value {
    beleid_laat_oordelen(service, term, waar, on)
        .map(|t| veld(&decision::finding_field(&t)))
        .unwrap_or_else(|| json!({ "naam": term, "type": null, "mag_leeg": false, "basis": waar }))
}

/// The refusal as the preview shows it. A judgement missing on a term a
/// policy leaves to the authority for this case says so first, so the app
/// does not take a missing judgement of another kind for it.
fn geweigerd_om(e: &Error, stil: &[(String, String, bool)]) -> String {
    match zonder_oordeel(e) {
        Some((term, _)) if stil.iter().any(|(t, _, _)| *t == term) => {
            format!("the policy leaves '{term}' to the authority for this case: {e}")
        }
        _ => e.to_string(),
    }
}

/// The refusal `e` structured: the cell's own as it gave it, and a missing
/// judgement on a term from the engine as a finding not given, by a policy
/// that leaves it to the authority for this case when it is one of those.
fn weigering_om(e: &Error, stil: &[(String, String, bool)]) -> Option<regelrecht_cel::Weigering> {
    let mut w = weigering(e)?;
    if stil.iter().any(|(t, _, _)| *t == w.veld) {
        w.soort = regelrecht_cel::Weigeringsoort::BeleidLaatOver;
        w.bericht = geweigerd_om(e, stil);
    }
    Some(w)
}

/// The refusal `e` structured, where it is one a form can cause: the cell's
/// own as it gave it, and the engine's missing judgement on a term the law
/// leaves to the authority per case as a finding not judged yet.
pub fn weigering(e: &Error) -> Option<regelrecht_cel::Weigering> {
    use regelrecht_cel::{Weigering, Weigeringsoort};
    if let Error::Geweigerd(w) = e {
        return Some(w.clone());
    }
    let (term, waar) = zonder_oordeel(e)?;
    Some(Weigering::new(
        Weigeringsoort::NietBeoordeeld,
        term,
        waar,
        e.to_string(),
    ))
}

/// Whether the preview shows `e` as a refusal: the cell's own, or the
/// engine missing the judgement on a term a policy leaves to the authority,
/// which it has not given yet.
fn toont(e: &Error, stil: &[(String, String, bool)], bevindingen: &Map<String, Value>) -> bool {
    match e {
        Error::Refused(_) | Error::Geweigerd(_) => true,
        e => zonder_oordeel(e).is_some_and(|(term, _)| {
            stil.iter().any(|(t, _, _)| *t == term) && !bevindingen.contains_key(&term)
        }),
    }
}

/// What the decision on the submission `op` would be with these findings
/// on `on`, after `na` when given, before the authority takes it:
/// [`record`] on a copy of the cells ([`voorvertonen`]), so the outcome
/// and the chain are those of the real decision. The findings the authority
/// can give anew on a submission against a decision count as asked
/// ([`opnieuw_gevraagd`]), and so do those the UI spec has the form ask on
/// a condition (`ask_when`). Nothing is kept. With [`Uitleg::Zonder`] the
/// preview holds the outcome without why ([`Besluit::waarom`]).
///
/// # Errors
///
/// What [`record`] fails on besides a refusal of the cell, which the
/// preview returns as `geweigerd`.
pub fn voorvertoning(
    corpus: &Corpus,
    cellen: &Cellen,
    op: &str,
    na: Option<&str>,
    bevindingen: &Map<String, Value>,
    on: NaiveDate,
    uitleg: Uitleg,
) -> Result<Voorvertoning<Besluit>> {
    Ok(voorvertoning_met_proef(corpus, cellen, op, na, bevindingen, on, uitleg)?.0)
}

/// [`voorvertoning`], with the copy of the cells the decision was taken on
/// when it was ([`Cell::sandbox`]): what the system would do after it reads
/// that copy, without taking the decision once more.
///
/// # Errors
///
/// As [`voorvertoning`].
pub fn voorvertoning_met_proef(
    corpus: &Corpus,
    cellen: &Cellen,
    op: &str,
    na: Option<&str>,
    bevindingen: &Map<String, Value>,
    on: NaiveDate,
    uitleg: Uitleg,
) -> Result<(Voorvertoning<Besluit>, Option<Cellen>)> {
    let mut gevraagd = opnieuw_gevraagd(corpus, cellen, op, bevindingen)?;
    // A finding the UI spec has the form ask on a condition (`ask_when`) is
    // asked by the form too: it goes in as given, also on a term of a
    // policy, as the decision itself takes it.
    for naam in corpus.ui_spec.vraag_als.keys() {
        if bevindingen.contains_key(naam) && !gevraagd.contains(naam) {
            gevraagd.push(naam.clone());
        }
    }
    voorvertonen(corpus, cellen, bevindingen, &gevraagd, on, |c, b| {
        record_as_decision(corpus, c, op, na, b, on, uitleg)
    })
}

/// What an input reads from the chronicle: the decisions under an article,
/// or the executograms of a fact.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Bron {
    Besluiten(String),
    Feiten(String),
}

/// One input of a reduction that reads the chronicle: its name, the
/// reduction it belongs to, and what it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lezing {
    naam: String,
    reductie: String,
    bron: Bron,
}

/// The inputs of `reduction` that read the chronicle, and those of the
/// reductions it calls (`source.regulation` naming a `REDUCTIE`), which
/// read the same chronicle: that of the cell that runs it (RFC-048). Of a
/// called reduction only the articles that give the output it reads count
/// ([`artikelen_voor`]). A `decisions: $<parameter>` names the article the
/// calling input passes under that name (`source.parameters`), as written;
/// a reference the PoC cannot resolve that way is left out. Each read
/// once, in the order of the articles.
fn kroniek_lezingen(
    service: &LawExecutionService,
    reduction: &regelrecht_engine::ArticleBasedLaw,
    on: NaiveDate,
) -> Vec<Lezing> {
    let mut uit = Vec::new();
    let articles: Vec<&regelrecht_engine::Article> = reduction.articles.iter().collect();
    lezingen_van(
        service,
        reduction,
        &articles,
        &BTreeMap::new(),
        &mut vec![reduction.id.clone()],
        on,
        &mut uit,
    );
    uit
}

/// The reduction a reference to aggregates (`source.projections`) names on
/// `on`, with the articles that play them: the article it names
/// (`<regulation>#<article>`, schema v0.8.19), or every article of the
/// reduction (up to v0.8.18). `None` when the reduction is not found.
fn aggregaat_artikelen<'s>(
    service: &'s LawExecutionService,
    reference: &str,
    on: NaiveDate,
) -> Option<(
    &'s regelrecht_engine::ArticleBasedLaw,
    Vec<&'s regelrecht_engine::Article>,
)> {
    let (id, artikel) = regelrecht_law_model::split_projections(reference);
    let law = service.resolver().get_law_for_date(id, Some(on))?;
    let artikelen = law
        .articles
        .iter()
        .filter(|a| artikel.is_none_or(|n| a.number == n))
        .collect();
    Some((law, artikelen))
}

/// [`kroniek_lezingen`] for `articles` of `reduction`, with `given` as the
/// literal parameters of its caller. `bezig` holds the reductions being
/// followed, so a reduction that calls back is not followed again.
fn lezingen_van(
    service: &LawExecutionService,
    reduction: &regelrecht_engine::ArticleBasedLaw,
    articles: &[&regelrecht_engine::Article],
    given: &BTreeMap<String, String>,
    bezig: &mut Vec<String>,
    on: NaiveDate,
    uit: &mut Vec<Lezing>,
) {
    // A reduction that plays the chronicle forward (schema v0.8.14) reads
    // the records under the article each of its steps names: its decisions,
    // or the facts it requires when it takes no decision, such as the
    // receipt of a judgment (Awb 8:79).
    for step in articles
        .iter()
        .filter_map(|a| a.machine_readable.as_ref()?.projection.as_ref())
        .flat_map(|p| &p.steps)
    {
        let (basis, kind) = step.basis_and_kind();
        let feiten = feiten_van_record(service, basis, kind, on).unwrap_or_default();
        let bronnen = if feiten.is_empty() {
            // A step on facts whose article is not found reads nothing here.
            if kind == Some(EXECUTOGRAM) || kind.is_some_and(regelrecht_law_model::names_fact) {
                continue;
            }
            vec![Bron::Besluiten(basis.to_string())]
        } else {
            feiten.into_iter().map(Bron::Feiten).collect()
        };
        for bron in bronnen {
            let lezing = Lezing {
                naam: step.record.to_string(),
                reductie: reduction.id.clone(),
                bron,
            };
            if !uit.contains(&lezing) {
                uit.push(lezing);
            }
        }
    }
    for input in articles.iter().flat_map(|a| a.get_inputs()) {
        let Some(source) = input.source.as_ref() else {
            continue;
        };
        let bron = match (&source.decisions, &source.facts) {
            (Some(basis), _) => match basis.strip_prefix('$') {
                None => Some(Bron::Besluiten(basis.clone())),
                Some(naam) => given.get(naam).cloned().map(Bron::Besluiten),
            },
            (None, Some(feit)) => Some(Bron::Feiten(feit.clone())),
            (None, None) => None,
        };
        if let Some(bron) = bron {
            let lezing = Lezing {
                naam: input.name.clone(),
                reductie: reduction.id.clone(),
                bron,
            };
            if !uit.contains(&lezing) {
                uit.push(lezing);
            }
            continue;
        }
        // The aggregates of another reduction (schema v0.8.17): it reads
        // what that reduction's steps read.
        // An aggregate in the same file (schema v0.8.19) is read with the
        // rest of that file.
        if let Some(reference) = &source.projections {
            let Some((called, artikelen)) = aggregaat_artikelen(service, reference, on) else {
                continue;
            };
            if bezig.contains(&called.id) {
                continue;
            }
            bezig.push(called.id.clone());
            lezingen_van(
                service,
                called,
                &artikelen,
                &BTreeMap::new(),
                bezig,
                on,
                uit,
            );
            bezig.pop();
            continue;
        }
        let (Some(regelwerk), Some(output)) = (&source.regulation, &source.output) else {
            continue;
        };
        if bezig.contains(regelwerk) {
            continue;
        }
        let Some(called) = service
            .resolver()
            .get_law_for_date(regelwerk, Some(on))
            .filter(|law| law.regulatory_layer == regelrecht_engine::RegulatoryLayer::Reductie)
        else {
            continue;
        };
        let letterlijk: BTreeMap<String, String> = source
            .parameters
            .iter()
            .flatten()
            .filter(|(_, waarde)| !waarde.starts_with('$'))
            .map(|(naam, waarde)| (naam.clone(), waarde.clone()))
            .collect();
        bezig.push(called.id.clone());
        lezingen_van(
            service,
            called,
            &artikelen_voor(called, output),
            &letterlijk,
            bezig,
            on,
            uit,
        );
        bezig.pop();
    }
}

/// The bindings of policy in force on `on` that take an answer of the cell
/// (`antwoorden`, RFC-048), and the reductions its catalogue names
/// ([`Cell::answers`]): per reduction its text and as written, the answers
/// the cell gives from it, the policy it calls for a norm, and what it
/// reads from the chronicle, as rows: the decisions under an article
/// (`source.decisions`) or the executograms of a fact an article requires
/// (`source.facts`).
pub fn reducties(corpus: &Corpus, cell: &Cellen, on: NaiveDate) -> Result<Value> {
    let service = corpus.service()?;
    let mut uit = Vec::new();
    for (id, reduction) in reducties_in(
        &|id: &str| service.resolver().get_law_for_date(id, Some(on)),
        &[&cell.eigen],
    ) {
        let mut invoer = Vec::new();
        // Only a reduction reads a chronicle (RFC-048): this one, and the
        // reductions it calls, on the same chronicle.
        for lezing in kroniek_lezingen(service, reduction, on) {
            let (bron, rijen) = match &lezing.bron {
                Bron::Besluiten(basis) => {
                    let kind = reading::decision_kind(service, basis, on)?;
                    (
                        json!({ "besluiten_onder": basis }),
                        reading::rows(service, cell.grams(), basis, &kind)?,
                    )
                }
                Bron::Feiten(feit) => (
                    json!({ "executogrammen_van": feit }),
                    reading::executogram_rows(service, cell.grams(), feit)?,
                ),
            };
            let mut rij = object(bron)?;
            rij.insert("naam".into(), json!(lezing.naam));
            rij.insert("reductie".into(), json!(lezing.reductie));
            rij.insert(
                "rijen".into(),
                serde_json::to_value(&rijen).map_err(|e| Error::Setup(e.to_string()))?,
            );
            invoer.push(Value::Object(rij));
        }
        // The articles of policy or of a reduction it calls for a norm
        // (RFC-048), each once, with the layer of their regelwerk.
        let mut normen: Vec<Value> = Vec::new();
        for (regelwerk, article) in beleid_van(service, reduction) {
            let norm = json!({
                "regelwerk": regelwerk.id,
                "laag": regelwerk.regulatory_layer.as_str(),
                "artikel": article.number,
            });
            if !normen.contains(&norm) {
                normen.push(norm);
            }
        }
        uit.push(json!({
            "id": id,
            "geldig_vanaf": reduction.valid_from,
            "yaml": corpus.yaml_van(&id, &reduction.valid_from),
            "tekst": reduction.articles.iter().map(|a| json!({
                "artikel": a.number,
                "tekst": a.text,
            })).collect::<Vec<_>>(),
            // The answers the cell's catalogue gives from it (`cel.yaml`).
            "antwoorden": cell
                .answers()
                .iter()
                .filter(|(_, r)| **r == id)
                .map(|(antwoord, _)| antwoord)
                .collect::<Vec<_>>(),
            "normen": normen,
            "invoer": invoer,
        }));
    }
    // Per open term a policy binds to an answer of the cell: the term, the
    // answer and its reduction, and the binding (RFC-048).
    let mut antwoorden = Vec::new();
    for binding in reading::bindings(service, on) {
        let Some(reductie) = cell.answers().get(&binding.answer) else {
            continue;
        };
        let geldig_vanaf = service
            .resolver()
            .get_law_for_date(reductie, Some(on))
            .and_then(|law| law.valid_from.clone());
        antwoorden.push(json!({
            "term": binding.term,
            "antwoord": binding.answer,
            "reduction": reductie,
            "valid_from": geldig_vanaf,
            "beleid": binding.law_id,
            "artikel": binding.article,
        }));
    }
    Ok(json!({ "antwoorden": antwoorden, "reducties": uit }))
}

/// The cell that holds the decision `besluit` sends a copy of it to the
/// cell whose decision it concerns (`about`, RFC-053), which records the
/// receipt on `on` as the fact the law requires for a copy of a decision
/// under its article ([`Indiening::ontvangst`], [`Cell::record_receipt`]).
/// The receipt refers to the decision the copy concerns.
///
/// # Errors
///
/// Refused when no cell holds `besluit`, when it concerns no decision of
/// another cell, when no regelwerk requires a fact for its receipt, and
/// whatever the cells refuse ([`Cell::afschrift`], [`Cell::record_receipt`]).
pub fn toezenden(
    corpus: &Corpus,
    cellen: &mut Cellen,
    besluit: &str,
    on: NaiveDate,
) -> Result<Gram> {
    let service = corpus.service()?;
    let afschrift = {
        let houder = cellen.houder(besluit)?.to_string();
        let (cell, sfeer) = cellen.voor(&houder)?;
        cell.afschrift(service, &sfeer, besluit)?
    };
    let about = afschrift.about.clone().ok_or_else(|| {
        Error::Refused(format!(
            "the decision '{besluit}' concerns no decision of another cell of this case"
        ))
    })?;
    let feit = corpus
        .afleiding
        .ontvangst_van(&afschrift.gram.basis)
        .ok_or_else(|| {
            Error::Refused(format!(
                "no regelwerk of this case requires a fact for the receipt of a copy of a \
                 decision under {}",
                afschrift.gram.basis
            ))
        })?;
    let (cell, _) = cellen.splits_voor(&about.from)?;
    cell.record_receipt(service, feit, &afschrift, &about.id, on)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// The cell `cell` records the fact `fact` through [`record`].
    fn record_fact(
        corpus: &Corpus,
        cells: &mut Cellen,
        cell: &str,
        fact: &str,
        fields: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let recording = Recording::of(fact, fields).by(Some(cell));
        record(corpus, cells, recording, on).map(Recorded::into_gram)
    }

    /// The decision on a submission that [`record`] took.
    fn as_decision(recorded: Recorded) -> Besluit {
        recorded
            .into_decision()
            .expect("a decision on a submission")
    }

    /// A submission whose moment `naam_moment` (if any) the article `door`
    /// names, with `velden` as `(name, type, declared by)`.
    fn indiening(
        moment: Option<(&str, &str)>,
        velden: &[(&str, ParameterType, &str)],
    ) -> shape::Shape {
        shape::Shape {
            kind: "BEZWAAR".into(),
            law_id: "w".into(),
            article: "1".into(),
            outputs: Vec::new(),
            stage: None,
            fields: velden
                .iter()
                .map(|(naam, type_, door)| shape::Field {
                    name: (*naam).into(),
                    type_: *type_,
                    nullable: true,
                    declared_by: vec![(*door).into()],
                    columns: None,
                })
                .collect(),
            moment: moment.map(|(naam, door)| shape::Moment {
                parameter: Some(naam.into()),
                declared_by: door.into(),
            }),
            requests: None,
            given: Vec::new(),
            dated: Vec::new(),
            dated_by: Vec::new(),
            referred_read: Vec::new(),
        }
    }

    #[test]
    fn the_deadline_of_a_submission_is_the_one_date_beside_its_moment() {
        let date = ParameterType::Date;
        let einde = ("termijn_einde", date, "awb#6:9");
        // The date the article that names the moment declares beside it.
        let vorm = indiening(
            Some(("ontvangst", "awb#6:9")),
            &[einde, ("gronden", ParameterType::String, "awb#6:5")],
        );
        assert_eq!(termijnveld(&vorm), Some("termijn_einde"));
        // No moment: no deadline.
        assert_eq!(termijnveld(&indiening(None, &[einde])), None);
        // A date another article declares is no deadline.
        let vorm = indiening(Some(("ontvangst", "awb#6:9")), &[("dag", date, "awb#6:5")]);
        assert_eq!(termijnveld(&vorm), None);
        // Two dates beside the moment: the law does not say which, so none.
        let vorm = indiening(
            Some(("ontvangst", "awb#6:9")),
            &[einde, ("begin", date, "awb#6:9")],
        );
        assert_eq!(termijnveld(&vorm), None);
    }

    /// `bevindingen` for a decision on an objection, with what the authority
    /// judges on admissibility (Awb 7:11) where `bevindingen` says nothing:
    /// the objector is an interested party (1:2, 7:1 and 8:1), and was at
    /// fault for a late objection, so 6:11 does not save it.
    fn ontvankelijk(bevindingen: &Map<String, Value>) -> Map<String, Value> {
        let mut uit = bevindingen.clone();
        uit.entry("indiener_bezwaarschrift_is_belanghebbende")
            .or_insert(json!(true));
        uit.entry("indiener_bezwaarschrift_niet_in_verzuim")
            .or_insert(json!(false));
        uit
    }

    const LAW: &str = "leerplichtwet_1969";
    const ARTICLE: &str = "13a";
    const SCHOOL: &str = "obs_de_klimop";
    const ROOSTER: &str = "fictief_beleid_vakantierooster_obs_de_klimop";

    /// The case `id` from `corpus/casussen/`, on the corpus of this crate.
    fn casus(id: &str) -> Corpus {
        static ALLE: std::sync::OnceLock<Vec<Corpus>> = std::sync::OnceLock::new();
        let alle = ALLE.get_or_init(|| {
            let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            crate::bundel::van_schijf(&repo).unwrap()
        });
        alle.iter().find(|c| c.casus.id == id).unwrap().clone()
    }

    fn corpus() -> Corpus {
        casus("vakantieverlof")
    }

    // The steps of the Awb procedure as these tests name them, each played
    // through the generic steps of the harness, which name none. The
    // articles come from what the harness derived from the law
    // (`Afleiding::indieningen`), by the kind of submission.

    fn artikel_van(corpus: &Corpus, soort: &str) -> String {
        corpus
            .afleiding
            .indieningen
            .iter()
            .find(|i| i.soort == soort)
            .unwrap_or_else(|| panic!("no submission {soort} in {}", corpus.casus.id))
            .artikel
            .clone()
    }

    /// The case's example fields of its application.
    fn vb_aanvraag(corpus: &Corpus) -> Map<String, Value> {
        corpus.casus.voorbeeld.indiening(&corpus.casus.artikel)
    }

    /// The case's example findings of the decision on its application.
    fn vb_bevindingen(corpus: &Corpus) -> Map<String, Value> {
        let a = &corpus.afleiding;
        corpus
            .casus
            .voorbeeld
            .besluit(&format!("{}#{}", a.decision_law, a.decision))
    }

    /// The case's example fields of the submission of kind `soort`.
    fn vb_indiening(corpus: &Corpus, soort: &str) -> Map<String, Value> {
        corpus
            .casus
            .voorbeeld
            .indiening(&artikel_van(corpus, soort))
    }

    /// The case's example findings of the decision on the submission of
    /// kind `soort`.
    fn vb_besluit(corpus: &Corpus, soort: &str) -> Map<String, Value> {
        let i = corpus
            .afleiding
            .indieningen
            .iter()
            .find(|i| i.soort == soort)
            .unwrap_or_else(|| panic!("no submission {soort} in {}", corpus.casus.id));
        corpus.casus.voorbeeld.besluit(&i.besluit)
    }

    /// The forms under the names of the Awb: per submission the form of
    /// its kind, and the form of the decision it asks for, beside the forms
    /// per article the harness gives.
    fn vormen(corpus: &Corpus, cell: &Cellen, on: NaiveDate) -> Result<Value> {
        let mut v = super::vormen(corpus, cell, on)?;
        let a = &corpus.afleiding;
        let besluit = format!("{}#{}", a.decision_law, a.decision);
        v["aanvraag"] = v["indieningen"][&corpus.casus.artikel].clone();
        v["besluit"] = v["besluiten"][&besluit].clone();
        for (soort, indiening, beslissing) in [
            ("BEZWAAR", "bezwaar", "beslissing_op_bezwaar"),
            ("BEROEP", "beroep", "uitspraak"),
        ] {
            if let Some(i) = a.indieningen.iter().find(|i| i.soort == soort) {
                v[indiening] = v["indieningen"][&i.artikel].clone();
                v[beslissing] = v["besluiten"][&i.besluit].clone();
            }
        }
        Ok(v)
    }

    fn aanvragen(
        corpus: &Corpus,
        cell: &mut Cellen,
        velden: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        record(
            corpus,
            cell,
            Recording::of(&corpus.casus.artikel, velden),
            on,
        )
        .map(Recorded::into_gram)
    }

    fn besluiten(
        corpus: &Corpus,
        cell: &mut Cellen,
        op: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Besluit> {
        record(
            corpus,
            cell,
            Recording::requested(Some(op), bevindingen),
            on,
        )
        .map(as_decision)
    }

    fn bezwaren(
        corpus: &Corpus,
        cell: &mut Cellen,
        besluit: &str,
        velden: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let artikel = artikel_van(corpus, "BEZWAAR");
        record(
            corpus,
            cell,
            Recording::of(&artikel, velden).referring_to(Some(besluit)),
            on,
        )
        .map(Recorded::into_gram)
    }

    /// What `voor_beslissen` says before a decision on the objection
    /// `bezwaar`, under the names of the Awb.
    /// `reden` says why an objection is not admissible, in the order Awb
    /// 7:11 tests it: late and not excused (6:9, 6:11), against a decision
    /// taken on objection (7:1), by no interested party (1:2, 8:1).
    fn heroverweging(
        corpus: &Corpus,
        cell: &Cellen,
        bezwaar: &str,
        ontvankelijkheid: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Value> {
        let v = voor_beslissen(corpus, cell, bezwaar, None, ontvankelijkheid, on)?;
        let ontvankelijk = v["uitvoer"]["bezwaar_ontvankelijk"] == json!(true);
        let tijdig = &v["velden"]["bezwaar_of_beroepschrift_tijdig_ingediend"];
        let reden = if ontvankelijk {
            Value::Null
        } else if *tijdig == json!(false)
            && v["velden"]["indiener_bezwaarschrift_niet_in_verzuim"] != json!(true)
        {
            json!("te_laat")
        } else if v["verwezen_basis"] == json!(artikel_van(corpus, "BEZWAAR")) {
            json!("genomen_in_bezwaar")
        } else {
            json!("geen_belanghebbende")
        };
        Ok(json!({
            "bezwaar": bezwaar,
            "bestreden_besluit": v["verwezen"],
            "ontvankelijk": ontvankelijk,
            "tijdig": tijdig,
            "reden": reden,
            "uitvoer": v["uitvoer"],
            "bevindingen": v["bevindingen"],
        }))
    }

    /// A decision on an objection under the names of the Awb: the decision,
    /// and the new decision it took in the place of the revoked one.
    fn op_bezwaar(b: Besluit) -> Value {
        json!({
            "beslissing": b.besluit,
            "nieuw_besluit": b.in_de_plaats.get("nieuw_besluit"),
            "waarom": b.waarom,
        })
    }

    fn beslissen_op_bezwaar(
        corpus: &Corpus,
        cell: &mut Cellen,
        bezwaar: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Value> {
        record(
            corpus,
            cell,
            Recording::requested(Some(bezwaar), bevindingen),
            on,
        )
        .map(as_decision)
        .map(op_bezwaar)
    }

    fn voorvertoning_besluit(
        corpus: &Corpus,
        cell: &Cellen,
        op: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Voorvertoning<Besluit>> {
        voorvertoning(corpus, cell, op, None, bevindingen, on, Uitleg::MetSpoor)
    }

    fn als<T>(v: Voorvertoning<Besluit>, f: impl Fn(Besluit) -> T) -> Voorvertoning<T> {
        Voorvertoning {
            voorlopig: v.voorlopig.map(f),
            geweigerd: v.geweigerd,
            weigering: v.weigering,
            stil: v.stil,
            mogelijk: v.mogelijk,
        }
    }

    fn voorvertoning_op_bezwaar(
        corpus: &Corpus,
        cell: &Cellen,
        bezwaar: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Voorvertoning<Value>> {
        Ok(als(
            voorvertoning(
                corpus,
                cell,
                bezwaar,
                None,
                bevindingen,
                on,
                Uitleg::MetSpoor,
            )?,
            op_bezwaar,
        ))
    }

    fn beroep_instellen(
        corpus: &Corpus,
        cellen: &mut Cellen,
        besluit: &str,
        velden: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let artikel = artikel_van(corpus, "BEROEP");
        record(
            corpus,
            cellen,
            Recording::of(&artikel, velden).referring_to(Some(besluit)),
            on,
        )
        .map(Recorded::into_gram)
    }

    /// A judgment under the names of the Awb.
    fn uitspraak(b: Besluit) -> Value {
        json!({
            "uitspraak": b.besluit,
            "niet_gevraagd": b.niet_gevraagd,
            "waarom": b.waarom,
        })
    }

    fn uitspraak_doen(
        corpus: &Corpus,
        cellen: &mut Cellen,
        beroep: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Value> {
        record(
            corpus,
            cellen,
            Recording::requested(Some(beroep), bevindingen),
            on,
        )
        .map(as_decision)
        .map(uitspraak)
    }

    /// The receipt `ontvangst` of a judgment, and what it leads back to by
    /// `refers_to`: the decision on objection, the objection, and the
    /// decision it contested.
    fn na_uitspraak<'c>(cellen: &'c Cellen, ontvangst: &str) -> Result<[&'c Gram; 4]> {
        let receipt = cellen.gram(ontvangst)?;
        let volgende = |g: &Gram| -> Result<&'c Gram> {
            let id = g
                .refers_to
                .as_deref()
                .ok_or_else(|| Error::Refused(format!("'{}' refers to nothing", g.id)))?;
            cellen.gram(id)
        };
        let beslissing = volgende(receipt)?;
        let bezwaar = volgende(beslissing)?;
        let bestreden = volgende(bezwaar)?;
        Ok([receipt, beslissing, bezwaar, bestreden])
    }

    fn heroverweging_na_uitspraak(
        corpus: &Corpus,
        cell: &Cellen,
        ontvangst: &str,
        ontvankelijkheid: &Map<String, Value>,
    ) -> Result<Value> {
        let [receipt, beslissing, bezwaar, bestreden] = na_uitspraak(cell, ontvangst)?;
        let v = voor_beslissen(
            corpus,
            cell,
            &bezwaar.id,
            Some(ontvangst),
            ontvankelijkheid,
            receipt.recorded_on,
        )?;
        Ok(json!({
            "ontvangst": receipt.id,
            "uitspraak": receipt.fields,
            "beslissing": beslissing.id,
            "bezwaar": bezwaar.id,
            "bestreden_besluit": bestreden.id,
            "bevindingen": v["bevindingen"],
        }))
    }

    fn opnieuw_beslissen_op_bezwaar(
        corpus: &Corpus,
        cellen: &mut Cellen,
        ontvangst: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Value> {
        let bezwaar = na_uitspraak(cellen, ontvangst)?[2].id.clone();
        let recording = Recording::requested(Some(&bezwaar), bevindingen).after(Some(ontvangst));
        record(corpus, cellen, recording, on)
            .map(as_decision)
            .map(op_bezwaar)
    }

    fn voorvertoning_na_uitspraak(
        corpus: &Corpus,
        cell: &Cellen,
        ontvangst: &str,
        bevindingen: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Voorvertoning<Value>> {
        let bezwaar = na_uitspraak(cell, ontvangst)?[2].id.clone();
        Ok(als(
            voorvertoning(
                corpus,
                cell,
                &bezwaar,
                Some(ontvangst),
                bevindingen,
                on,
                Uitleg::MetSpoor,
            )?,
            op_bezwaar,
        ))
    }

    /// Article 2 of the policy on granted leave: a ruling that grants no
    /// leave keeps the leave the court granted before, with its first day,
    /// as `reductie_verlof` passes it from its state.
    #[test]
    fn a_later_ruling_keeps_the_leave_the_court_granted() {
        let corpus = corpus();
        let service = corpus.service().unwrap();
        let params = |al: bool, dag: Option<&str>| {
            BTreeMap::from([
                (
                    "al_verleend_door_rechter".to_string(),
                    regelrecht_engine::Value::Bool(al),
                ),
                (
                    "al_eerste_verlofdag_van_de_rechter".to_string(),
                    dag.map_or(regelrecht_engine::Value::Null, |d| {
                        regelrecht_engine::Value::String(d.to_string())
                    }),
                ),
                (
                    "primair_besluit_in_de_plaats".to_string(),
                    regelrecht_engine::Value::Null,
                ),
            ])
        };
        let outputs = ["rechter_verleent_verlof", "eerste_verlofdag_van_de_rechter"];
        let law = "fictief_beleid_verleend_verlof_obs_de_klimop";
        let na = service
            .evaluate_law(
                law,
                &outputs,
                params(true, Some("2027-02-01")),
                "2026-12-01",
            )
            .unwrap();
        assert_eq!(
            na.outputs["rechter_verleent_verlof"],
            regelrecht_engine::Value::Bool(true)
        );
        assert_eq!(
            na.outputs["eerste_verlofdag_van_de_rechter"],
            regelrecht_engine::Value::Date("2027-02-01".parse().unwrap())
        );
        let zonder = service
            .evaluate_law(law, &outputs, params(false, None), "2026-12-01")
            .unwrap();
        assert_eq!(
            zonder.outputs["rechter_verleent_verlof"],
            regelrecht_engine::Value::Bool(false)
        );
    }

    /// The court's cell among the other cells of the case.
    fn rechtbank(cell: &Cellen) -> &Cell {
        cell.op("rechtbank_wilgendaal").unwrap().0
    }

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn aanvraag(laatste: &str) -> Map<String, Value> {
        map(json!({
            "bsn_jongere": "999990019",
            "eerste_verlofdag": "2027-02-01",
            "laatste_verlofdag": laatste,
            "aanvraag_ondertekend": true,
            "naam_aanvrager": "J. Jansen",
            "adres_aanvrager": "Voorbeeldstraat 1",
            "dagtekening": "2026-10-12",
            "gevraagde_beschikking": "vakantieverlof",
        }))
    }

    /// What the head finds: only the profession of a parent. Whether the
    /// leave falls outside the school holidays the cell answers.
    fn bevindingen() -> Map<String, Value> {
        beroep(true)
    }

    fn bezwaar_velden(dagtekening: &str) -> Map<String, Value> {
        map(json!({
            "bezwaar_of_beroepschrift_ondertekend": true,
            "naam_indiener": "J. Jansen",
            "adres_indiener": "Voorbeeldstraat 1",
            "dagtekening_bezwaar_of_beroepschrift": dagtekening,
            "omschrijving_bestreden_besluit": "weigering vakantieverlof",
            "gronden_bezwaar_of_beroep": "verklaring van de werkgever: geen verlof in de schoolvakanties",
        }))
    }

    fn beroep(oordeel: bool) -> Map<String, Value> {
        map(json!({ "specifieke_aard_beroep_ouder": oordeel }))
    }

    /// Five school days, applied for on 13 October and refused on 20
    /// October: the head judged the profession of a parent not of the kind
    /// art. 11 onder f asks.
    fn geweigerd(corpus: &Corpus, cell: &mut Cellen) -> Besluit {
        let app = aanvragen(corpus, cell, &aanvraag("2027-02-05"), day("2026-10-13")).unwrap();
        besluiten(corpus, cell, &app.id, &beroep(false), day("2026-10-20")).unwrap()
    }

    #[test]
    fn the_forms_come_from_the_law() {
        let corpus = corpus();
        let vormen = vormen(&corpus, &corpus.cell().unwrap(), day("2026-10-14")).unwrap();
        let namen = |pad: &str| -> Vec<String> {
            vormen
                .pointer(pad)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["naam"].as_str().unwrap().to_string())
                .collect()
        };
        assert!(namen("/aanvraag/velden").contains(&"laatste_verlofdag".to_string()));
        // The cell answers verlof_al_verleend_in_schooljaar from its
        // chronicle, and the head's policy computes
        // verlof_valt_buiten_schoolvakanties from the holidays, so the head
        // is not asked them.
        assert_eq!(
            namen("/besluit/bevindingen"),
            ["specifieke_aard_beroep_ouder"]
        );
        let invoer = vormen["besluit"]["invoer"].as_array().unwrap();
        assert!(invoer.contains(
            &json!({ "naam": "verlof_al_verleend_in_schooljaar", "bron": "kroniek van de cel" })
        ));
        assert!(
            invoer.contains(
                &json!({ "naam": "verlof_valt_buiten_schoolvakanties", "bron": "beleid" })
            )
        );
        let bezwaar = namen("/bezwaar/velden");
        assert!(bezwaar.contains(&"gronden_bezwaar_of_beroep".to_string()));
        // The contested decision the cell fills from `refers_to`.
        assert!(!bezwaar.contains(&"bestreden_besluit".to_string()));
        assert!(
            vormen["beslissing_op_bezwaar"]["uitvoer"]
                .as_array()
                .unwrap()
                .contains(&json!("bestreden_besluit_herroepen"))
        );
    }

    #[test]
    fn the_whole_process_plays_through() {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        assert_eq!(besluit.besluit.outputs["verlof_verleend"], json!(false));
        let uitleg = besluit.waarom.as_ref().unwrap();
        assert!(uitleg.spoor.contains("verlof_verleend"), "{}", uitleg.spoor);
        // The profession already refuses the leave, so art. 13a never
        // reads the terms the cell answers; the head's finding is what the
        // decision used.
        assert!(uitleg.antwoorden.is_empty(), "{:?}", uitleg.antwoorden);
        assert_eq!(uitleg.bevindingen, ["specifieke_aard_beroep_ouder"]);

        // An objection does not change the application.
        let mut gewijzigd = bezwaar_velden("2026-11-01");
        gewijzigd.insert("laatste_verlofdag".into(), json!("2027-02-03"));
        let e = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &gewijzigd,
            day("2026-11-01"),
        )
        .unwrap_err();
        assert!(e.refusal().is_some(), "{e}");

        // The objection with its grounds is admissible; at the
        // heroverweging the head can find anew what it found the first time.
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        assert_eq!(
            bezwaar.refers_to.as_deref(),
            Some(besluit.besluit.id.as_str())
        );
        let toets = heroverweging(
            &corpus,
            &cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(true));
        let gevraagd: Vec<_> = toets["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| (b["naam"].as_str().unwrap(), b["eerder"].clone()))
            .collect();
        assert_eq!(gevraagd, [("specifieke_aard_beroep_ouder", json!(false))]);
        // The school's vestiging, the application, the refusal, its
        // announcement and the objection.
        assert_eq!(cell.grams().len(), 5);

        // The head finds the profession anew: gegrond, and a new decision.
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&beroep(true)),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(
            beslist["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        let nieuw = &beslist["nieuw_besluit"];
        assert_eq!(nieuw["outputs"]["verlof_verleend"], json!(true));
        // The decision on the objection holds the new decision itself: one
        // act, one record.
        assert_eq!(
            beslist["beslissing"]["outputs"]["nieuw_besluit"]["outputs"],
            nieuw["outputs"]
        );
        assert_eq!(
            nieuw["findings"]["specifieke_aard_beroep_ouder"],
            json!(true)
        );
        let spoor = beslist["waarom"]["spoor"].as_str().unwrap();
        assert!(spoor.contains("verlofdagen"), "{spoor}");

        // The cell answers two terms of art. 13a from its chronicle, and
        // the three of the regeling on where the school is established.
        let stand = reducties(&corpus, &cell, day("2027-03-01")).unwrap();
        let beantwoord: Vec<(&str, &str)> = stand["antwoorden"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                (
                    a["term"]["open_term"].as_str().unwrap(),
                    a["reduction"].as_str().unwrap(),
                )
            })
            .collect();
        // In the order of the bindings in the head's policy (RFC-048).
        assert_eq!(
            beantwoord,
            [
                (
                    "verlof_al_verleend_in_schooljaar",
                    "reductie_verlof_al_verleend_in_schooljaar"
                ),
                ("gemeente_van_vestiging", "reductie_plaats_van_vestiging"),
                ("provincie_van_vestiging", "reductie_plaats_van_vestiging"),
                (
                    "deel_van_gemeente_van_vestiging",
                    "reductie_plaats_van_vestiging"
                ),
            ]
        );
        let reductie = |id: &str| {
            stand["reducties"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == json!(id))
                .unwrap()
        };
        let rijen = |id: &str, sleutel: &str, bron: &str| {
            reductie(id)["invoer"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i[sleutel] == json!(bron))
                .unwrap()["rijen"]
                .as_array()
                .unwrap()
                .len()
        };
        // Lid 2 plays the decisions under 13a: the refusal and the grant
        // taken in its place, a decision of its own.
        let lid_2 = "reductie_verlof_al_verleend_in_schooljaar";
        assert_eq!(rijen(lid_2, "besluiten_onder", "leerplichtwet_1969#13a"), 2);
        // And the receipts of judgments, for a decision the court put in
        // place (Awb 8:72 lid 3 onder b): none here.
        assert_eq!(reductie(lid_2)["invoer"].as_array().unwrap().len(), 3);
        assert_eq!(
            rijen(
                lid_2,
                "executogrammen_van",
                "algemene_wet_bestuursrecht#8:79#TOEZENDING"
            ),
            0
        );
        // The vestiging is read from the aggregates of its executograms.
        assert_eq!(
            rijen(
                "reductie_plaats_van_vestiging",
                "executogrammen_van",
                "fictief_beleid_vestiging_obs_de_klimop#1#VESTIGING"
            ),
            1
        );
        // The YAML is the version whose `valid_from` is `geldig_vanaf`.
        let yaml = reductie(lid_2)["yaml"].as_str().unwrap().to_string();
        assert!(yaml.contains("REDUCTIE"));
        assert!(yaml.contains(&format!(
            "valid_from: '{}'",
            reductie(lid_2)["geldig_vanaf"].as_str().unwrap()
        )));
        // The answers the catalogue gives from a reduction, and the norms
        // it calls in the head's policy.
        assert_eq!(
            reductie("reductie_plaats_van_vestiging")["antwoorden"],
            json!([
                "deel_van_gemeente_van_vestiging",
                "gemeente_van_vestiging",
                "provincie_van_vestiging"
            ])
        );
        let beleid = "fictief_beleid_verleend_verlof_obs_de_klimop";
        assert_eq!(
            reductie(lid_2)["normen"],
            json!([
                { "regelwerk": beleid, "laag": "UITVOERINGSBELEID", "artikel": "1" },
                { "regelwerk": beleid, "laag": "UITVOERINGSBELEID", "artikel": "2" }
            ])
        );
        assert!(
            reductie(lid_2)["tekst"][0]["tekst"]
                .as_str()
                .unwrap()
                .contains("chronolexografische reductie")
        );
        // The vestiging, the application, the refusal, the objection, the
        // decision on it and the grant it took, and the announcement of each
        // decision.
        assert_eq!(cell.grams().len(), 9);
    }

    #[test]
    fn a_late_objection_is_not_admissible_and_takes_no_findings() {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        // The period ends on 1 December.
        let laat = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-12-02"),
            day("2026-12-02"),
        )
        .unwrap();
        let toets = heroverweging(
            &corpus,
            &cell,
            &laat.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-10"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(false));
        assert_eq!(toets["tijdig"], json!(false));
        assert_eq!(
            toets["uitvoer"]["heroverweging_geeft_aanleiding"],
            Value::Null
        );
        assert!(toets["bevindingen"].as_array().unwrap().is_empty());
        // A finding anew is asked by no article, so refused.
        let e = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &laat.id,
            &ontvankelijk(&beroep(true)),
            day("2026-12-10"),
        )
        .unwrap_err();
        assert!(
            e.to_string().contains("specifieke_aard_beroep_ouder"),
            "{e}"
        );
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &laat.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-10"),
        )
        .unwrap();
        assert_eq!(
            beslist["beslissing"]["outputs"]["bezwaar_ontvankelijk"],
            json!(false)
        );
        assert!(beslist["nieuw_besluit"].is_null());
        assert_eq!(toets["reden"], json!("te_laat"));
    }

    #[test]
    fn a_late_objection_the_head_excuses_is_admissible() {
        // Awb 6:11: the head judges that the objector was not at fault, so
        // the objection is not declared inadmissible for being late, and
        // the head reconsiders the refusal.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        let laat = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-12-02"),
            day("2026-12-02"),
        )
        .unwrap();
        let verschoonbaar = ontvankelijk(&Map::from_iter([(
            "indiener_bezwaarschrift_niet_in_verzuim".to_string(),
            json!(true),
        )]));
        let toets =
            heroverweging(&corpus, &cell, &laat.id, &verschoonbaar, day("2026-12-10")).unwrap();
        assert_eq!(toets["tijdig"], json!(false));
        assert_eq!(toets["ontvankelijk"], json!(true));
        assert!(!toets["bevindingen"].as_array().unwrap().is_empty());
        let mut bevindingen = verschoonbaar.clone();
        bevindingen.extend(beroep(true));
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &laat.id,
            &bevindingen,
            day("2026-12-10"),
        )
        .unwrap();
        assert_eq!(
            beslist["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
    }

    #[test]
    fn an_objection_by_someone_not_concerned_is_not_admissible() {
        // Awb 7:1, first paragraph, with 8:1 and 1:2: only an interested
        // party objects. The head judges that the objector is none; there
        // is no heroverweging.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let geen = ontvankelijk(&Map::from_iter([(
            "indiener_bezwaarschrift_is_belanghebbende".to_string(),
            json!(false),
        )]));
        let toets = heroverweging(&corpus, &cell, &bezwaar.id, &geen, day("2026-11-15")).unwrap();
        assert_eq!(toets["ontvankelijk"], json!(false));
        assert_eq!(toets["tijdig"], json!(true));
        assert_eq!(toets["reden"], json!("geen_belanghebbende"));
        assert!(toets["bevindingen"].as_array().unwrap().is_empty());
        // Without the head's judgement the cell decides nothing.
        let e = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &Map::new(),
            day("2026-11-15"),
        )
        .unwrap_err();
        assert!(
            e.to_string()
                .contains("indiener_bezwaarschrift_is_belanghebbende"),
            "{e}"
        );
    }

    #[test]
    fn the_reason_follows_the_order_in_which_7_11_tests() {
        // An excused late objection by someone not concerned fails on the
        // interested party, not on the period (Awb 6:11, then 7:1 with 8:1).
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        let laat = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-12-02"),
            day("2026-12-02"),
        )
        .unwrap();
        let oordeel = ontvankelijk(&Map::from_iter([
            (
                "indiener_bezwaarschrift_niet_in_verzuim".to_string(),
                json!(true),
            ),
            (
                "indiener_bezwaarschrift_is_belanghebbende".to_string(),
                json!(false),
            ),
        ]));
        let toets = heroverweging(&corpus, &cell, &laat.id, &oordeel, day("2026-12-10")).unwrap();
        assert_eq!(toets["reden"], json!("geen_belanghebbende"));

        // An objection against the decision on objection fails on the
        // contested decision (Awb 7:1, first paragraph, under a).
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &laat.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-10"),
        )
        .unwrap();
        let op_bezwaar = beslist["beslissing"]["id"].as_str().unwrap().to_string();
        let tegen = bezwaren(
            &corpus,
            &mut cell,
            &op_bezwaar,
            &bezwaar_velden("2026-12-11"),
            day("2026-12-11"),
        )
        .unwrap();
        let toets = heroverweging(
            &corpus,
            &cell,
            &tegen.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-12"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(false));
        assert_eq!(toets["reden"], json!("genomen_in_bezwaar"));
    }

    #[test]
    fn the_form_of_the_decision_on_objection_asks_its_own_findings() {
        let corpus = corpus();
        let cell = corpus.cell().unwrap();
        let vormen = vormen(&corpus, &cell, day("2026-11-15")).unwrap();
        let namen: Vec<&str> = vormen["beslissing_op_bezwaar"]["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["naam"].as_str())
            .collect();
        assert_eq!(
            namen,
            [
                "indiener_bezwaarschrift_is_belanghebbende",
                "indiener_bezwaarschrift_niet_in_verzuim",
                // Awb 7:12, first paragraph: the ground for not hearing.
                "grond_afzien_van_horen"
            ]
        );
    }

    #[test]
    fn a_second_objection_against_a_replaced_decision_is_recorded_too() {
        // Two objections against one grant. On the first, the head finds the
        // profession anew and a refusal takes the grant's place. On the
        // second, the same finding replaces the grant once more. The cell
        // records that as well (RFC-062): which replacement stands is for
        // whoever reads the chronicle.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-13"),
        )
        .unwrap();
        let verleend = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &bevindingen(),
            day("2026-10-20"),
        )
        .unwrap()
        .besluit;
        assert_eq!(verleend.outputs["verlof_verleend"], json!(true));
        let velden = bezwaar_velden("2026-11-01");
        let eerste =
            bezwaren(&corpus, &mut cell, &verleend.id, &velden, day("2026-11-01")).unwrap();
        let tweede =
            bezwaren(&corpus, &mut cell, &verleend.id, &velden, day("2026-11-02")).unwrap();
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &eerste.id,
            &ontvankelijk(&beroep(false)),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(
            beslist["nieuw_besluit"]["outputs"]["verlof_verleend"],
            json!(false)
        );
        let vastgelegd = cell.grams().len();
        // The second is admissible, and so is the decision on it.
        let toets = heroverweging(
            &corpus,
            &cell,
            &tweede.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-16"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(true));
        let opnieuw = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &tweede.id,
            &ontvankelijk(&beroep(false)),
            day("2026-11-16"),
        )
        .unwrap();
        assert_eq!(
            opnieuw["nieuw_besluit"]["outputs"]["verlof_verleend"],
            json!(false)
        );
        assert!(cell.grams().len() > vastgelegd);
    }

    #[test]
    fn a_second_leave_in_the_school_year_stays_refused_on_objection() {
        // Ongegrond: the second leave this school year is refused (art. 13a,
        // once per school year). The heroverweging gives the same outcome,
        // so the refusal stands.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-13"),
        )
        .unwrap();
        besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &bevindingen(),
            day("2026-10-20"),
        )
        .unwrap();
        let mut later = aanvraag("2027-05-14");
        later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
        let tweede = aanvragen(&corpus, &mut cell, &later, day("2026-10-21")).unwrap();
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &tweede.id,
            &bevindingen(),
            day("2026-10-22"),
        )
        .unwrap()
        .besluit;
        assert_eq!(geweigerd.outputs["verlof_verleend"], json!(false));
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &geweigerd.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let toets = heroverweging(
            &corpus,
            &cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(true));
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let uit = &beslist["beslissing"]["outputs"];
        assert_eq!(uit["heroverweging_geeft_aanleiding"], json!(false));
        assert_eq!(uit["bestreden_besluit_herroepen"], json!(false));
        assert!(beslist["nieuw_besluit"].is_null());
    }

    #[test]
    fn a_grant_revoked_on_objection_no_longer_counts_on_the_objection_against_the_refusal() {
        // Scenario 6, the owner's case: leave A is granted, leave B in the
        // same school year is refused because A counts. On an objection
        // against A the head judges the profession anew, so A is revoked.
        // On the objection against B art. 13a is applied anew; A no longer
        // counts, and B is granted. The cell answered the term itself.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-14"),
        )
        .unwrap();
        let a = besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        assert_eq!(a.outputs["verlof_verleend"], json!(true));
        let mut later = aanvraag("2027-05-14");
        later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
        let tweede = aanvragen(&corpus, &mut cell, &later, day("2026-10-14")).unwrap();
        let b = besluiten(
            &corpus,
            &mut cell,
            &tweede.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap();
        assert_eq!(b.besluit.outputs["verlof_verleend"], json!(false));
        let antwoord = |w: &Value, begrip: &str| {
            w["antwoorden"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["begrip"] == json!(begrip))
                .cloned()
                .unwrap_or_else(|| panic!("{begrip}: {w}"))
        };
        let waarom_b = serde_json::to_value(&b.waarom).unwrap();
        assert_eq!(
            antwoord(&waarom_b, "verlof_al_verleend_in_schooljaar")["waarde"],
            json!(true)
        );

        // Against A: the head finds the profession anew, A is revoked.
        let tegen_a = bezwaren(
            &corpus,
            &mut cell,
            &a.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let op_a = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &tegen_a.id,
            &ontvankelijk(&beroep(false)),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(
            op_a["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        assert_eq!(
            op_a["nieuw_besluit"]["outputs"]["verlof_verleend"],
            json!(false)
        );

        // Against B: admissible, and the head is not asked the term the cell
        // answers.
        let tegen_b = bezwaren(
            &corpus,
            &mut cell,
            &b.besluit.id,
            &bezwaar_velden("2026-11-20"),
            day("2026-11-20"),
        )
        .unwrap();
        let toets = heroverweging(
            &corpus,
            &cell,
            &tegen_b.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-01"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(true));
        let gevraagd: Vec<&str> = toets["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["naam"].as_str().unwrap())
            .collect();
        assert!(!gevraagd.contains(&"verlof_al_verleend_in_schooljaar"));
        let op_b = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &tegen_b.id,
            &ontvankelijk(&Map::new()),
            day("2026-12-01"),
        )
        .unwrap();
        assert_eq!(
            op_b["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        assert_eq!(
            op_b["nieuw_besluit"]["outputs"]["verlof_verleend"],
            json!(true)
        );

        // Why: one node per term the cell answers. The school is in
        // Utrecht, which the head's policy needs for the holidays; the
        // earlier leave, read up to the objection against B, is "nee".
        let beslissing = op_b["beslissing"]["id"].as_str().unwrap();
        let antwoorden = op_b["waarom"]["antwoorden"].as_array().unwrap();
        assert_eq!(antwoorden.len(), 4, "{antwoorden:?}");
        assert_eq!(
            antwoord(&op_b["waarom"], "gemeente_van_vestiging")["waarde"],
            json!("Utrecht")
        );
        let antwoord = &antwoord(&op_b["waarom"], "verlof_al_verleend_in_schooljaar");
        assert_eq!(
            antwoord["begrip"],
            json!("verlof_al_verleend_in_schooljaar")
        );
        assert_eq!(antwoord["waarde"], json!(false));
        assert_eq!(antwoord["door"], json!(SCHOOL));
        assert_eq!(
            antwoord["reductie"],
            json!("reductie_verlof_al_verleend_in_schooljaar")
        );
        assert_eq!(antwoord["geldig_vanaf"], json!("2026-08-01"));
        assert_eq!(antwoord["tot_en_met"], json!(tegen_b.id));
        // The trace of the decision holds how the school answered, under
        // its answer: the aggregates its reduction read, each played.
        let spoor = op_b["waarom"]["spoor"].as_str().unwrap();
        assert!(spoor.contains("the aggregate of"), "{spoor}");
        assert!(
            op_b["waarom"]["ingevuld"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["term"] == json!("verlof_al_verleend_in_schooljaar")
                    && f["filled_by"]["answer"]["answers"][0]["law_id"]
                        == json!("reductie_verlof_al_verleend_in_schooljaar"))
        );

        // How the school answered: the reduction reads the aggregates up to
        // the objection against B, without B. A does not count: the decision
        // on the objection against it revokes it (Awb 7:11 lid 2, as an
        // effect), so its step never runs. The refusal in its place is a
        // decision of its own, an aggregate of its own: it grants no leave.
        let hoe = hoe_beantwoord(
            &corpus,
            &cell,
            beslissing,
            "verlof_al_verleend_in_schooljaar",
        )
        .unwrap();
        let eerst = &hoe["antwoorden"][0];
        assert_eq!(
            eerst["uitvoer"]["verlof_al_verleend_in_schooljaar"],
            json!(false)
        );
        let spoor = eerst["spoor"].as_str().unwrap();
        let herroepen_door = op_a["beslissing"]["id"].as_str().unwrap();
        assert!(
            spoor.contains(&format!("{}: revoked by {herroepen_door}", a.id)),
            "{spoor}"
        );
        let in_de_plaats_van = |door: &str| {
            cell.grams()
                .iter()
                .find(|g| g.refers_to.as_deref() == Some(door) && g.basis == a.basis)
                .map(|g| g.id.clone())
                .unwrap()
        };
        let weigering = in_de_plaats_van(herroepen_door);
        assert!(
            spoor.contains(&format!("the aggregate of {weigering}")),
            "{spoor}"
        );
        assert!(
            spoor.contains(&format!(
                "{weigering}: besloten_verleend: false -> false, eerste_verlofdag: null -> \
                 2027-02-01"
            )),
            "{spoor}"
        );

        // The log: one action per chronolexogram, newest first.
        let log = serde_json::to_value(logboek(&corpus, &cell).unwrap()).unwrap();
        let log = log.as_array().unwrap();
        assert_eq!(log.len(), cell.grams().len());
        // Newest are the announcements: of the decision on the objection,
        // and with it of the grant it took in B's place (Awb 7:12).
        let verlening = in_de_plaats_van(beslissing);
        assert_eq!(log[0]["gram"]["kind"], json!("BEKENDMAKING"));
        assert_eq!(log[0]["gram"]["refers_to"], json!(verlening));
        assert_eq!(log[1]["gram"]["kind"], json!("BEKENDMAKING"));
        assert_eq!(log[1]["gram"]["refers_to"], json!(beslissing));
        assert_eq!(log[2]["gram"]["id"], json!(verlening));
        let laatste = &log[3];
        assert_eq!(laatste["gram"]["id"], json!(beslissing));
        // Its reason is the objection against B, which led to the decision
        // on it; that decision led to the grant in B's place and to its
        // announcement.
        assert_eq!(laatste["gram"]["refers_to"], json!(tegen_b.id));
        let handeling = |id: &str| log.iter().find(|h| h["gram"]["id"] == json!(id)).unwrap();
        assert_eq!(handeling(&tegen_b.id)["leidde_tot"], json!([beslissing]));
        assert_eq!(
            handeling(beslissing)["leidde_tot"],
            json!([verlening, log[1]["gram"]["id"]])
        );
        // An application is no decision, and has no chain.
        assert!(handeling(&eerste.id)["waarom"].is_null());

        // The chain: Awb 7:11 runs, and under the heroverweging it calls
        // art. 13a, where the cell answers "nee", read up to the objection.
        let keten = &laatste["waarom"]["keten"];
        assert_eq!(keten[0]["soort"], json!("artikel"));
        assert_eq!(keten[0]["artikel"], json!("7:11"));
        let heroverweging = vind(keten, &|s| {
            s["naam"] == json!("heroverweging_geeft_aanleiding")
        })
        .unwrap();
        assert_eq!(heroverweging["waarde"], json!(true));
        let art13a = vind(&heroverweging["stappen"], &|s| {
            s["soort"] == json!("artikel") && s["artikel"] == json!("13a")
        })
        .unwrap();
        assert_eq!(art13a["wet"], json!(LAW));
        let antwoord = vind(&art13a["stappen"], &|s| {
            s["naam"] == json!("verlof_al_verleend_in_schooljaar")
        })
        .unwrap();
        assert_eq!(antwoord["soort"], json!("begrip"));
        assert_eq!(antwoord["waarde"], json!(false));
        // The head's binding (art. 2 of his policy), with the school's
        // answer (RFC-048).
        let binding = &antwoord["ingevuld_door"]["answer"];
        assert_eq!(
            (&binding["law_id"], &binding["article"]),
            (
                &json!("fictief_beleid_vakantieverlof_obs_de_klimop"),
                &json!("2")
            )
        );
        let door = &binding["answers"][0];
        assert_eq!(door["answerer"], json!(SCHOOL));
        assert_eq!(door["answer"], json!("verlof_al_verleend_in_schooljaar"));
        assert_eq!(
            door["law_id"],
            json!("reductie_verlof_al_verleend_in_schooljaar")
        );
        assert_eq!(door["last_record"], json!(tegen_b.id));
        // The first time the decision asked the cell this term.
        assert_eq!(antwoord["keer"], json!(0));
        // The head's finding, and a hook with its effect.
        let beroep = vind(&art13a["stappen"], &|s| {
            s["naam"] == json!("specifieke_aard_beroep_ouder")
        })
        .unwrap();
        assert_eq!(beroep["ingevuld_door"], json!("finding"));
        let hook = vind(keten, &|s| {
            s["soort"] == json!("hook") && s["artikel"] == json!("6:7")
        })
        .unwrap();
        assert_eq!(hook["stappen"][0]["naam"], json!("termijn_weken"));
        // Hook 6:9 reads the objection's own facts, which the decision is
        // not passed: it determines nothing there and leaves no step.
        assert!(vind(keten, &|s| s["artikel"] == json!("6:9")).is_none());
        // Arithmetic and variable resolution leave no step.
        let tekst = keten.to_string();
        assert!(
            !tekst.contains("DATE_DIFF") && !tekst.contains("\"resolve\""),
            "{tekst}"
        );
    }

    #[test]
    fn leave_in_the_christmas_holiday_is_refused_without_a_judgement_of_the_head() {
        // Scenario 7: leave from 21 to 23 December 2026, in the
        // kerstvakantie of region midden. The head finds the profession of a
        // parent and nothing else; the cell answers that the leave does not
        // fall outside the school holidays, from the school's vestiging in
        // Utrecht and the regeling.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let mut kerst = aanvraag("2026-12-23");
        kerst.insert("eerste_verlofdag".into(), json!("2026-12-21"));
        let app = aanvragen(&corpus, &mut cell, &kerst, day("2026-10-14")).unwrap();
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap();
        assert_eq!(besluit.besluit.outputs["verlof_verleend"], json!(false));
        assert_eq!(
            besluit.waarom.as_ref().unwrap().bevindingen,
            ["specifieke_aard_beroep_ouder"]
        );
        let id = besluit.besluit.id.as_str();

        // Why: the cell's answer where the school is established, read up
        // to the application. Whether the leave falls outside the school
        // holidays is no answer of the cell: the head's policy computes it
        // from the regeling and the school's rooster (art. 3).
        let gemeente = besluit
            .waarom
            .as_ref()
            .unwrap()
            .antwoorden
            .iter()
            .find(|a| a["begrip"] == json!("gemeente_van_vestiging"))
            .unwrap_or_else(|| panic!("{:?}", besluit.waarom.as_ref().unwrap().antwoorden));
        assert_eq!(gemeente["waarde"], json!("Utrecht"));
        assert_eq!(gemeente["door"], json!(SCHOOL));
        assert_eq!(gemeente["reductie"], json!("reductie_plaats_van_vestiging"));
        assert_eq!(gemeente["tot_en_met"], json!(app.id));
        assert!(
            !besluit
                .waarom
                .as_ref()
                .unwrap()
                .antwoorden
                .iter()
                .any(|a| a["begrip"] == json!("verlof_valt_buiten_schoolvakanties"))
        );

        // In the log's chain: art. 13a runs, and the term is one step,
        // filled in by the head's policy.
        let log = serde_json::to_value(logboek(&corpus, &cell).unwrap()).unwrap();
        // The newest entry is the decision's announcement, then the decision.
        let keten = &log[1]["waarom"]["keten"];
        assert_eq!(keten[0]["artikel"], json!(ARTICLE));
        let stap = vind(keten, &|s| {
            s["naam"] == json!("verlof_valt_buiten_schoolvakanties")
        })
        .unwrap();
        assert_eq!(stap["soort"], json!("begrip"));
        assert_eq!(stap["waarde"], json!(false));
        assert_eq!(
            stap["ingevuld_door"]["regulation"],
            json!({ "law_id": "fictief_beleid_vakantieverlof_obs_de_klimop", "article": "3" })
        );
        // Under it the regio of the school, from the cell's answer where it
        // is established (RFC-048).
        let gemeente_stap = vind(&stap["stappen"], &|s| {
            s["naam"] == json!("gemeente_van_vestiging")
        })
        .unwrap();
        assert_eq!(gemeente_stap["waarde"], json!("Utrecht"));
        // And the region and the holiday the leave falls in: the
        // kerstvakantie the regeling sets for the school year.
        let regio = vind(&stap["stappen"], &|s| {
            s["naam"] == json!("regio_van_school")
        })
        .unwrap();
        assert_eq!(regio["waarde"], json!("Midden"));
        let kerst = vind(&stap["stappen"], &|s| {
            s["naam"] == json!("kerstvakantie_eerste_dag")
        })
        .unwrap();
        assert_eq!(kerst["waarde"], json!("2026-12-19"));
        assert_eq!(
            gemeente_stap["ingevuld_door"]["answer"]["answers"][0]["answerer"],
            json!(SCHOOL)
        );
        // The school's own record of its establishment is the oldest in the
        // log, without a chain.
        let n = log.as_array().unwrap().len();
        assert_eq!(log[n - 1]["gram"]["kind"], json!("VESTIGING"));
        assert!(log[n - 1]["waarom"].is_null());

        // And how the cell answered where the school is: from the aggregate
        // of its vestiging.
        let plaats = hoe_beantwoord(&corpus, &cell, id, "gemeente_van_vestiging").unwrap();
        let k = gemeente["keer"].as_u64().unwrap() as usize;
        let vestiging = &plaats["antwoorden"][k];
        assert_eq!(
            vestiging["reductie"],
            json!("reductie_plaats_van_vestiging")
        );
        assert_eq!(
            vestiging["uitvoer"]["gemeente_van_vestiging"],
            json!("Utrecht")
        );
    }

    #[test]
    fn the_chain_counts_each_answer_and_names_a_cached_call_by_its_output() {
        use regelrecht_engine::{AnswerProvenance, Value as V};
        let anker = |artikel: &str| regelrecht_engine::trace::LegalAnchor {
            law_id: Some(LAW.into()),
            article: Some(artikel.into()),
            ..Default::default()
        };
        // The term, filled by a binding whose input took the answer of the
        // school: one node per answer, under the input (RFC-048).
        let antwoord = || {
            let mut n = PathNode::new(PathNodeType::Resolve, "begrip")
                .with_result(V::Bool(false))
                .with_anchor(anker(ARTICLE));
            n.answer = Some(AnswerProvenance {
                answerer: SCHOOL.into(),
                chronicle: regelrecht_engine::CELL_CHRONICLE.into(),
                answer: "begrip".into(),
                law_id: "reductie".into(),
                article: "1".into(),
                valid_from: "2026-08-01".into(),
                records_read: 1,
                last_record: None,
                last_sequence: None,
            });
            PathNode::new(PathNodeType::OpenTermResolution, "begrip")
                .with_result(V::Bool(false))
                .with_anchor(anker(ARTICLE))
                .with_child(PathNode::new(PathNodeType::Resolve, "antwoord_begrip").with_child(n))
        };
        let actie = |naam: &str| {
            PathNode::new(PathNodeType::Action, naam)
                .with_result(V::Bool(true))
                .with_anchor(anker(ARTICLE))
        };
        let root = PathNode::new(PathNodeType::Article, LAW)
            .with_child(
                actie("a").with_child(antwoord()).with_child(
                    // A call whose result was cached: named by its output.
                    PathNode::new(PathNodeType::CrossLawReference, "andere_wet#uitvoer")
                        .with_child(PathNode::new(PathNodeType::Cached, "andere_wet#uitvoer")),
                ),
            )
            // A marking of a construct the engine cannot translate.
            .with_child(
                PathNode::new(PathNodeType::Article, "untranslatable:x").with_child(antwoord()),
            );
        let spoor = Spoor {
            ingevuld: &[],
            beantwoord: beantwoord(&root),
            eigen: SCHOOL,
        };
        let stappen = serde_json::to_value(stappen_onder(&root, &spoor).unwrap()).unwrap();
        // The second time the term is asked counts on from the first.
        assert_eq!(stappen[0]["stappen"][0]["keer"], json!(0));
        assert_eq!(stappen[1]["keer"], json!(1));
        let aanroep = &stappen[0]["stappen"][1];
        assert_eq!(aanroep["soort"], json!("artikel"));
        assert_eq!(aanroep["wet"], json!("andere_wet"));
        assert_eq!(aanroep["artikel"], json!(""));
        assert_eq!(aanroep["uitvoer"], json!("uitvoer"));
        assert_eq!(aanroep["stappen"], json!([]));
        // The marking leaves no step: what is under it follows directly.
        assert_eq!(stappen[1]["soort"], json!("begrip"));
    }

    #[test]
    fn the_chain_names_each_ground_of_an_act_by_the_article_on_its_node() {
        use regelrecht_engine::trace::{
            ACT_KIND_GROUND, ACT_VARIANT_GROUND, LegalAnchor, TRANSITION_GROUND,
        };
        let grond = |naam: String, wet: &str, artikel: &str| {
            PathNode::new(PathNodeType::Article, naam).with_anchor(LegalAnchor {
                law_id: Some(wet.into()),
                article: Some(artikel.into()),
                ..Default::default()
            })
        };
        let root = PathNode::new(PathNodeType::Article, LAW)
            .with_child(grond(format!("{ACT_KIND_GROUND} BESLUIT"), "awb", "1:3"))
            .with_child(grond(
                format!("{ACT_VARIANT_GROUND} TOEKENNING"),
                LAW,
                ARTICLE,
            ))
            .with_child(grond(
                format!("{ACT_VARIANT_GROUND} awb#AFWIJZING"),
                "awb",
                "4:1",
            ))
            .with_child(grond(format!("{TRANSITION_GROUND} BESLUIT"), LAW, ARTICLE))
            // A ground the engine could not anchor leaves no step, and
            // is not read as a call by the `#` in its name.
            .with_child(PathNode::new(
                PathNodeType::Article,
                format!("{ACT_VARIANT_GROUND} awb#ANDERS"),
            ));
        let spoor = Spoor {
            ingevuld: &[],
            beantwoord: Vec::new(),
            eigen: SCHOOL,
        };
        let stappen = serde_json::to_value(stappen_onder(&root, &spoor).unwrap()).unwrap();
        let stap = |wat: &str, naam: &str, wet: &str, artikel: &str| json!({ "soort": "grondslag", "wat": wat, "naam": naam, "wet": wet, "artikel": artikel });
        assert_eq!(
            stappen,
            json!([
                stap("soort", "BESLUIT", "awb", "1:3"),
                stap("variant", "TOEKENNING", LAW, ARTICLE),
                stap("variant", "awb#AFWIJZING", "awb", "4:1"),
                stap("overgang", "BESLUIT", LAW, ARTICLE),
            ])
        );
    }

    /// Per submission the harness derived: its article, kind, the article
    /// of the decision it asks for, the cell that decides, and the fact of
    /// the receipt of a copy of that decision.
    fn indieningen(a: &Afleiding) -> Vec<(&str, &str, &str, &str, Option<&str>)> {
        a.indieningen
            .iter()
            .map(|i| {
                (
                    i.artikel.as_str(),
                    i.soort.as_str(),
                    i.besluit.as_str(),
                    i.cel.as_str(),
                    i.ontvangst.as_deref(),
                )
            })
            .collect()
    }

    #[test]
    fn what_a_case_needs_follows_from_the_law() {
        // Vakantieverlof: the leave article, the policy that fills its open
        // term, the Awb with its hooks, the reductions the school's catalogue
        // names (RFC-048), what those read: the head's policy with its norm and
        // its bindings, the policy a step of a reduction calls for what a
        // decision means, the regeling and the school's policy on its rooster,
        // and the policy that requires the fact of its vestiging. The Wet op
        // het primair onderwijs is only the regeling's legal basis.
        let verlof = corpus();
        let a = &verlof.afleiding;
        assert_eq!((a.law.as_str(), a.article.as_str()), (LAW, ARTICLE));
        assert_eq!(a.rol, "het hoofd");
        // The submissions the law establishes, each with the cell that
        // decides on it: the application and the objection (7:11) the
        // school, the appeal (8:70) the court, the one other cell whom the
        // article names as who decides. For the court's decision, the fact
        // for receiving a copy of it: the one the law requires whose
        // parameters are all outputs of the judgment.
        assert_eq!(
            indieningen(a),
            [
                (
                    "leerplichtwet_1969#13a",
                    "AANVRAAG",
                    "leerplichtwet_1969#13a",
                    SCHOOL,
                    None
                ),
                (
                    "algemene_wet_bestuursrecht#7:11",
                    "BEZWAAR",
                    "algemene_wet_bestuursrecht#7:11",
                    SCHOOL,
                    None
                ),
                (
                    "algemene_wet_bestuursrecht#8:70",
                    "BEROEP",
                    "algemene_wet_bestuursrecht#8:70",
                    "rechtbank_wilgendaal",
                    Some("algemene_wet_bestuursrecht#8:79#TOEZENDING")
                ),
            ]
        );
        let mut ids = a.regelwerken.clone();
        assert_eq!(ids[0], LAW);
        ids.sort();
        assert_eq!(
            ids,
            [
                "algemene_wet_bestuursrecht",
                "fictief_beleid_schooljaar_obs_de_klimop",
                "fictief_beleid_schooljaargrenzen_obs_de_klimop",
                ROOSTER,
                "fictief_beleid_vakantieverlof_obs_de_klimop",
                "fictief_beleid_verleend_verlof_obs_de_klimop",
                "fictief_beleid_vestiging_obs_de_klimop",
                LAW,
                "reductie_plaats_van_vestiging",
                "reductie_verlof_al_verleend_in_schooljaar",
                "regeling_vaststelling_schoolvakanties_20252030",
            ]
        );

        // The parkeerkaart: art. 49 reads the Regeling, the municipality's
        // policy fills its open term and binds the terms to the answers of
        // the cells, and the Awb; the reductions behind the answers that
        // policy reads. The catalogue of the municipality also names the
        // reductions of the bedrijfsparkeervergunning, but nothing in this
        // case reads their answers, so neither they nor the regelwerken of
        // that case are in it.
        let kaart = casus("gehandicaptenparkeerkaart");
        let a = &kaart.afleiding;
        let bezwaar = a.indiening("algemene_wet_bestuursrecht#7:11").unwrap();
        assert_eq!(bezwaar.cel, "gemeente_wilgendaal");
        assert_eq!(
            a.indiening("algemene_wet_bestuursrecht#8:70")
                .unwrap()
                .ontvangst
                .as_deref(),
            Some("algemene_wet_bestuursrecht#8:79#TOEZENDING")
        );
        // The authority BABW art. 49 names as the one who decides (RFC-002).
        assert_eq!(a.rol, "het college van burgemeester en wethouders");
        let mut ids = a.regelwerken.clone();
        ids.sort();
        assert_eq!(
            ids,
            [
                "algemene_wet_bestuursrecht",
                "beleid_bekendmaking_gemeente_wilgendaal",
                "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal",
                "beleid_geneeskundig_advies_gemeente_wilgendaal",
                "beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal",
                "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw",
                "reductie_geldige_gehandicaptenparkeerkaart",
                "reductie_geneeskundig_advies",
                "reductie_geneeskundig_onderzoek",
                "reductie_openstaande_gehandicaptenparkeerkaarten",
                "regeling_gehandicaptenparkeerkaart",
            ]
        );

        // The bedrijfsparkeervergunning: art. 2 of the fictitious ordinance,
        // its implementing decision that fills its open terms, the policy
        // that binds those to the answers of the cells, and the Awb; the
        // reductions of the catalogues of the municipality, of the Chamber
        // of Commerce and of the accredited service, the policy that
        // requires the Chamber's registrations, and the Wet digitale
        // overheid, which requires the authentications. The municipality's
        // reductions for the parking card are not in it: nothing in this
        // case reads their answers.
        let vergunning = casus("bedrijfsparkeervergunning");
        let a = &vergunning.afleiding;
        assert!(a.indiening("algemene_wet_bestuursrecht#7:11").is_some());
        assert_eq!(a.rol, "het college van burgemeester en wethouders");
        let mut ids = a.regelwerken.clone();
        ids.sort();
        assert_eq!(
            ids,
            [
                "algemene_wet_bestuursrecht",
                "beleid_bedrijfsparkeervergunning_gemeente_wilgendaal",
                "beleid_bekendmaking_gemeente_wilgendaal",
                "beleid_handelsregister_kamer_van_koophandel",
                "beleid_verleende_bedrijfsparkeervergunningen_gemeente_wilgendaal",
                "parkeerverordening_gemeente_wilgendaal",
                "reductie_authenticatie",
                "reductie_bedrijfsparkeervergunning",
                "reductie_vestiging_in_handelsregister",
                "uitvoeringsbesluit_parkeren_gemeente_wilgendaal",
                "wet_digitale_overheid",
            ]
        );
    }

    #[test]
    fn the_preview_of_a_decision_is_the_decision_and_records_nothing() {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-13"),
        )
        .unwrap();
        let vastgelegd = cell.grams().len();
        let op = day("2026-10-20");
        let voorlopig = |b: &Map<String, Value>| {
            voorvertoning_besluit(&corpus, &cell, &app.id, b, op)
                .unwrap()
                .voorlopig
                .unwrap()
        };
        let verleend = voorlopig(&beroep(true));
        assert_eq!(verleend.besluit.outputs["verlof_verleend"], json!(true));
        let voorlopig = voorlopig(&beroep(false));
        // A finding not given yet: refused, as the decision itself would be.
        let zonder = voorvertoning_besluit(&corpus, &cell, &app.id, &Map::new(), op).unwrap();
        let e = zonder.geweigerd.unwrap();
        assert!(e.contains("specifieke_aard_beroep_ouder"), "{e}");
        // The cell answers both of its terms for February 2027.
        assert!(zonder.stil.is_empty());
        assert_eq!(cell.grams().len(), vastgelegd);

        // Without the explanation: the same outcome, and no `waarom`.
        let kaal = voorvertoning(
            &corpus,
            &cell,
            &app.id,
            None,
            &beroep(false),
            op,
            Uitleg::Zonder,
        )
        .unwrap()
        .voorlopig
        .unwrap();
        assert_eq!(kaal.besluit.outputs, voorlopig.besluit.outputs);
        assert!(kaal.waarom.is_none());
        assert!(serde_json::to_value(&kaal).unwrap().get("waarom").is_none());
        assert_eq!(cell.grams().len(), vastgelegd);

        let genomen = besluiten(&corpus, &mut cell, &app.id, &beroep(false), op).unwrap();
        assert_eq!(voorlopig.besluit.outputs, genomen.besluit.outputs);
        assert_eq!(
            serde_json::to_value(&voorlopig.waarom.unwrap().keten).unwrap(),
            serde_json::to_value(&genomen.waarom.unwrap().keten).unwrap()
        );
        // The decision and its announcement.
        assert_eq!(cell.grams().len(), vastgelegd + 2);
    }

    #[test]
    fn the_preview_of_a_decision_on_objection_is_that_decision_and_records_nothing() {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let besluit = geweigerd(&corpus, &mut cell);
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let vastgelegd = cell.grams().len();
        let op = day("2026-11-15");
        let voorlopig = |b: &Map<String, Value>| {
            voorvertoning_op_bezwaar(&corpus, &cell, &bezwaar.id, &ontvankelijk(b), op)
                .unwrap()
                .voorlopig
                .unwrap()
        };
        let ongegrond = voorlopig(&Map::new());
        assert_eq!(
            ongegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(false)
        );
        assert!(ongegrond["nieuw_besluit"].is_null());
        let voorlopig = voorlopig(&beroep(true));
        assert_eq!(cell.grams().len(), vastgelegd);

        let genomen = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&beroep(true)),
            op,
        )
        .unwrap();
        assert_eq!(
            voorlopig["beslissing"]["outputs"]["heroverweging_geeft_aanleiding"],
            json!(true)
        );
        for pad in ["/nieuw_besluit/outputs/verlof_verleend", "/waarom/keten"] {
            assert_eq!(voorlopig.pointer(pad), genomen.pointer(pad), "{pad}");
        }
        let herroepen = "/beslissing/outputs/bestreden_besluit_herroepen";
        assert_eq!(voorlopig.pointer(herroepen), Some(&json!(true)));
        assert_eq!(voorlopig.pointer(herroepen), genomen.pointer(herroepen));
        // The decision on the objection, the grant it took in the refusal's
        // place, and the announcement of each (Awb 7:12).
        assert_eq!(cell.grams().len(), vastgelegd + 4);
    }

    /// Leave from 20 to 22 December 2027, applied for on 14 October 2026:
    /// school year 2027–2028, which the school's holiday rooster does not
    /// reach yet.
    fn kerst_2027(corpus: &Corpus, cell: &mut Cellen) -> Gram {
        let mut velden = aanvraag("2027-12-22");
        velden.insert("eerste_verlofdag".into(), json!("2027-12-20"));
        aanvragen(corpus, cell, &velden, day("2026-10-14")).unwrap()
    }

    fn namen(velden: &[Value]) -> Vec<&str> {
        velden.iter().map(|v| v["naam"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_term_the_cell_leaves_silent_is_asked_of_the_head() {
        // The bug from production: the cell answers
        // verlof_valt_buiten_schoolvakanties, so the form hid it, but for
        // 2027–2028 its reduction answers null. The head's policy then
        // leaves the case to him (art. 4, RFC-048 §2), and the preview asks
        // that judgement.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = kerst_2027(&corpus, &mut cell);
        let op = day("2026-10-14");
        let term = "verlof_valt_buiten_schoolvakanties_volgens_hoofd";

        let zonder = voorvertoning_besluit(&corpus, &cell, &app.id, &beroep(true), op).unwrap();
        assert_eq!(namen(&zonder.stil), [term]);
        assert_eq!(
            zonder.stil[0]["basis"],
            json!("fictief_beleid_vakantieverlof_obs_de_klimop#3")
        );
        assert!(zonder.voorlopig.is_none());
        assert!(zonder.geweigerd.unwrap().contains(term));

        // With the head's judgement the preview decides, and the term stays
        // on the form.
        let mut oordeel = beroep(true);
        oordeel.insert(term.into(), json!(false));
        let met = voorvertoning_besluit(&corpus, &cell, &app.id, &oordeel, op).unwrap();
        assert_eq!(namen(&met.stil), [term]);
        let voorlopig = met.voorlopig.unwrap();
        assert_eq!(voorlopig.besluit.outputs["verlof_verleend"], json!(false));

        // The real decision takes the judgement too, and comes out the same.
        let genomen = besluiten(&corpus, &mut cell, &app.id, &oordeel, op).unwrap();
        assert_eq!(genomen.besluit.outputs, voorlopig.besluit.outputs);
        assert!(
            genomen
                .waarom
                .as_ref()
                .unwrap()
                .bevindingen
                .contains(&term.to_string())
        );
    }

    /// A home care business in the city centre (the case's third
    /// registration) with two valid permits applies for a third and is
    /// refused on the maximum: the college found the hardship clause (art. 6
    /// of the parking ordinance) not to apply. The business objects. The
    /// cells as they stand then, and the objection.
    fn hardheid_bezwaar(corpus: &Corpus) -> (Cellen, String) {
        let mut cell = corpus.cell().unwrap();
        let hardheid = "toepassing_leidt_tot_onaanvaardbare_gevolgen";
        let mut besluit = None;
        for (kenteken, dag) in [
            ("ZZ-001-Z", "2026-10-20"),
            ("ZZ-002-Z", "2026-10-22"),
            ("ZZ-003-Z", "2026-10-27"),
        ] {
            let mut velden = vb_aanvraag(corpus);
            velden.insert("kvk_nummer".into(), json!("99990044"));
            velden.insert("naam_aanvrager".into(), json!("Thuiszorg De Linde"));
            velden.insert("kenteken".into(), json!(kenteken));
            let app = aanvragen(corpus, &mut cell, &velden, day(dag)).unwrap();
            let bevindingen = map(json!({ hardheid: false }));
            besluit = Some(besluiten(corpus, &mut cell, &app.id, &bevindingen, day(dag)).unwrap());
        }
        let besluit = besluit.unwrap().besluit;
        assert_eq!(
            besluit.outputs["bedrijfsparkeervergunning_verleend"],
            json!(false)
        );
        let mut velden = vb_indiening(corpus, "BEZWAAR");
        velden.extend(map(json!({
            "naam_indiener": "Thuiszorg De Linde",
            "gronden_bezwaar_of_beroep": "de wijkverpleging rijdt dagelijks met drie auto's naar cliënten",
            "dagtekening_bezwaar_of_beroepschrift": "2026-11-01",
        })));
        let bezwaar = bezwaren(corpus, &mut cell, &besluit.id, &velden, day("2026-11-01")).unwrap();
        (cell, bezwaar.id)
    }

    #[test]
    fn the_preview_on_objection_takes_a_finding_a_policy_declares() {
        // The hardship clause is an open term of art. 6, which fills a term
        // of the deciding art. 2. The preview took it for one a policy
        // leaves to the college once the case reaches it, and dropped it;
        // the decision on objection then took the earlier finding, so the
        // preview stayed unfounded whatever the college found anew.
        let corpus = casus("bedrijfsparkeervergunning");
        let op = day("2026-11-20");
        let herroepen = "/beslissing/outputs/bestreden_besluit_herroepen";
        for oordeel in [true, false] {
            let bevindingen =
                map(json!({ "toepassing_leidt_tot_onaanvaardbare_gevolgen": oordeel }));
            let (mut cell, bezwaar) = hardheid_bezwaar(&corpus);
            let voorlopig =
                voorvertoning_op_bezwaar(&corpus, &cell, &bezwaar, &ontvankelijk(&bevindingen), op)
                    .unwrap()
                    .voorlopig
                    .unwrap();
            let genomen = beslissen_op_bezwaar(
                &corpus,
                &mut cell,
                &bezwaar,
                &ontvankelijk(&bevindingen),
                op,
            )
            .unwrap();
            assert_eq!(
                voorlopig.pointer(herroepen),
                Some(&json!(oordeel)),
                "{oordeel}"
            );
            for pad in [herroepen, "/nieuw_besluit/outputs", "/waarom/keten"] {
                assert_eq!(
                    voorlopig.pointer(pad),
                    genomen.pointer(pad),
                    "{oordeel}: {pad}"
                );
            }
        }
    }

    #[test]
    fn the_preview_after_a_judgment_takes_a_finding_a_policy_declares() {
        // As above, deciding on the objection again after a judgment: the
        // objection unfounded, the court annuls and orders a new decision,
        // and the college finds the hardship clause anew.
        let corpus = casus("bedrijfsparkeervergunning");
        let (mut cell, bezwaar) = hardheid_bezwaar(&corpus);
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar,
            &ontvankelijk(&Map::new()),
            day("2026-11-20"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap().to_string();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &op_bezwaar, &velden, day("2026-12-01")).unwrap();
        let mut gegrond = uitspraak_bevindingen(&corpus, &[]);
        gegrond.extend(map(json!({
            "rechtsregel_geschonden": true,
            "geschonden_rechtsregel": "artikel 3:46 van de Algemene wet bestuursrecht",
            "rechtsgevolgen_in_stand": false,
            "uitspraak_treedt_in_de_plaats": false,
            "termijn_nieuw_besluit": "2027-02-25",
        })));
        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &gegrond,
            day("2027-01-11"),
        )
        .unwrap();
        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(ontvangst.fields["opdracht_nieuw_besluit"], json!(true));

        let op = day("2027-01-18");
        let bevindingen = map(json!({ "toepassing_leidt_tot_onaanvaardbare_gevolgen": true }));
        let voorlopig = voorvertoning_na_uitspraak(
            &corpus,
            &cell,
            &ontvangst.id,
            &ontvankelijk(&bevindingen),
            op,
        )
        .unwrap()
        .voorlopig
        .unwrap();
        let genomen = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &ontvangst.id,
            &ontvankelijk(&bevindingen),
            op,
        )
        .unwrap();
        let herroepen = "/beslissing/outputs/bestreden_besluit_herroepen";
        assert_eq!(voorlopig.pointer(herroepen), Some(&json!(true)));
        for pad in [herroepen, "/nieuw_besluit/outputs", "/waarom/keten"] {
            assert_eq!(voorlopig.pointer(pad), genomen.pointer(pad), "{pad}");
        }
    }

    #[test]
    fn a_silent_term_is_asked_on_objection_too() {
        // Refused on the profession, so the decision never asked the cell. At
        // the heroverweging the head finds the profession anew; then art. 13a
        // asks the term the cell is silent on, and the policy asks the head.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = kerst_2027(&corpus, &mut cell);
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &beroep(false),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let op = day("2026-11-15");
        let term = "verlof_valt_buiten_schoolvakanties_volgens_hoofd";
        let zonder = voorvertoning_op_bezwaar(
            &corpus,
            &cell,
            &bezwaar.id,
            &ontvankelijk(&beroep(true)),
            op,
        )
        .unwrap();
        assert_eq!(namen(&zonder.stil), [term]);
        assert!(zonder.voorlopig.is_none());

        let mut oordeel = beroep(true);
        oordeel.insert(term.into(), json!(true));
        let met =
            voorvertoning_op_bezwaar(&corpus, &cell, &bezwaar.id, &ontvankelijk(&oordeel), op)
                .unwrap()
                .voorlopig
                .unwrap();
        let genomen =
            beslissen_op_bezwaar(&corpus, &mut cell, &bezwaar.id, &ontvankelijk(&oordeel), op)
                .unwrap();
        let verleend = "/nieuw_besluit/outputs/verlof_verleend";
        assert_eq!(met.pointer(verleend), Some(&json!(true)));
        assert_eq!(met.pointer(verleend), genomen.pointer(verleend));
    }

    #[test]
    fn a_silent_term_is_asked_when_deciding_again_after_a_judgment() {
        // Leave in 2027–2028, which the school's holiday rooster does not
        // reach. Refused on the profession and the objection unfounded, so
        // neither decision asked the cell. The court annuls and orders a new
        // decision; deciding again, the head finds the profession anew, and
        // then art. 13a asks the term the cell is silent on.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = kerst_2027(&corpus, &mut cell);
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &beroep(false),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap().to_string();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &op_bezwaar, &velden, day("2026-12-01")).unwrap();
        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &uitspraak_bevindingen(&corpus, &[]),
            day("2027-01-11"),
        )
        .unwrap();
        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();

        let op = day("2027-01-18");
        let term = "verlof_valt_buiten_schoolvakanties_volgens_hoofd";
        let zonder = voorvertoning_na_uitspraak(
            &corpus,
            &cell,
            &ontvangst.id,
            &ontvankelijk(&beroep(true)),
            op,
        )
        .unwrap();
        assert_eq!(namen(&zonder.stil), [term]);
        assert_eq!(
            zonder.stil[0]["basis"],
            json!("fictief_beleid_vakantieverlof_obs_de_klimop#3")
        );
        assert!(zonder.voorlopig.is_none());
        assert!(zonder.geweigerd.unwrap().contains(term));

        let mut oordeel = beroep(true);
        oordeel.insert(term.into(), json!(true));
        let met =
            voorvertoning_na_uitspraak(&corpus, &cell, &ontvangst.id, &ontvankelijk(&oordeel), op)
                .unwrap()
                .voorlopig
                .unwrap();
        let genomen = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &ontvangst.id,
            &ontvankelijk(&oordeel),
            op,
        )
        .unwrap();
        let verleend = "/nieuw_besluit/outputs/verlof_verleend";
        assert_eq!(met.pointer(verleend), Some(&json!(true)));
        assert_eq!(met.pointer(verleend), genomen.pointer(verleend));
    }

    /// The case `gehandicaptenparkeerkaart`, with its example values.
    fn kaart() -> (Corpus, Cellen) {
        let corpus = casus("gehandicaptenparkeerkaart");
        let cell = corpus.cell().unwrap();
        (corpus, cell)
    }

    /// The parking card case where the GGD examined two applicants on 9
    /// October: the example applicant has a long-term walking limitation,
    /// [`ZONDER_CRITERIUM`] meets no criterion. The day is the same, so only
    /// the BSN tells their advices apart.
    fn kaart_onderzocht() -> (Corpus, Cellen) {
        let (corpus, mut cell) = kaart();
        let voorbeeld = vb_aanvraag(&corpus)["bsn_aanvrager"].clone();
        for (bsn, loopbeperking) in [
            (voorbeeld.as_str().unwrap(), true),
            (ZONDER_CRITERIUM, false),
        ] {
            record_fact(
                &corpus,
                &mut cell,
                "ggd_wilgendaal",
                ADVIES,
                &advies(bsn, "2026-10-09", loopbeperking),
                day("2026-10-09"),
            )
            .unwrap();
        }
        (corpus, cell)
    }

    /// Apply with the case's example values on `aangevraagd` and decide on
    /// `besloten` with its example findings, `loopbeperking` changed.
    fn kaart_besluit(
        corpus: &Corpus,
        cell: &mut Cellen,
        aangevraagd: &str,
        besloten: &str,
        loopbeperking: bool,
    ) -> Besluit {
        let app = aanvragen(corpus, cell, &vb_aanvraag(corpus), day(aangevraagd)).unwrap();
        let mut bevindingen = vb_bevindingen(corpus);
        bevindingen.insert(
            "langdurige_loopbeperking_volgens_college".into(),
            json!(loopbeperking),
        );
        besluiten(corpus, cell, &app.id, &bevindingen, day(besloten)).unwrap()
    }

    /// The fact that the college handed out a card (the policy on issued
    /// cards, art. 5): an act of the kind AFGIFTE (BABW art. 51, RFC-062).
    const UITGEREIKT: &str =
        "beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#5#AFGIFTE";

    /// The judgments of art. 2 lid 2 of the Regeling, which whoever hands
    /// out the card records with it.
    const OORDELEN: [&str; 3] = [
        "geneeskundig_onderzoek_achterwege_gelaten",
        "bekend_dat_aanvrager_nog_steeds_voldoet",
        "keurende_instantie_oordeelt_dat_aanvrager_nog_steeds_voldoet",
    ];

    /// The fact that the college ordered a card (the policy on issued
    /// cards, art. 5): an act of the kind BESTELLING.
    const BESTELD: &str =
        "beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#5#BESTELLING";

    /// The college orders the card `besluit` granted and hands it out, both
    /// on `op`, with the judgments of [`OORDELEN`] named in `waar` true and
    /// the others false. Article 5 of the policy on issued cards makes both
    /// possible after the grant and requires neither: the order and the
    /// issue both refer to the decision, and the issue holds the
    /// applicant and the date of the application from the decision. The
    /// hooks on AFGIFTE give its outputs: whether the card may be issued
    /// (Regeling art. 2) and the end of its validity (BABW art. 51).
    fn uitreiken(
        corpus: &Corpus,
        cell: &mut Cellen,
        besluit: &str,
        op: &str,
        waar: &[&str],
    ) -> Gram {
        let geen = Map::new();
        let bestelling = Recording::of(BESTELD, &geen)
            .by(Some("gemeente_wilgendaal"))
            .referring_to(Some(besluit));
        record(corpus, cell, bestelling, day(op)).unwrap();
        let velden: Map<String, Value> = OORDELEN
            .iter()
            .map(|o| ((*o).to_string(), json!(waar.contains(o))))
            .collect();
        let recording = Recording::of(UITGEREIKT, &velden)
            .by(Some("gemeente_wilgendaal"))
            .referring_to(Some(besluit));
        record(corpus, cell, recording, day(op))
            .map(Recorded::into_gram)
            .unwrap()
    }

    fn kaart_bezwaar(corpus: &Corpus, cell: &mut Cellen, besluit: &str, op: &str) -> Gram {
        let mut velden = vb_indiening(corpus, "BEZWAAR");
        velden.insert("dagtekening_bezwaar_of_beroepschrift".into(), json!(op));
        bezwaren(corpus, cell, besluit, &velden, day(op)).unwrap()
    }

    /// The fact of the advice (the municipality's fictitious policy, art.
    /// 5), and the applicant of the case whose advice finds no criterion.
    const ADVIES: &str =
        "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";
    const ZONDER_CRITERIUM: &str = "999990068";

    /// An advice on `bsn` of an examination on `onderzocht`: only a
    /// long-term walking limitation, or none.
    fn advies(bsn: &str, onderzocht: &str, loopbeperking: bool) -> Map<String, Value> {
        map(json!({
            "bsn_aanvrager": bsn,
            "datum_onderzoek": onderzocht,
            "langdurige_loopbeperking": loopbeperking,
            "continu_afhankelijk_van_hulp_bestuurder": false,
            "permanent_rolstoelgebonden": false,
            "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
        }))
    }

    #[test]
    fn parkeerkaart_own_fields_leave_out_hooks_and_derived_data() {
        let (corpus, mut cell) = kaart_onderzocht();
        let kaart = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true);
        let aanvraag = kaart.besluit.refers_to.clone().unwrap();
        let velden = vormen(&corpus, &cell, day("2026-10-20")).unwrap();
        let eigen = |id: &str| velden["eigen_velden"][id].clone();
        // The decision: not `termijn_*` (Awb 6:8), not `motivering_vereist`
        // (Awb 3:46), not the derived `kaart_geldig_tot`.
        assert_eq!(
            eigen(&kaart.besluit.id),
            json!([
                "gehandicaptenparkeerkaart_verstrekt",
                "soort_besluit",
                "kaart_vermeldt_bestuurder",
                "kaart_vermeldt_passagier"
            ])
        );
        // The application: not the fields of Awb 4:2.
        assert_eq!(
            eigen(&aanvraag),
            json!([
                "bsn_aanvrager",
                "kaart_als_bestuurder",
                "kaart_als_passagier"
            ])
        );
        // The advice, in the GGD's chronicle: the parameters of its fact.
        let advies = &cell.andere[0].grams()[0];
        assert_eq!(
            eigen(&advies.id).as_array().unwrap().len(),
            6,
            "{}",
            advies.id
        );
    }

    #[test]
    fn parkeerkaart_the_advice_stays_in_the_chronicle_of_the_ggd() {
        // The municipality's chronicle is at 20 October; the GGD keeps a
        // chronicle of its own, so its advice of the 16th lands there, and
        // the municipality's chronicle does not change.
        let (corpus, mut cell) = kaart();
        let voorbeeld = vb_aanvraag(&corpus);
        aanvragen(&corpus, &mut cell, &voorbeeld, day("2026-10-20")).unwrap();
        let gemeente = cell.grams().to_vec();
        let bsn = voorbeeld["bsn_aanvrager"].as_str().unwrap();
        let gram = record_fact(
            &corpus,
            &mut cell,
            "ggd_wilgendaal",
            ADVIES,
            &advies(bsn, "2026-10-16", true),
            day("2026-10-16"),
        )
        .unwrap();
        assert_eq!(gram.recording_actor, "ggd_wilgendaal");
        assert_eq!(cell.andere[0].grams().last().unwrap().id, gram.id);
        assert_eq!(cell.grams(), gemeente.as_slice());
    }

    #[test]
    fn parkeerkaart_the_advice_of_the_ggd_decides_the_criteria() {
        // Scenarios 1 and 2 of the case: the policy fills the four criteria
        // from the GGD's advice, and the college's finding gives way.
        let (corpus, mut cell) = kaart_onderzocht();
        // The GGD offers the advice as an act of its own.
        let vormen = vormen(&corpus, &cell, day("2026-10-13")).unwrap();
        let ggd = vormen["andere_cellen"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["cel"] == json!("ggd_wilgendaal"))
            .unwrap();
        assert!(
            ggd["handelingen"]
                .as_array()
                .unwrap()
                .iter()
                .any(|h| h["feit"] == json!(ADVIES)),
            "{ggd}"
        );

        // 1: the example applicant; the advice finds the limitation, even
        // where the college would not.
        let kaart = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", false);
        assert_eq!(
            kaart.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        assert_eq!(
            kaart.besluit.fields["langdurige_loopbeperking"],
            json!(true)
        );
        let door = kaart
            .waarom
            .as_ref()
            .unwrap()
            .ingevuld
            .iter()
            .find(|f| f.term == "langdurige_loopbeperking")
            .map(|f| f.filled_by.clone())
            .unwrap();
        assert_eq!(
            door,
            FilledBy::Regulation {
                law_id: "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal".into(),
                article: "6".into()
            }
        );
        let antwoord = kaart
            .waarom
            .as_ref()
            .unwrap()
            .antwoorden
            .iter()
            .find(|a| a["antwoord"] == json!("advies_langdurige_loopbeperking"))
            .unwrap_or_else(|| panic!("{:#?}", kaart.waarom.as_ref().unwrap().antwoorden));
        assert_eq!(antwoord["reductie"], json!("reductie_geneeskundig_advies"));
        assert_eq!(antwoord["door"], json!("ggd_wilgendaal"));
        assert_eq!(antwoord["waarde"], json!(true));
        // The preview asks the college nothing on the criteria.
        let mut aanvraag = vb_aanvraag(&corpus);
        aanvraag.insert("bsn_aanvrager".into(), json!(ZONDER_CRITERIUM));
        let app = aanvragen(&corpus, &mut cell, &aanvraag, day("2026-10-21")).unwrap();
        let voor =
            voorvertoning_besluit(&corpus, &cell, &app.id, &Map::new(), day("2026-10-21")).unwrap();
        assert!(voor.stil.is_empty(), "{:?}", voor.stil);

        // 2: the advice finds no criterion, and the card is refused.
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2026-10-21"),
        )
        .unwrap();
        assert_eq!(
            geweigerd.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(false)
        );
    }

    #[test]
    fn parkeerkaart_answers_of_two_cells_make_one_decision() {
        // The decision takes the answers to different questions and makes
        // one outcome of them. They come from two cells: the GGD answers
        // that the examination took place, the municipality's own cell what
        // the advice it received says and that it issued no card before.
        let (corpus, mut cell) = kaart_onderzocht();
        // The GGD and the court (RFC-053).
        assert_eq!(cell.andere.len(), 2);

        // The example applicant: the GGD answers from its chronicle that he
        // was examined, the municipality from the advice it received what it
        // says, and from its own decisions that he holds no valid card; the
        // card follows.
        let kaart = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true);
        assert_eq!(
            kaart.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let antwoord = |begrip: &str| {
            kaart
                .waarom
                .as_ref()
                .unwrap()
                .antwoorden
                .iter()
                .find(|a| a["begrip"] == json!(begrip))
                .cloned()
                .unwrap_or_else(|| {
                    panic!("{begrip}: {:#?}", kaart.waarom.as_ref().unwrap().antwoorden)
                })
        };
        // What the advice says, the GGD answers from its own chronicle.
        assert_eq!(
            antwoord("advies_langdurige_loopbeperking")["door"],
            json!("ggd_wilgendaal")
        );
        assert_eq!(
            antwoord("aanvrager_heeft_geldige_gehandicaptenparkeerkaart")["door"],
            json!("gemeente_wilgendaal")
        );

        // Whether he was examined, the GGD answers from its own chronicle
        // as well, at the issue of the card: the Regeling gives that
        // question to whoever examines (art. 3), and checks it at the issue
        // (art. 2 lid 1).
        let afgifte = uitreiken(&corpus, &mut cell, &kaart.besluit.id, "2026-10-20", &[]);
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(true)
        );
        assert_eq!(
            afgifte.outputs["einde_geldigheidsduur"],
            json!("2031-10-19")
        );

        // Five years on the card has expired; at the issue of the next one
        // the examination of 2026 still counts (art. 2 lid 1).
        let mut later = vb_aanvraag(&corpus);
        later.insert("dagtekening".into(), json!("2031-10-20"));
        let app = aanvragen(&corpus, &mut cell, &later, day("2031-10-20")).unwrap();
        let tweede = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2031-10-20"),
        )
        .unwrap();
        assert_eq!(
            tweede.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let afgifte = uitreiken(&corpus, &mut cell, &tweede.besluit.id, "2031-10-20", &[]);
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(true)
        );
        assert_eq!(
            afgifte.outputs["einde_geldigheidsduur"],
            json!("2036-10-19")
        );
    }

    /// The fact of the examination itself (art. 3 of the Regeling), which
    /// the GGD can record without an advice.
    const ONDERZOEK: &str = "regeling_gehandicaptenparkeerkaart#3#GENEESKUNDIG_ONDERZOEK";

    /// The parking card case where the GGD recorded only that it examined
    /// the example applicant on `onderzocht`, and gave no advice.
    fn kaart_onderzoek_zonder_advies(onderzocht: &str) -> (Corpus, Cellen) {
        let (corpus, mut cell) = kaart();
        let bsn = vb_aanvraag(&corpus)["bsn_aanvrager"].clone();
        record_fact(
            &corpus,
            &mut cell,
            "ggd_wilgendaal",
            ONDERZOEK,
            &map(json!({
                "bsn_aanvrager": bsn,
                "datum_onderzoek": onderzocht,
                "verricht_door": "Gemeentelijke Gezondheidsdienst",
            })),
            day(onderzocht),
        )
        .unwrap();
        (corpus, cell)
    }

    #[test]
    fn examination_recorded_without_advice_answers_that_it_took_place() {
        // The GGD's reduction answers from the recorded examination alone:
        // without an advice the policy leaves the criteria to the college
        // (art. 6 lid 2), and the card follows from its finding.
        // The card may then be issued: the Regeling checks it at the issue
        // (art. 2 lid 1).
        let (corpus, mut cell) = kaart_onderzoek_zonder_advies("2026-10-09");
        let kaart = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true);
        assert_eq!(
            kaart.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let afgifte = uitreiken(&corpus, &mut cell, &kaart.besluit.id, "2026-10-20", &[]);
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(true)
        );
        // The issue cites the answer of the GGD it took, as a decision
        // does (P20).
        assert!(!afgifte.sources.is_empty(), "{:?}", afgifte.sources);
    }

    #[test]
    fn examination_recorded_before_the_application_counts() {
        // The example application is dated 5 October. The Regeling only asks
        // for an examination before the issue of the card (art. 2 lid 1),
        // so the one of 1 October counts.
        let (corpus, mut cell) = kaart_onderzoek_zonder_advies("2026-10-01");
        let kaart = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true);
        assert_eq!(
            kaart.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let afgifte = uitreiken(&corpus, &mut cell, &kaart.besluit.id, "2026-10-20", &[]);
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(true)
        );
    }

    #[test]
    fn parkeerkaart_a_second_card_next_to_a_valid_one_the_cell_answers() {
        // Scenario 3 of the case: a card is granted and handed out, and a
        // second application while it is valid is refused, because the
        // municipality's policy gives no second card. Whether there is a
        // valid one, the cell answers from its chronicle.
        let (corpus, mut cell) = kaart_onderzocht();
        let eerste = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true).besluit;
        assert_eq!(eerste.outputs[corpus.casus.uitkomst.as_str()], json!(true));
        let afgifte = uitreiken(&corpus, &mut cell, &eerste.id, "2026-10-20", &[]);
        assert_eq!(
            afgifte.outputs["einde_geldigheidsduur"],
            json!("2031-10-19")
        );

        // The college is asked nothing: not the valid card, the earlier
        // card or the examination, and not the three of art. 2 lid 2 of the
        // Regeling, which it records at the issue. Nor the four criteria:
        // the policy fills them from the GGD's advice, and asks the college
        // only where there is none (the preview).
        let vormen = vormen(&corpus, &cell, day("2027-03-01")).unwrap();
        let gevraagd: Vec<&str> = vormen["besluit"]["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["naam"].as_str().unwrap())
            .collect();
        assert!(gevraagd.is_empty(), "{gevraagd:?}");

        let tweede = kaart_besluit(&corpus, &mut cell, "2027-03-01", "2027-03-01", true);
        assert_eq!(
            tweede.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(false)
        );
        let begrip = "aanvrager_heeft_geldige_gehandicaptenparkeerkaart";
        let antwoord = tweede
            .waarom
            .as_ref()
            .unwrap()
            .antwoorden
            .iter()
            .find(|a| a["begrip"] == json!(begrip))
            .unwrap();
        assert_eq!(antwoord["begrip"], json!(begrip));
        assert_eq!(antwoord["waarde"], json!(true));
        assert_eq!(antwoord["door"], json!("gemeente_wilgendaal"));

        // How the cell answered: its reduction's trace counts the first card.
        let hoe = hoe_beantwoord(&corpus, &cell, &tweede.besluit.id, begrip).unwrap();
        let spoor = hoe["antwoorden"][0]["spoor"].as_str().unwrap();
        assert!(spoor.contains(&eerste.id), "{spoor}");

        // The log, newest first: art. 49 runs, the policy fills its term,
        // and in it the cell answers. The GGD's advices are in the GGD's own
        // chronicle only. The first card was ordered once it was granted,
        // and handed out (the policy on issued cards, art. 5): six entries of
        // the municipality, the announcement
        // of each of its two decisions, and two executograms of the GGD.
        let log = serde_json::to_value(logboek(&corpus, &cell).unwrap()).unwrap();
        let stappen = log.as_array().unwrap();
        assert_eq!(stappen.len(), 10);
        assert!(
            stappen
                .iter()
                .any(|h| h["gram"]["fact"] == json!("BESTELLING")
                    && h["gram"]["refers_to"] == json!(eerste.id)),
            "{stappen:?}"
        );
        let ggd = stappen
            .iter()
            .filter(|h| h["gram"]["recording_actor"] == json!("ggd_wilgendaal"))
            .count();
        assert_eq!(ggd, 2);
        assert_eq!(log[1]["gram"]["id"], json!(tweede.besluit.id));
        let keten = &log[1]["waarom"]["keten"];
        assert_eq!(keten[0]["artikel"], json!("49"));
        let cel = vind(keten, &|s| s["naam"] == json!(begrip)).unwrap();
        assert_eq!(cel["soort"], json!("begrip"));
        assert_eq!(
            cel["ingevuld_door"]["answer"]["answers"][0]["law_id"],
            json!("reductie_geldige_gehandicaptenparkeerkaart")
        );
    }

    #[test]
    fn parkeerkaart_without_a_report_no_card_and_lid_2_without_a_new_one() {
        // An applicant the GGD did not examine: the GGD gives no answer, and
        // the municipality's fictitious policy (art. 4) makes that no
        // examination, so the card may not be issued (Regeling art. 2 lid
        // 1). The advices about the others do not count for him. The
        // Regeling checks that at the issue, not at the decision. Without an
        // advice the policy leaves the criteria to the college (art. 6 lid
        // 2), so the preview asks the college a criterion and nothing about
        // the examination.
        let (corpus, mut cell) = kaart_onderzocht();
        let mut aanvraag = vb_aanvraag(&corpus);
        aanvraag.insert("bsn_aanvrager".into(), json!("999990032"));
        let app = aanvragen(&corpus, &mut cell, &aanvraag, day("2026-10-13")).unwrap();
        let voorlopig =
            voorvertoning_besluit(&corpus, &cell, &app.id, &Map::new(), day("2026-10-20")).unwrap();
        assert!(!voorlopig.stil.is_empty());
        for veld in &voorlopig.stil {
            assert_eq!(
                veld["basis"],
                json!("beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#6"),
                "{veld}"
            );
        }
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2026-10-20"),
        )
        .unwrap();
        assert_eq!(
            besluit.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let afgifte = uitreiken(&corpus, &mut cell, &besluit.besluit.id, "2026-10-20", &[]);
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(false)
        );

        // The other way round: the college leaves the examination out, but
        // no card of 2026 is in the chronicle. The decision that grants the
        // new card is, but it is no card issued before: nobody can say one
        // was, and the college is asked.
        let (corpus, mut cell) = kaart();
        let mut aanvraag = vb_aanvraag(&corpus);
        aanvraag.insert("dagtekening".into(), json!("2031-10-20"));
        let app = aanvragen(&corpus, &mut cell, &aanvraag, day("2031-10-20")).unwrap();
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2031-10-20"),
        )
        .unwrap();
        let geen = Map::new();
        let bestelling = Recording::of(BESTELD, &geen)
            .by(Some("gemeente_wilgendaal"))
            .referring_to(Some(&besluit.besluit.id));
        record(&corpus, &mut cell, bestelling, day("2031-10-20")).unwrap();
        let mut velden: Map<String, Value> = OORDELEN
            .iter()
            .map(|o| ((*o).to_string(), json!(OORDELEN[..2].contains(o))))
            .collect();
        velden.insert("bsn_aanvrager".into(), aanvraag["bsn_aanvrager"].clone());
        let recording = Recording::of(UITGEREIKT, &velden)
            .by(Some("gemeente_wilgendaal"))
            .referring_to(Some(&besluit.besluit.id));
        let e = record(&corpus, &mut cell, recording, day("2031-10-20"))
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("aanvrager_eerder_gehandicaptenparkeerkaart_verstrekt_volgens_college"),
            "{e}"
        );

        // After the card of 2026 expired, the college leaves the
        // examination out for an applicant it knows still qualifies (lid 2
        // onder a); the cell answers that a card was issued before, so the
        // new card may be issued. The GGD never examined the applicant, so
        // lid 1 does not allow it.
        let (corpus, mut cell) = kaart();
        let eerste = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true);
        uitreiken(&corpus, &mut cell, &eerste.besluit.id, "2026-10-20", &[]);
        let mut aanvraag = vb_aanvraag(&corpus);
        aanvraag.insert("dagtekening".into(), json!("2031-10-20"));
        let app = aanvragen(&corpus, &mut cell, &aanvraag, day("2031-10-20")).unwrap();
        let besluit = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2031-10-20"),
        )
        .unwrap();
        assert_eq!(
            besluit.besluit.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(true)
        );
        let afgifte = uitreiken(
            &corpus,
            &mut cell,
            &besluit.besluit.id,
            "2031-10-20",
            &OORDELEN[..2],
        );
        assert_eq!(
            afgifte.outputs["gehandicaptenparkeerkaart_mag_worden_afgegeven"],
            json!(true)
        );
    }

    #[test]
    fn parkeerkaart_objections_ongegrond_keeps_the_validity_gegrond_grants() {
        // Scenario 4: an unfounded objection against a grant leaves it
        // standing.
        let (corpus, mut cell) = kaart_onderzocht();
        let verstrekt = kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", true).besluit;
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &verstrekt.id, "2026-11-01");
        let toets = heroverweging(
            &corpus,
            &cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-20"),
        )
        .unwrap();
        assert_eq!(toets["ontvankelijk"], json!(true));
        // Nothing: the four criteria came from the advice, so they were no
        // findings of the college, and the three of art. 2 lid 2 of the
        // Regeling belong to the issue.
        assert_eq!(toets["bevindingen"], json!([]));
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-20"),
        )
        .unwrap();
        assert_eq!(
            beslist["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(false)
        );
        assert!(beslist["nieuw_besluit"].is_null());
        // The policy of the municipality sends the grant on paper: the
        // sending is the announcement (Awb 3:41), so its record holds the
        // way. The law names an objection against the grant, with its last
        // day, and nothing against the decision on that objection.
        let bekendmaking = cell
            .grams()
            .iter()
            .find(|g| g.kind == "BEKENDMAKING" && g.refers_to.as_deref() == Some(&verstrekt.id))
            .unwrap();
        assert_eq!(
            bekendmaking.outputs["wijze_van_toezending"],
            json!("papier")
        );
        let op_bezwaar = beslist["beslissing"]["id"].as_str().unwrap();
        let s = corpus.stand(cell.grams()).unwrap();
        let middelen = &s.rechtsmiddelen[&verstrekt.id];
        assert_eq!(middelen.len(), 1, "{middelen:?}");
        assert_eq!(middelen[0].soort, "BEZWAAR");
        assert!(middelen[0].termijneinde.is_some(), "{middelen:?}");
        assert!(!s.rechtsmiddelen.contains_key(op_bezwaar));

        // Scenario 5: the advice of the GGD finds no criterion, and the card
        // is refused. On objection the GGD examines again and finds the
        // walking limitation; at the heroverweging the new advice counts,
        // and the refusal is revoked and a grant takes its place. How long
        // the card holds follows from its issue, not from the decision.
        let (corpus, mut cell) = kaart_onderzocht();
        let mut aanvraag = vb_aanvraag(&corpus);
        aanvraag.insert("bsn_aanvrager".into(), json!(ZONDER_CRITERIUM));
        let app = aanvragen(&corpus, &mut cell, &aanvraag, day("2026-10-13")).unwrap();
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &vb_bevindingen(&corpus),
            day("2026-10-20"),
        )
        .unwrap()
        .besluit;
        assert_eq!(
            geweigerd.outputs["gehandicaptenparkeerkaart_verstrekt"],
            json!(false)
        );
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &geweigerd.id, "2026-11-01");
        record_fact(
            &corpus,
            &mut cell,
            "ggd_wilgendaal",
            ADVIES,
            &advies(ZONDER_CRITERIUM, "2026-11-10", true),
            day("2026-11-10"),
        )
        .unwrap();
        let beslist = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-20"),
        )
        .unwrap();
        assert_eq!(
            beslist["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        let nieuw = &beslist["nieuw_besluit"]["outputs"];
        assert_eq!(nieuw["gehandicaptenparkeerkaart_verstrekt"], json!(true));
        assert!(nieuw.get("kaart_geldig_tot").is_none(), "{nieuw}");
    }

    #[test]
    fn an_input_read_from_a_cached_call_has_its_value() {
        use regelrecht_engine::Value as V;
        let aanroep = "regeling#regio_van_school";
        let resolutie = |naam: &str, kind: PathNode| {
            PathNode::new(PathNodeType::Resolve, naam).with_child(
                PathNode::new(PathNodeType::CrossLawReference, aanroep).with_child(kind),
            )
        };
        let root = PathNode::new(PathNodeType::Article, "reductie")
            .with_child(resolutie(
                "regio",
                PathNode::new(PathNodeType::Action, "regio_van_school")
                    .with_result(V::String("Midden".into())),
            ))
            .with_child(resolutie(
                "regio_weer",
                PathNode::new(PathNodeType::Cached, aanroep)
                    .with_result(V::String("Midden".into())),
            ));
        for naam in ["regio", "regio_weer"] {
            let waarde = invoerwaarde(&root, naam, aanroep, "regio_van_school");
            assert_eq!(waarde, Some(&V::String("Midden".into())), "{naam}");
        }
    }

    /// The court's findings from the case's example values, with `zonder`
    /// left out.
    fn uitspraak_bevindingen(corpus: &Corpus, zonder: &[&str]) -> Map<String, Value> {
        let mut b = vb_besluit(corpus, "BEROEP");
        for naam in zonder {
            b.remove(*naam);
        }
        b
    }

    #[test]
    fn vakantieverlof_objection_unfounded_appeal_well_founded_decided_again() {
        // The scenario of the case file: refused on 14 October, objection
        // unfounded on 15 November, appeal received on 1 December, judgment
        // on 11 January 2027 (Awb 7:12 lid 1 breached, annulled, a new
        // decision by 25 January), received by the school, and on 18
        // January the head decides on the objection again: well founded.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let app = aanvragen(&corpus, &mut cell, &vb_aanvraag(&corpus), day("2026-10-14")).unwrap();
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &beroep(false),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &geweigerd.id, "2026-11-01");
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap().to_string();
        assert_eq!(
            ongegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(false)
        );

        // The forms: the beroepschrift without the contested decision, and
        // the court's findings on 8:70 and 8:72.
        let vormen = vormen(&corpus, &cell, day("2026-12-01")).unwrap();
        let namen = |pad: &str| -> Vec<String> {
            vormen
                .pointer(pad)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["naam"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            vormen["beroep"]["basis"],
            json!("algemene_wet_bestuursrecht#8:70")
        );
        assert!(!namen("/beroep/velden").contains(&"bestreden_besluit".to_string()));
        assert_eq!(
            namen("/uitspraak/bevindingen"),
            [
                "indiener_is_belanghebbende",
                "indiener_beroepschrift_niet_in_verzuim",
                "rechtsregel_geschonden",
                "geschonden_rechtsregel",
                "rechtsgevolgen_in_stand",
                "uitspraak_treedt_in_de_plaats",
                "termijn_nieuw_besluit",
                // Deciding itself, the court takes the decision on the
                // objection anew, admissibility included (Awb 8:72 lid 3
                // onder b).
                "indiener_bezwaarschrift_is_belanghebbende",
                "indiener_bezwaarschrift_niet_in_verzuim",
                "specifieke_aard_beroep_ouder",
                "verlof_valt_buiten_schoolvakanties_volgens_hoofd",
                "verlof_al_verleend_in_schooljaar_volgens_hoofd",
            ]
        );

        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &op_bezwaar, &velden, day("2026-12-01")).unwrap();
        assert_eq!(ingesteld.kind, "BEROEP");
        assert_eq!(ingesteld.received.as_ref().unwrap().id, op_bezwaar);
        assert_eq!(
            wat_volgt(&corpus, &cell, &ingesteld.id).unwrap()["bezwaar_of_beroepschrift_tijdig_ingediend"],
            json!(true)
        );

        // Had the court decided the case itself (8:72 lid 3 onder b), the
        // form's findings on 13a would have been asked: the court grants
        // the leave in place of the school.
        let mut zelf = uitspraak_bevindingen(&corpus, &["termijn_nieuw_besluit"]);
        zelf.insert("uitspraak_treedt_in_de_plaats".into(), json!(true));
        zelf.insert("specifieke_aard_beroep_ouder".into(), json!(true));
        zelf.insert(
            "verlof_valt_buiten_schoolvakanties_volgens_hoofd".into(),
            json!(true),
        );
        zelf.insert(
            "verlof_al_verleend_in_schooljaar_volgens_hoofd".into(),
            json!(false),
        );
        let in_de_plaats = uitspraak_doen(
            &corpus,
            &mut cell.sandbox(),
            &ingesteld.id,
            &zelf,
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(in_de_plaats["niet_gevraagd"], json!([]));
        assert_eq!(
            in_de_plaats["uitspraak"]["outputs"]["opdracht_nieuw_besluit"],
            json!(false)
        );
        assert_eq!(
            in_de_plaats["uitspraak"]["outputs"]["uitspraak_in_de_plaats"]["outputs"]["nieuw_besluit"]
                ["outputs"]["verlof_verleend"],
            json!(true)
        );

        // Filled in, the findings on 13a are not asked when the court does
        // not decide the case itself.
        let mut niet_zelf = uitspraak_bevindingen(&corpus, &[]);
        niet_zelf.insert("specifieke_aard_beroep_ouder".into(), json!(true));
        let niet_in_de_plaats = uitspraak_doen(
            &corpus,
            &mut cell.sandbox(),
            &ingesteld.id,
            &niet_zelf,
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(
            niet_in_de_plaats["niet_gevraagd"],
            json!(["specifieke_aard_beroep_ouder"])
        );

        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &uitspraak_bevindingen(&corpus, &[]),
            day("2027-01-11"),
        )
        .unwrap();
        let uitspraak = &gedaan["uitspraak"];
        assert_eq!(
            uitspraak["outputs"]["uitspraak_strekt_tot"],
            json!("gegrondverklaring van het beroep")
        );
        assert_eq!(
            uitspraak["outputs"]["termijn_nieuw_besluit_einddatum"],
            json!("2027-01-25")
        );
        assert_eq!(gedaan["niet_gevraagd"], json!([]));
        assert!(
            gedaan["waarom"]["bevindingen"]
                .as_array()
                .unwrap()
                .contains(&json!("rechtsgevolgen_in_stand"))
        );

        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            uitspraak["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(ontvangst.fact.as_deref(), Some("TOEZENDING"));
        assert_eq!(ontvangst.refers_to.as_deref(), Some(op_bezwaar.as_str()));
        // A receipt is no decision: the log has no chain for it.
        let log = serde_json::to_value(logboek(&corpus, &cell).unwrap()).unwrap();
        assert_eq!(log[0]["gram"]["id"], json!(ontvangst.id));
        assert!(log[0]["waarom"].is_null());

        // Deciding again records the head's own judgements on admissibility
        // (Awb 7:11): without them the cell refuses, both the check before
        // and the decision. The earlier decision on the objection is annulled
        // and lends none.
        let e = heroverweging_na_uitspraak(&corpus, &cell, &ontvangst.id, &Map::new()).unwrap_err();
        assert!(
            e.to_string()
                .contains("indiener_bezwaarschrift_is_belanghebbende"),
            "{e}"
        );
        let e = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell.sandbox(),
            &ontvangst.id,
            &beroep(true),
            day("2027-01-18"),
        )
        .unwrap_err();
        assert!(
            e.to_string()
                .contains("indiener_bezwaarschrift_is_belanghebbende"),
            "{e}"
        );
        // Another judgement than the first time comes to another outcome:
        // the objection was admissible then, and is not now that the head
        // judges the objector no interested party.
        assert_eq!(
            cell.grams()
                .iter()
                .find(|g| g.id == op_bezwaar)
                .unwrap()
                .outputs["bezwaar_ontvankelijk"],
            json!(true)
        );
        let geen = ontvankelijk(&Map::from_iter([(
            "indiener_bezwaarschrift_is_belanghebbende".to_string(),
            json!(false),
        )]));
        let anders = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell.sandbox(),
            &ontvangst.id,
            &geen,
            day("2027-01-18"),
        )
        .unwrap();
        assert_eq!(
            anders["beslissing"]["outputs"]["bezwaar_ontvankelijk"],
            json!(false)
        );

        let toets =
            heroverweging_na_uitspraak(&corpus, &cell, &ontvangst.id, &ontvankelijk(&Map::new()))
                .unwrap();
        assert_eq!(toets["bezwaar"], json!(bezwaar.id));
        assert_eq!(toets["bestreden_besluit"], json!(geweigerd.id));
        assert_eq!(
            toets["uitspraak"]["geschonden_geoordeelde_rechtsregel"],
            json!("artikel 7:12, eerste lid, van de Algemene wet bestuursrecht")
        );
        let gevraagd: Vec<_> = toets["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| (b["naam"].as_str().unwrap(), b["eerder"].clone()))
            .collect();
        assert_eq!(gevraagd, [("specifieke_aard_beroep_ouder", json!(false))]);

        let opnieuw = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &ontvangst.id,
            &ontvankelijk(&beroep(true)),
            day("2027-01-18"),
        )
        .unwrap();
        assert_eq!(opnieuw["beslissing"]["after"], json!(ontvangst.id));
        // The decision taken again holds its own judgements in the chronicle.
        assert_eq!(
            opnieuw["beslissing"]["fields"]["indiener_bezwaarschrift_is_belanghebbende"],
            json!(true)
        );
        assert_eq!(opnieuw["beslissing"]["refers_to"], json!(bezwaar.id));
        assert_eq!(
            opnieuw["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        let nieuw = &opnieuw["nieuw_besluit"];
        assert_eq!(nieuw["outputs"]["verlof_verleend"], json!(true));
        assert_eq!(nieuw["fields"]["eerste_verlofdag"], json!("2027-02-01"));
        // The school: its vestiging, the application, the refusal and its
        // announcement, the objection, the decision on it and its
        // announcement, the receipt, and the decision taken again, the new
        // decision it took and the announcement of each. The court: the
        // appeal, the judgment and the sending of it.
        assert_eq!(cell.grams().len(), 12);
        let rechter: Vec<&str> = rechtbank(&cell)
            .grams()
            .iter()
            .map(|g| g.kind.as_str())
            .collect();
        assert_eq!(rechter, ["BEROEP", "UITSPRAAK", "TOEZENDING"]);
        // The school's reduction for lid 2 plays the decisions under 13a, the
        // refusal and the grant taken again in its place. The effects in the
        // Awb decide which of them count.
        let stand = reducties(&corpus, &cell, day("2027-01-18")).unwrap();
        let lid_2 = stand["reducties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == json!("reductie_verlof_al_verleend_in_schooljaar"))
            .unwrap();
        let besluiten = lid_2["invoer"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["besluiten_onder"] == json!("leerplichtwet_1969#13a"))
            .unwrap();
        // The refusal, and the grant taken again in its place.
        assert_eq!(besluiten["rijen"].as_array().unwrap().len(), 2);
    }

    /// What answers each submission ([`crate::stand`]) through objection,
    /// appeal and the decision taken again: an annulled decision on the
    /// objection leaves the objection waiting, after the receipt of the
    /// judgment, and the decision taken again puts a new decision in the
    /// place of the refusal.
    #[test]
    fn the_standing_answer_follows_revocations_through_appeal_and_deciding_again() {
        use crate::stand::{Antwoord, Rol, stand};
        let corpus = corpus();
        let service = corpus.service().unwrap();
        let mut cell = corpus.cell().unwrap();
        let app = aanvragen(&corpus, &mut cell, &vb_aanvraag(&corpus), day("2026-10-14")).unwrap();
        let s = stand(service, &corpus.afleiding.indieningen, cell.grams()).unwrap();
        assert_eq!(s.antwoorden[&app.id], Antwoord::Open);
        assert_eq!(s.open(cell.grams()).len(), 1);
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &app.id,
            &beroep(false),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &geweigerd.id, "2026-11-01");
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap().to_string();
        let s = stand(service, &corpus.afleiding.indieningen, cell.grams()).unwrap();
        assert!(s.is(&app.id, Rol::Indiening) && s.is(&bezwaar.id, Rol::Indiening));
        assert!(s.is(&geweigerd.id, Rol::Besluit) && s.is(&op_bezwaar, Rol::Besluit));
        // The announcement of each decision is an act of its procedure,
        // and no decision (RFC-062).
        for besluit in [&geweigerd.id, &op_bezwaar] {
            let bekendmaking = cell
                .grams()
                .iter()
                .find(|g| {
                    g.kind == "BEKENDMAKING" && g.refers_to.as_deref() == Some(besluit.as_str())
                })
                .unwrap();
            assert!(s.is(&bekendmaking.id, Rol::Handeling), "{besluit}");
        }
        let besloten = |id: &str| Antwoord::Besloten { besluit: id.into() };
        assert_eq!(s.antwoorden[&app.id], besloten(&geweigerd.id));
        assert_eq!(s.antwoorden[&bezwaar.id], besloten(&op_bezwaar));
        assert!(s.open(cell.grams()).is_empty());
        // What the law says on each decision is open against it: the hook
        // that names the remedy at the announcement of the refusal names an
        // objection, with the last day it gives; at the announcement of the
        // decision on the objection it names none, since whether an appeal
        // is open is not modelled.
        let middelen = &s.rechtsmiddelen[&geweigerd.id];
        assert_eq!(middelen.len(), 1, "{middelen:?}");
        assert_eq!(middelen[0].soort, "BEZWAAR");
        assert_eq!(middelen[0].cel, corpus.casus.cel);
        assert!(middelen[0].termijneinde.is_some(), "{middelen:?}");
        assert!(
            !s.rechtsmiddelen.contains_key(&op_bezwaar),
            "{:?}",
            s.rechtsmiddelen
        );

        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &op_bezwaar, &velden, day("2026-12-01")).unwrap();
        let s = stand(
            service,
            &corpus.afleiding.indieningen,
            rechtbank(&cell).grams(),
        )
        .unwrap();
        assert_eq!(s.antwoorden[&ingesteld.id], Antwoord::Open);
        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &uitspraak_bevindingen(&corpus, &[]),
            day("2027-01-11"),
        )
        .unwrap();
        let uitspraak = gedaan["uitspraak"]["id"].as_str().unwrap();
        let s = stand(
            service,
            &corpus.afleiding.indieningen,
            rechtbank(&cell).grams(),
        )
        .unwrap();
        assert_eq!(s.antwoorden[&ingesteld.id], besloten(uitspraak));
        // No hook names a remedy against the court's ruling.
        assert!(!s.rechtsmiddelen.contains_key(uitspraak));
        let ontvangst = toezenden(&corpus, &mut cell, uitspraak, day("2027-01-11")).unwrap();

        // The receipt annuls the decision on the objection: the objection
        // waits again, after the receipt, and the refusal stands again.
        let s = stand(service, &corpus.afleiding.indieningen, cell.grams()).unwrap();
        assert!(s.is(&ontvangst.id, Rol::Vastlegging));
        assert_eq!(s.herroepen.get(&op_bezwaar), Some(&ontvangst.id));
        // Under the condition of the law that revoked it, which a text layer names.
        assert_eq!(
            s.herroepen_wegens.get(&op_bezwaar).map(String::as_str),
            Some("rechtsgevolgen_vernietigd")
        );
        assert_eq!(
            s.antwoorden[&bezwaar.id],
            Antwoord::Vervallen {
                besluit: op_bezwaar.clone(),
                door: ontvangst.id.clone(),
                na: Some(ontvangst.id.clone()),
            }
        );
        assert_eq!(s.antwoorden[&app.id], besloten(&geweigerd.id));
        let open = s.open(cell.grams());
        assert_eq!(open.len(), 1);
        assert_eq!(
            (open[0].stuk.id.as_str(), open[0].na),
            (bezwaar.id.as_str(), Some(ontvangst.id.as_str()))
        );

        // Decided again, well founded: the refusal is revoked and the new
        // decision the decision on the objection holds is what answers the
        // application.
        let opnieuw = opnieuw_beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &ontvangst.id,
            &ontvankelijk(&beroep(true)),
            day("2027-01-18"),
        )
        .unwrap();
        let tweede = opnieuw["beslissing"]["id"].as_str().unwrap();
        let s = stand(service, &corpus.afleiding.indieningen, cell.grams()).unwrap();
        assert_eq!(s.antwoorden[&bezwaar.id], besloten(tweede));
        let Antwoord::InDePlaats {
            besluit,
            door,
            uitvoer,
            nieuw,
        } = &s.antwoorden[&app.id]
        else {
            panic!("{:?}", s.antwoorden[&app.id]);
        };
        assert_eq!((besluit, door.as_str()), (&geweigerd.id, tweede));
        assert_eq!(uitvoer, "nieuw_besluit");
        assert_eq!(nieuw["outputs"]["verlof_verleend"], json!(true));
        assert_eq!(nieuw["recorded_on"], json!("2027-01-18"));
        assert!(s.open(cell.grams()).is_empty());
    }

    #[test]
    fn parkeerkaart_an_unfounded_appeal_is_received_by_the_municipality() {
        // The scenario "Beroep ongegrond": the court asks nothing of 8:72,
        // and a finding given for it anyway is named as not asked.
        let (corpus, mut cell) = kaart();
        let geweigerd =
            kaart_besluit(&corpus, &mut cell, "2026-10-13", "2026-10-20", false).besluit;
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &geweigerd.id, "2026-11-01");
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-20"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, op_bezwaar, &velden, day("2026-12-01")).unwrap();
        let mut bevindingen = uitspraak_bevindingen(&corpus, &[]);
        bevindingen.insert("rechtsgevolgen_in_stand".into(), json!(false));
        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &bevindingen,
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(
            gedaan["uitspraak"]["outputs"]["uitspraak_strekt_tot"],
            json!("ongegrondverklaring van het beroep")
        );
        assert_eq!(gedaan["niet_gevraagd"], json!(["rechtsgevolgen_in_stand"]));
        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-12"),
        )
        .unwrap();
        assert_eq!(ontvangst.recording_actor, "gemeente_wilgendaal");
        assert_eq!(
            ontvangst.fields["bestreden_besluit_vernietigd"],
            json!(false)
        );
        assert_eq!(ontvangst.fields["opdracht_nieuw_besluit"], json!(false));
        // Toezending once more records a second receipt; the cell does not
        // refuse that, but a receipt before the judgment it does.
        let e = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-10"),
        )
        .unwrap_err();
        assert!(e.refusal().is_some(), "{e}");
    }

    #[test]
    fn a_well_founded_appeal_without_the_findings_of_8_72_is_an_error() {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let geweigerd = geweigerd(&corpus, &mut cell);
        let bezwaar = bezwaren(
            &corpus,
            &mut cell,
            &geweigerd.besluit.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld = beroep_instellen(
            &corpus,
            &mut cell,
            ongegrond["beslissing"]["id"].as_str().unwrap(),
            &velden,
            day("2026-12-01"),
        )
        .unwrap();
        let zonder = uitspraak_bevindingen(
            &corpus,
            &["rechtsgevolgen_in_stand", "termijn_nieuw_besluit"],
        );
        let e = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &zonder,
            day("2027-01-11"),
        )
        .unwrap_err();
        assert!(e.to_string().contains("rechtsgevolgen_in_stand"), "{e}");
        assert_eq!(rechtbank(&cell).grams().len(), 1);
        // The objection is decided on again only after a record that refers
        // to the last decision on it, such as the receipt of a judgment: the
        // cell refuses it after another.
        let empty = Map::new();
        let recording =
            Recording::requested(Some(&bezwaar.id), &empty).after(Some(&geweigerd.besluit.id));
        let e = record(&corpus, &mut cell, recording, day("2027-01-11")).unwrap_err();
        assert!(e.to_string().contains("the last decision on"), "{e}");
    }

    /// The first step in `stappen`, or under one, for which `past` holds.
    fn vind<'a>(stappen: &'a Value, past: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
        stappen.as_array()?.iter().find_map(|s| {
            if past(s) {
                Some(s)
            } else {
                vind(&s["stappen"], past)
            }
        })
    }

    /// Leave A is granted, and revoked on an objection against it; the
    /// parent appeals against that decision on the objection, and the court
    /// annuls it, keeping its legal effects when `in_stand` (Awb 8:72 lid 3
    /// onder a). The school receives the judgment. Then leave B in the same
    /// school year: whether it is granted.
    fn leave_after_an_annulled_revocation(in_stand: bool) -> bool {
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-14"),
        )
        .unwrap();
        let a = besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        assert_eq!(a.outputs["verlof_verleend"], json!(true));
        let tegen_a = bezwaren(
            &corpus,
            &mut cell,
            &a.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let op_a = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &tegen_a.id,
            &ontvankelijk(&beroep(false)),
            day("2026-11-15"),
        )
        .unwrap();
        assert_eq!(
            op_a["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
            json!(true)
        );
        let beslissing = op_a["beslissing"]["id"].as_str().unwrap().to_string();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &beslissing, &velden, day("2026-12-01")).unwrap();
        let mut oordeel = uitspraak_bevindingen(&corpus, &[]);
        oordeel.insert("rechtsgevolgen_in_stand".into(), json!(in_stand));
        if in_stand {
            // Lid 3 offers a or b, and lid 4 applies only without lid 3.
            oordeel.remove("uitspraak_treedt_in_de_plaats");
            oordeel.remove("termijn_nieuw_besluit");
        }
        let gedaan = uitspraak_doen(
            &corpus,
            &mut cell,
            &ingesteld.id,
            &oordeel,
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(
            gedaan["uitspraak"]["outputs"]["rechtsgevolgen_vernietigd"],
            json!(!in_stand)
        );
        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();
        // The receipt refers to the decision the copy is about, which its
        // effect revokes.
        assert_eq!(ontvangst.refers_to.as_deref(), Some(beslissing.as_str()));
        let mut later = aanvraag("2027-05-14");
        later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
        let tweede = aanvragen(&corpus, &mut cell, &later, day("2027-01-20")).unwrap();
        let b = besluiten(
            &corpus,
            &mut cell,
            &tweede.id,
            &bevindingen(),
            day("2027-01-20"),
        )
        .unwrap()
        .besluit;
        b.outputs["verlof_verleend"] == json!(true)
    }

    #[test]
    fn an_annulled_revocation_brings_the_revoked_leave_back() {
        // Awb 8:72 lid 1 and 2: the receipt of the judgment revokes the
        // decision on the objection (an effect of the fact of Awb 8:79), so
        // its revocation of A no longer holds and A counts again: B is
        // refused, as the second leave in the school year.
        let verleend = leave_after_an_annulled_revocation(false);
        assert!(!verleend);
    }

    #[test]
    fn an_annulment_that_keeps_the_legal_effects_leaves_the_revocation() {
        // Awb 8:72 lid 3 onder a: the annulled decision keeps its legal
        // effects, so the receipt revokes nothing and A stays revoked: B is
        // granted.
        let verleend = leave_after_an_annulled_revocation(true);
        assert!(verleend);
    }

    #[test]
    fn leave_the_court_grants_in_place_of_a_refusal_counts() {
        // B is refused: the court's leave counts.
        assert!(!second_leave_after_a_decision_in_place(true));
    }

    #[test]
    fn leave_the_court_refuses_in_place_does_not_count() {
        // B is granted: the court's refusal grants nothing.
        assert!(second_leave_after_a_decision_in_place(false));
    }

    /// Whether a second leave in the school year is granted, after the court
    /// decided the first application itself, granting it when `verleent`.
    fn second_leave_after_a_decision_in_place(verleent: bool) -> bool {
        // A refusal, an unfounded objection, and an appeal in which the court
        // decides the case itself (Awb 8:72 lid 3 onder b): its judgment
        // takes the decision on the objection anew in its place. The school
        // records the receipt, not that decision; the reduction reads the
        // decision in place from the receipt.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-14"),
        )
        .unwrap();
        let geweigerd = besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &beroep(false),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        let bezwaar = kaart_bezwaar(&corpus, &mut cell, &geweigerd.id, "2026-11-01");
        let ongegrond = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &bezwaar.id,
            &ontvankelijk(&Map::new()),
            day("2026-11-15"),
        )
        .unwrap();
        let op_bezwaar = ongegrond["beslissing"]["id"].as_str().unwrap().to_string();
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &op_bezwaar, &velden, day("2026-12-01")).unwrap();
        let mut zelf = uitspraak_bevindingen(&corpus, &["termijn_nieuw_besluit"]);
        zelf.insert("uitspraak_treedt_in_de_plaats".into(), json!(true));
        zelf.insert("specifieke_aard_beroep_ouder".into(), json!(verleent));
        zelf.insert(
            "verlof_valt_buiten_schoolvakanties_volgens_hoofd".into(),
            json!(true),
        );
        zelf.insert(
            "verlof_al_verleend_in_schooljaar_volgens_hoofd".into(),
            json!(false),
        );
        let gedaan =
            uitspraak_doen(&corpus, &mut cell, &ingesteld.id, &zelf, day("2027-01-11")).unwrap();
        // The court's decision on the objection anew holds the new decision
        // only when it revokes the refusal.
        let nieuw =
            &gedaan["uitspraak"]["outputs"]["uitspraak_in_de_plaats"]["outputs"]["nieuw_besluit"];
        assert_eq!(nieuw.is_object(), verleent, "{nieuw}");
        // The Awb gives that new decision as the decision on the application
        // in place (8:72 with 7:11), and the copy carries it.
        assert_eq!(
            &gedaan["uitspraak"]["outputs"]["primair_besluit_in_de_plaats"],
            nieuw
        );
        toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();
        let mut later = aanvraag("2027-05-14");
        later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
        let tweede = aanvragen(&corpus, &mut cell, &later, day("2027-01-20")).unwrap();
        let b = besluiten(
            &corpus,
            &mut cell,
            &tweede.id,
            &bevindingen(),
            day("2027-01-20"),
        )
        .unwrap()
        .besluit;
        assert_eq!(
            b.fields["verlof_al_verleend_in_schooljaar"],
            json!(verleent)
        );
        b.outputs["verlof_verleend"] == json!(true)
    }

    /// The answers of the municipality's cell on a valid card and an earlier
    /// card, after a refusal, an unfounded objection and the receipt of a
    /// judgment that puts `in_plaats` in place (Awb 8:72 lid 3 onder b), with
    /// `primair` as the decision on the application in its place, as the Awb
    /// gives it. The chronicle is written out by hand; the shape of the
    /// decisions in place is the one `leave_the_court_grants_in_place_of_a_refusal_counts`
    /// receives through the real judgment.
    fn kaart_na_uitspraak(
        in_plaats: Value,
        primair: Value,
    ) -> (regelrecht_engine::Value, regelrecht_engine::Value) {
        let corpus = casus("gehandicaptenparkeerkaart");
        let service = corpus.service().unwrap();
        const BSN: &str = "999990020";
        let babw = "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49";
        let gram = |id: &str,
                    kind: &str,
                    basis: &str,
                    fact: Option<&str>,
                    refers_to: Option<&str>,
                    on: &str,
                    fields: Value,
                    outputs: Value| Gram {
            law_versions: Vec::new(),
            id: id.to_string(),
            kind: kind.to_string(),
            basis: basis.to_string(),
            fact: fact.map(str::to_string),
            refers_to: refers_to.map(str::to_string),
            received: None,
            after: None,
            recording_actor: "gemeente_wilgendaal".to_string(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: day(on),
            moment: None,
            fields: fields.as_object().unwrap().clone().into_iter().collect(),
            missing: Vec::new(),
            outputs: outputs.as_object().unwrap().clone().into_iter().collect(),
            supplied_dates: Vec::new(),
        };
        let grams = vec![
            gram(
                "aanvraag",
                "AANVRAAG",
                babw,
                None,
                None,
                "2026-10-13",
                json!({"bsn_aanvrager": BSN}),
                json!({}),
            ),
            gram(
                "weigering",
                "BESLUIT",
                babw,
                None,
                Some("aanvraag"),
                "2026-10-20",
                json!({"bsn_aanvrager": BSN}),
                json!({"gehandicaptenparkeerkaart_verstrekt": false, "kaart_geldig_tot": null}),
            ),
            gram(
                "bezwaar",
                "BEZWAAR",
                "algemene_wet_bestuursrecht#7:11",
                None,
                Some("weigering"),
                "2026-11-01",
                json!({"bestreden_besluit": "weigering"}),
                json!({}),
            ),
            gram(
                "ongegrond",
                "BESLUIT",
                "algemene_wet_bestuursrecht#7:11",
                None,
                Some("bezwaar"),
                "2026-11-20",
                json!({"bestreden_besluit": "weigering"}),
                json!({"bestreden_besluit_herroepen": false, "nieuw_besluit": null}),
            ),
            gram(
                "ontvangst",
                "TOEZENDING",
                "algemene_wet_bestuursrecht#8:79",
                Some("TOEZENDING"),
                Some("ongegrond"),
                "2027-01-11",
                json!({
                    "uitspraak_strekt_tot": "gegrondverklaring van het beroep",
                    "bestreden_besluit_vernietigd": true,
                    "rechtsgevolgen_vernietigd": true,
                    "opdracht_nieuw_besluit": false,
                    "termijn_nieuw_besluit_einddatum": null,
                    "geschonden_geoordeelde_rechtsregel": null,
                    "uitspraak_in_de_plaats": in_plaats.clone(),
                    "primair_besluit_in_de_plaats": primair,
                }),
                json!({}),
            ),
        ];
        let records = reading::chronicle_records(&grams).unwrap();
        let vraag = |output: &str, parameters: BTreeMap<String, regelrecht_engine::Value>| {
            service
                .evaluate_projection(
                    "reductie_geldige_gehandicaptenparkeerkaart",
                    &[output],
                    &records,
                    parameters,
                    "2027-03-01",
                    false,
                )
                .unwrap()
                .result
                .outputs[output]
                .clone()
        };
        let bsn = (
            "bsn_aanvrager".to_string(),
            regelrecht_engine::Value::String(BSN.into()),
        );
        let geldig = vraag(
            "aanvrager_heeft_geldige_gehandicaptenparkeerkaart",
            BTreeMap::from([
                bsn.clone(),
                (
                    "peildatum".to_string(),
                    regelrecht_engine::Value::String("2027-03-01".into()),
                ),
            ]),
        );
        let eerder = vraag(
            "aanvrager_eerder_gehandicaptenparkeerkaart_verstrekt",
            BTreeMap::from([bsn]),
        );
        (geldig, eerder)
    }

    #[test]
    fn a_card_the_court_grants_in_place_leaves_the_cell_silent_on_its_validity() {
        // The municipality does not derive how long a card of the court
        // holds, so its cell says nothing about a valid card and the college
        // judges; a definite "no" would ignore the court's card. That the
        // court granted a card, the cell does say. A refusal in place, or no
        // decision in place, gives no card.
        use regelrecht_engine::Value as V;
        let babw = "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49";
        let kaart = |verstrekt: bool| {
            json!({
                "basis": babw,
                "fields": {"bsn_aanvrager": "999990020"},
                "findings": {},
                "outputs": {"gehandicaptenparkeerkaart_verstrekt": verstrekt}
            })
        };
        let op_bezwaar = |nieuw: Value| {
            json!({
                "basis": "algemene_wet_bestuursrecht#7:11",
                "fields": {},
                "findings": {},
                "outputs": {"bestreden_besluit_herroepen": !nieuw.is_null(), "nieuw_besluit": nieuw}
            })
        };
        // The court takes the decision on the objection anew, and its new
        // decision grants. The policy reads only the decision on the
        // application (`primair`), which the Awb derives from the decision in
        // place: one that grants without a decision on the application in
        // place gives no card.
        assert_eq!(
            kaart_na_uitspraak(op_bezwaar(kaart(true)), kaart(true)),
            (V::Null, V::Bool(true))
        );
        assert_eq!(
            kaart_na_uitspraak(op_bezwaar(kaart(true)), Value::Null),
            (V::Bool(false), V::Null)
        );
        // The court takes the decision on the application anew, and it grants.
        assert_eq!(
            kaart_na_uitspraak(kaart(true), kaart(true)),
            (V::Null, V::Bool(true))
        );
        // The court refuses in place, or decides the objection without a new
        // decision.
        assert_eq!(
            kaart_na_uitspraak(op_bezwaar(kaart(false)), kaart(false)),
            (V::Bool(false), V::Null)
        );
        assert_eq!(
            kaart_na_uitspraak(op_bezwaar(Value::Null), Value::Null),
            (V::Bool(false), V::Null)
        );
        // No decision in place.
        assert_eq!(
            kaart_na_uitspraak(Value::Null, Value::Null),
            (V::Bool(false), V::Null)
        );
    }

    #[test]
    fn a_decision_counts_only_once_it_is_announced() {
        // Awb 3:40: a decision does not take effect before it is announced.
        // The reduction says so, not the cell: a granted leave without its
        // announcement in the chronicle is no leave already granted.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-14"),
        )
        .unwrap();
        let a = besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        assert_eq!(a.outputs["verlof_verleend"], json!(true));
        let tweede_in = |cell: &mut Cellen| {
            let mut later = aanvraag("2027-05-14");
            later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
            let tweede = aanvragen(&corpus, cell, &later, day("2026-10-20")).unwrap();
            besluiten(&corpus, cell, &tweede.id, &bevindingen(), day("2026-10-20"))
                .unwrap()
                .besluit
        };
        let zonder: Vec<Vec<Gram>> = cell
            .kronieken()
            .into_iter()
            .map(|k| {
                k.into_iter()
                    .filter(|g| {
                        !(g.kind == "BEKENDMAKING" && g.refers_to.as_deref() == Some(&a.id))
                    })
                    .collect()
            })
            .collect();
        let mut niet_bekend = corpus.herstellen(zonder).unwrap();
        let b = tweede_in(&mut niet_bekend);
        assert_eq!(b.fields["verlof_al_verleend_in_schooljaar"], json!(false));
        let b = tweede_in(&mut cell);
        assert_eq!(b.fields["verlof_al_verleend_in_schooljaar"], json!(true));
    }

    #[test]
    fn the_leave_a_court_restores_on_appeal_against_a_decision_on_objection_counts() {
        // Leave A is granted, and on an objection the head finds the
        // profession anew: A is revoked, and a refusal takes its place (Awb
        // 7:11 lid 2). The parent appeals against that decision on the
        // objection, which holds the refusal: beroep lies against the
        // decision on the objection (8:1 with 7:1). The court decides the
        // case itself (8:72 lid 3 onder b): it takes the decision on the
        // objection anew, and with the profession of the kind art. 11 onder f
        // asks, the reconsideration gives A again, so it revokes nothing and
        // puts no decision on the application in place. The receipt revokes
        // the annulled decision on the objection with the refusal it held, so
        // A counts again: a second leave in the same school year is refused.
        let corpus = corpus();
        let mut cell = corpus.cell().unwrap();
        let eerste = aanvragen(
            &corpus,
            &mut cell,
            &aanvraag("2027-02-05"),
            day("2026-10-14"),
        )
        .unwrap();
        let a = besluiten(
            &corpus,
            &mut cell,
            &eerste.id,
            &bevindingen(),
            day("2026-10-14"),
        )
        .unwrap()
        .besluit;
        assert_eq!(a.outputs["verlof_verleend"], json!(true));
        let tegen_a = bezwaren(
            &corpus,
            &mut cell,
            &a.id,
            &bezwaar_velden("2026-11-01"),
            day("2026-11-01"),
        )
        .unwrap();
        let op_a = beslissen_op_bezwaar(
            &corpus,
            &mut cell,
            &tegen_a.id,
            &ontvankelijk(&beroep(false)),
            day("2026-11-15"),
        )
        .unwrap();
        let beslissing = op_a["beslissing"]["id"].as_str().unwrap().to_string();
        assert_eq!(
            op_a["nieuw_besluit"]["outputs"]["verlof_verleend"],
            json!(false)
        );
        let mut velden = vb_indiening(&corpus, "BEROEP");
        velden.insert(
            "dagtekening_bezwaar_of_beroepschrift".into(),
            json!("2026-12-01"),
        );
        let ingesteld =
            beroep_instellen(&corpus, &mut cell, &beslissing, &velden, day("2026-12-01")).unwrap();
        let mut zelf = uitspraak_bevindingen(&corpus, &["termijn_nieuw_besluit"]);
        zelf.insert("uitspraak_treedt_in_de_plaats".into(), json!(true));
        zelf.insert("specifieke_aard_beroep_ouder".into(), json!(true));
        zelf.insert(
            "verlof_valt_buiten_schoolvakanties_volgens_hoofd".into(),
            json!(true),
        );
        zelf.insert(
            "verlof_al_verleend_in_schooljaar_volgens_hoofd".into(),
            json!(false),
        );
        let gedaan =
            uitspraak_doen(&corpus, &mut cell, &ingesteld.id, &zelf, day("2027-01-11")).unwrap();
        let uitvoer = &gedaan["uitspraak"]["outputs"];
        // The decision in place is a decision on the objection that revokes
        // nothing, so there is no decision on the application in place.
        assert_eq!(
            uitvoer["uitspraak_in_de_plaats"]["basis"],
            json!("algemene_wet_bestuursrecht#7:11")
        );
        assert_eq!(
            uitvoer["uitspraak_in_de_plaats"]["outputs"]["bestreden_besluit_herroepen"],
            json!(false)
        );
        assert!(uitvoer["primair_besluit_in_de_plaats"].is_null());
        let ontvangst = toezenden(
            &corpus,
            &mut cell,
            gedaan["uitspraak"]["id"].as_str().unwrap(),
            day("2027-01-11"),
        )
        .unwrap();
        assert_eq!(ontvangst.refers_to.as_deref(), Some(beslissing.as_str()));

        let mut later = aanvraag("2027-05-14");
        later.insert("eerste_verlofdag".into(), json!("2027-05-10"));
        let tweede = aanvragen(&corpus, &mut cell, &later, day("2027-01-20")).unwrap();
        let b = besluiten(
            &corpus,
            &mut cell,
            &tweede.id,
            &bevindingen(),
            day("2027-01-20"),
        )
        .unwrap()
        .besluit;
        assert_eq!(b.fields["verlof_al_verleend_in_schooljaar"], json!(true));
        assert_eq!(b.outputs["verlof_verleend"], json!(false));
    }

    /// One operation submits or decides, depending on the article the
    /// reference points to, and the regelwerk says which cell does it. What
    /// the reference leaves no room for is refused, and a refusal records
    /// nothing.
    #[test]
    fn record_dispatches_on_what_the_reference_establishes() {
        let corpus = corpus();
        let mut cells = corpus.cell().unwrap();
        let article = corpus.casus.artikel.clone();
        let derived = &corpus.afleiding;
        let deciding = format!("{}#{}", derived.decision_law, derived.decision);
        let own = cells.eigen.recording_actor().to_string();
        let fields = aanvraag("2027-02-05");
        let refused = |e: Error, part: &str| assert!(e.to_string().contains(part), "{e}");
        let before = cells.grams().len();

        assert_eq!(
            corpus.establishes(&article).unwrap(),
            Establishes::Submission
        );
        assert_eq!(
            corpus.establishes("elsewhere#1").unwrap(),
            Establishes::Decision
        );
        refused(
            corpus.establishes("no_reference").unwrap_err(),
            "no reference",
        );

        // What the reference leaves no room for.
        let after = Recording::of(&article, &fields).after(Some("later"));
        refused(
            record(&corpus, &mut cells, after, day("2026-10-13")).unwrap_err(),
            "nothing is taken anew",
        );
        let other = Recording::of(&article, &fields).by(Some("another_cell"));
        refused(
            record(&corpus, &mut cells, other, day("2026-10-13")).unwrap_err(),
            "does not record",
        );
        let only = Recording::of(&article, &fields).only(Establishes::Fact);
        refused(
            record(&corpus, &mut cells, only, day("2026-10-13")).unwrap_err(),
            "records a submission, not a fact",
        );
        assert_eq!(cells.grams().len(), before);

        // A submission, and the decision it asks for under the article that
        // takes it, by its reference or by the submission alone.
        let recording = Recording::of(&article, &fields).by(Some(&own));
        let app = record(&corpus, &mut cells, recording, day("2026-10-13"))
            .unwrap()
            .into_gram();
        let findings = bevindingen();
        let elsewhere = Recording::of("elsewhere#1", &findings).referring_to(Some(&app.id));
        refused(
            record(&corpus, &mut cells, elsewhere, day("2026-10-20")).unwrap_err(),
            "asks for the decision of",
        );
        let recording = Recording::of(&deciding, &findings)
            .referring_to(Some(&app.id))
            .explanation(Uitleg::Zonder);
        let decision = record(&corpus, &mut cells, recording, day("2026-10-20"))
            .unwrap()
            .into_decision()
            .unwrap();
        assert_eq!(decision.besluit.refers_to.as_deref(), Some(app.id.as_str()));
        assert!(decision.waarom.is_none());

        // An article that establishes an objection also decides on it: the
        // same reference is the objection when it refers to a decision, and
        // the decision on it when it refers to an objection.
        let objection_article = artikel_van(&corpus, "BEZWAAR");
        let fields = bezwaar_velden("2026-11-01");
        let recording =
            Recording::of(&objection_article, &fields).referring_to(Some(&decision.besluit.id));
        let objection = record(&corpus, &mut cells, recording, day("2026-11-01"))
            .unwrap()
            .into_gram();
        assert_eq!(objection.kind, "BEZWAAR");
        let given = ontvankelijk(&Map::new());
        let only = Recording::of(&objection_article, &given)
            .referring_to(Some(&objection.id))
            .only(Establishes::Submission);
        refused(
            record(&corpus, &mut cells, only, day("2026-11-10")).unwrap_err(),
            "records a decision on a submission, not a submission",
        );
        let recording = Recording::of(&objection_article, &given).referring_to(Some(&objection.id));
        let decided = record(&corpus, &mut cells, recording, day("2026-11-10"))
            .unwrap()
            .into_decision()
            .unwrap();
        assert_eq!(
            decided.besluit.refers_to.as_deref(),
            Some(objection.id.as_str())
        );
    }
}

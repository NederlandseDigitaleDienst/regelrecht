// Loads the fictional test corpus from corpus-poc/regelwerken. Each vaststelling (a set of
// regelwerk versions one bestuursorgaan establishes together) has a pakket.yaml with its
// metadata and analysis, and one YAML file per regelwerk version under regels/<$id>/.
//
// The file contents are kept as the exact strings Vite reads, because the signature covers
// the bytes: what the engine hashes as `regulation_hash` (RFC-013) is what we sign.
import * as yaml from 'js-yaml';

const metaSources = import.meta.glob('../../../corpus-poc/regelwerken/*/pakket.yaml', {
  query: '?raw',
  import: 'default',
  eager: true,
});
const fileSources = import.meta.glob(
  ['../../../corpus-poc/regelwerken/*/regels/**/*.yaml', '../../../corpus-poc/regelwerken/*/rondes/**/*.yaml'],
  { query: '?raw', import: 'default', eager: true },
);
const relationSources = import.meta.glob('../../../corpus-poc/regelwerken/*/relaties.yaml', {
  query: '?raw',
  import: 'default',
  eager: true,
});
const featureSources = import.meta.glob('../../../corpus-poc/regelwerken/*/scenarios/*.feature', {
  query: '?raw',
  import: 'default',
  eager: true,
});

const ROOT = '../../../corpus-poc/regelwerken/';

// Collects every `implements` declaration in the file, so the statement can say which open
// terms of which law this regelwerk fills in (RFC-003).
function collectImplements(doc) {
  const found = [];
  for (const article of doc?.articles ?? []) {
    for (const imp of article?.machine_readable?.implements ?? []) {
      found.push({ law: imp.law, article: String(imp.article ?? ''), open_term: imp.open_term });
    }
  }
  return found;
}

function scopeOf(doc) {
  if (doc?.gemeente_code) return { gemeente_code: doc.gemeente_code };
  if (doc?.waterschap_code) return { waterschap_code: doc.waterschap_code };
  return {};
}

function loadFile(slug, entry) {
  const content = fileSources[`${ROOT}${slug}/${entry.pad}`];
  if (content === undefined) {
    throw new Error(`Bestand ontbreekt in het testcorpus: ${slug}/${entry.pad}`);
  }
  const doc = yaml.load(content);
  // What the pakket says is signed must be what the file is: the manifest names the
  // regelwerk by id and valid_from, so they have to come from the bytes being signed.
  if (doc?.$id !== entry.id || String(doc?.valid_from) !== String(entry.versie)) {
    throw new Error(
      `pakket.yaml van ${slug} noemt ${entry.id}@${entry.versie}, maar ${entry.pad} is ${doc?.$id}@${doc?.valid_from}`,
    );
  }
  return {
    id: entry.id,
    valid_from: String(entry.versie),
    path: entry.pad,
    content,
    name: doc?.name ?? entry.id,
    regulatoryLayer: doc?.regulatory_layer ?? '',
    schema: doc?.$schema ?? '',
    scope: scopeOf(doc),
    establishedBy: entry.bron_vastgesteld_door ?? '',
    legalBasis: (doc?.legal_basis ?? []).map((b) => ({
      law_id: b.law_id,
      article: String(b.article ?? ''),
    })),
    implements: collectImplements(doc),
  };
}

function featuresOf(slug) {
  const prefix = `${ROOT}${slug}/`;
  return Object.entries(featureSources)
    .filter(([key]) => key.startsWith(prefix))
    .map(([key, content]) => ({ path: key.slice(prefix.length), content }))
    .sort((a, b) => a.path.localeCompare(b.path));
}

/**
 * The bouwstand a round drove: the regelwerken of the package, except where the round
 * names an earlier bouwstand of one of them under `regels`.
 */
export function roundFiles(v, nummer) {
  const round = v.rondes.find((r) => r.nummer === nummer);
  return v.files.map((f) => {
    const pad = round?.regels?.[f.id];
    return pad ? loadFile(v.slug, { id: f.id, versie: f.valid_from, pad, bron_vastgesteld_door: f.establishedBy }) : f;
  });
}

export function loadCorpus() {
  const vaststellingen = [];
  for (const [key, raw] of Object.entries(metaSources)) {
    const slug = key.slice(ROOT.length).split('/')[0];
    const meta = yaml.load(raw);
    vaststellingen.push({
      ...meta,
      slug,
      files: (meta.regelwerken ?? []).map((entry) => loadFile(slug, entry)),
      features: featuresOf(slug),
      // Positions a jurist (or a language model, then checked) read in the text: stand-off,
      // pinned by their digest in the round manifest. Null when the package has none yet.
      relaties: relationSources[`${ROOT}${slug}/relaties.yaml`] ?? null,
      rondes: (meta.rondes ?? [{ nummer: 1 }]).map((r) => ({ ...r, datum: r.datum ? String(r.datum) : undefined })),
    });
  }
  return vaststellingen;
}

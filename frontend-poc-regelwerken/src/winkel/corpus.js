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
const fileSources = import.meta.glob('../../../corpus-poc/regelwerken/*/regels/**/*.yaml', {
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

export function loadCorpus() {
  const vaststellingen = [];
  for (const [key, raw] of Object.entries(metaSources)) {
    const slug = key.slice(ROOT.length).split('/')[0];
    const meta = yaml.load(raw);
    vaststellingen.push({
      ...meta,
      slug,
      files: (meta.regelwerken ?? []).map((entry) => loadFile(slug, entry)),
    });
  }
  return vaststellingen;
}

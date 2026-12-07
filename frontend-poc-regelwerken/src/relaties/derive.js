// Derives Hohfeld relations from regelwerken through a profile. A regelwerk never records a
// position itself: a profile (data, one per branch of law) says which construct yields which
// position, and this module only interprets that profile. It knows no term of any branch of
// law; role ids, construct values and act keys all come from the profile and the regelwerken.
//
// Same files and same profile give the same relations, byte for byte, whatever the file order.
//
// Relation = {
//   holder: string, position: string, counterparty: string, act: string,
//   ground: { element: 'regelwerk' | 'profiel', path: string },
// }
//
// The profile format is documented in the header of each profile YAML in this directory.
import * as yaml from 'js-yaml';
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex } from '../lib/attestation/bytes.js';
import { CORRELATIVE } from './hohfeld.js';

/** Hohfeld's correlatives: one table for the whole service, in hohfeld.js. */
export const CORRELATIVES = CORRELATIVE;

const GROUNDS = ['regelwerk', 'profiel'];
const NAME = '{name}';

const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

function compareRelations(a, b) {
  return (
    byKey(a.holder, b.holder) ||
    byKey(a.position, b.position) ||
    byKey(a.counterparty, b.counterparty) ||
    byKey(a.act, b.act) ||
    byKey(a.ground.path, b.ground.path) ||
    byKey(a.ground.element, b.ground.element)
  );
}

/** Value at a dotted path, or undefined. */
function at(value, path) {
  let here = value;
  for (const step of path.split('.')) {
    if (here === null || typeof here !== 'object') return undefined;
    here = here[step];
  }
  return here;
}

function isObject(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

// --- Profile -------------------------------------------------------------------------------

function checkRoleRef(ref, roles, where) {
  if (typeof ref === 'string') {
    if (!(ref in roles)) throw new Error(`${where}: unknown role '${ref}'`);
    if (roles[ref].includes(NAME)) throw new Error(`${where}: role '${ref}' is a template and needs 'from'`);
    return;
  }
  if (!isObject(ref)) throw new Error(`${where}: a role reference is a role key or {role, from, else}`);
  if (!(ref.role in roles) || !roles[ref.role].includes(NAME)) {
    throw new Error(`${where}: '${ref.role}' is not a template role`);
  }
  if (!Array.isArray(ref.from) || ref.from.length === 0) throw new Error(`${where}: 'from' must list sources`);
  for (const source of ref.from) {
    if (source !== 'item' && source !== 'article' && !/^ref:.+/.test(source)) {
      throw new Error(`${where}: unknown source '${source}'`);
    }
  }
  if (ref.else !== undefined) checkRoleRef(ref.else, roles, `${where} (else)`);
}

/** Throws when a profile does not follow the format; returns it unchanged otherwise. */
export function checkProfile(profile) {
  if (!isObject(profile)) throw new Error('profile: not an object');
  if (typeof profile.id !== 'string' || !profile.id) throw new Error('profile: missing id');
  if (!isObject(profile.roles)) throw new Error('profile: missing roles');
  for (const [key, id] of Object.entries(profile.roles)) {
    if (typeof id !== 'string' || !id) throw new Error(`profile: role '${key}' needs a string id`);
  }
  if (!Array.isArray(profile.rules)) throw new Error('profile: missing rules');
  const seen = new Set();
  for (const rule of profile.rules) {
    const where = `profile rule '${rule?.id}'`;
    if (typeof rule?.id !== 'string' || seen.has(rule.id)) throw new Error(`${where}: missing or duplicate id`);
    seen.add(rule.id);
    if (typeof rule.on !== 'string' || !rule.on) throw new Error(`${where}: missing 'on'`);
    if (typeof rule.act !== 'string' || !rule.act) throw new Error(`${where}: missing 'act'`);
    if (!GROUNDS.includes(rule.ground)) throw new Error(`${where}: ground must be one of ${GROUNDS.join(', ')}`);
    if (rule.match !== undefined && !isObject(rule.match) && !Array.isArray(rule.match)) {
      throw new Error(`${where}: match is a map or a list of maps`);
    }
    if (!Array.isArray(rule.emit) || rule.emit.length === 0) throw new Error(`${where}: missing 'emit'`);
    for (const e of rule.emit) {
      if (!(e?.position in CORRELATIVES)) throw new Error(`${where}: unknown position '${e?.position}'`);
      checkRoleRef(e.holder, profile.roles, `${where} holder`);
      checkRoleRef(e.counterparty, profile.roles, `${where} counterparty`);
    }
  }
  return profile;
}

/** Parses and checks a profile in YAML. */
export function loadProfile(yamlText) {
  return checkProfile(yaml.load(yamlText));
}

// --- Matching ------------------------------------------------------------------------------

function fieldMatches(actual, expected) {
  if (isObject(expected) && 'exists' in expected) {
    return (actual !== undefined && actual !== null) === Boolean(expected.exists);
  }
  if (Array.isArray(expected)) return expected.some((e) => fieldMatches(actual, e));
  return actual !== undefined && actual !== null && String(actual) === String(expected);
}

function matches(item, match) {
  if (match === undefined) return true;
  const alternatives = Array.isArray(match) ? match : [match];
  return alternatives.some((alt) => Object.entries(alt).every(([field, expected]) => fieldMatches(at(item, field), expected)));
}

/** Fills {path} placeholders from the context; undefined when one has no value. */
function fill(template, context) {
  let missing = false;
  const out = template.replace(/\{([^{}]+)\}/g, (_, path) => {
    const v = at(context, path);
    if (v === undefined || v === null || isObject(v) || Array.isArray(v)) {
      missing = true;
      return '';
    }
    return String(v);
  });
  return missing ? undefined : out;
}

// --- Regelwerken ---------------------------------------------------------------------------

/** Names in a competent_authority value: one {name} or a list of them. */
function authorityNames(value) {
  const list = Array.isArray(value) ? value : value ? [value] : [];
  return list.map((a) => a?.name).filter((n) => typeof n === 'string' && n.length > 0);
}

/** The authority that carries out an article: its own, else the one at the root. */
function articleAuthorities(doc, article) {
  const own = authorityNames(article.machine_readable?.competent_authority);
  return own.length > 0 ? own : authorityNames(doc.competent_authority);
}

function parse(files) {
  const docs = files.map((f) => {
    const doc = yaml.load(f.content);
    if (!isObject(doc) || typeof doc.$id !== 'string') throw new Error(`${f.path}: not a regelwerk (no $id)`);
    return doc;
  });
  // '<law>#<article>' -> authority names, over all versions present, so file order cannot matter.
  const authorities = new Map();
  for (const doc of docs) {
    for (const article of doc.articles ?? []) {
      const key = `${doc.$id}#${String(article.number)}`;
      const set = authorities.get(key) ?? new Set();
      articleAuthorities(doc, article).forEach((n) => set.add(n));
      authorities.set(key, set);
    }
  }
  return { docs, authorities };
}

function itemsAt(machineReadable, on) {
  const value = at(machineReadable, on);
  if (Array.isArray(value)) return value.map((item, i) => ({ item, suffix: `/${i}` }));
  if (isObject(value)) return [{ item: value, suffix: '' }];
  return [];
}

/** Role ids for a role reference in one construct; [] when nothing resolves it. */
function resolveRole(ref, roles, scope) {
  if (typeof ref === 'string') return [roles[ref]];
  for (const source of ref.from) {
    let names = [];
    if (source === 'item') names = authorityNames(scope.item?.competent_authority);
    else if (source === 'article') names = articleAuthorities(scope.doc, scope.article);
    else {
      const target = at(scope.item, source.slice('ref:'.length));
      names = typeof target === 'string' ? [...(scope.authorities.get(target) ?? [])] : [];
    }
    if (names.length > 0) return [...new Set(names)].sort(byKey).map((n) => roles[ref.role].replaceAll(NAME, n));
  }
  return ref.else !== undefined ? resolveRole(ref.else, roles, scope) : [];
}

/**
 * Relations that the profile derives from the regelwerken. files are { path, content } with
 * YAML content; profile is a parsed profile (loadProfile). Returns the relations, closed under
 * correlatives, deduplicated and sorted, and the places where a rule matched but a role could
 * not be resolved (unresolved), so nothing is dropped silently.
 */
export function deriveRelations(files, profile) {
  checkProfile(profile);
  const { docs, authorities } = parse(files);
  const out = new Map();
  const unresolved = new Map();

  const add = (rel) => out.set(jcs(rel), rel);

  for (const doc of docs) {
    const law = doc.$id;
    for (const article of doc.articles ?? []) {
      const mr = article.machine_readable;
      if (!isObject(mr)) continue;
      const number = String(article.number);
      for (const rule of profile.rules) {
        for (const { item, suffix } of itemsAt(mr, rule.on)) {
          if (!isObject(item) || !matches(item, rule.match)) continue;
          const constructPath = `${law}#${number}/machine_readable/${rule.on.split('.').join('/')}${suffix}`;
          const act = fill(rule.act, { law, article: number, item });
          if (act === undefined) {
            unresolved.set(`${rule.id} ${constructPath}`, { rule: rule.id, path: constructPath, reason: 'act' });
            continue;
          }
          const ground = rule.ground === 'regelwerk'
            ? { element: 'regelwerk', path: constructPath }
            : { element: 'profiel', path: `${profile.id}/${rule.id}` };
          const scope = { doc, article, item, authorities };
          for (const e of rule.emit) {
            const holders = resolveRole(e.holder, profile.roles, scope);
            const counterparties = resolveRole(e.counterparty, profile.roles, scope);
            if (holders.length === 0 || counterparties.length === 0) {
              unresolved.set(`${rule.id} ${constructPath}`, { rule: rule.id, path: constructPath, reason: 'role' });
              continue;
            }
            for (const holder of holders) {
              for (const counterparty of counterparties) {
                add({ holder, position: e.position, counterparty, act, ground });
                add({ holder: counterparty, position: CORRELATIVES[e.position], counterparty: holder, act, ground: { ...ground } });
              }
            }
          }
        }
      }
    }
  }

  const relations = [...out.values()].sort(compareRelations);
  const unresolvedList = [...unresolved.values()].sort((a, b) => byKey(a.path, b.path) || byKey(a.rule, b.rule));
  return { relations, unresolved: unresolvedList };
}

/**
 * Relations whose correlative (the counterparty's correlative position towards the holder, for
 * the same act) is absent. The ground is not compared: a correlative may rest on another ground.
 */
export function missingCorrelatives(relations) {
  const key = (holder, position, counterparty, act) => jcs([holder, position, counterparty, act]);
  const present = new Set(relations.map((r) => key(r.holder, r.position, r.counterparty, r.act)));
  return relations.filter((r) => {
    const correlative = CORRELATIVES[r.position];
    return correlative === undefined || !present.has(key(r.counterparty, correlative, r.holder, r.act));
  });
}

/** Hex SHA-256 over the canonical JSON (RFC 8785) of the relations. */
export function relationsDigest(relations) {
  return sha256Hex(jcs(relations));
}

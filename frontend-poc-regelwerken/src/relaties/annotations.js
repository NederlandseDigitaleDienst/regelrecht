// Stand-off annotations of jural relations read in the TEXT of a regelwerk, by a jurist or by
// a language model whose reading a person then checks. They never touch the regelwerk: like
// the notes of RFC-005 they sit beside it and anchor to the text by quote.
//
// Format of relaties.yaml (one per package, next to pakket.yaml):
//
//   relaties:
//     - holder: <role id>               opaque; the profile gives role ids their meaning
//       position: <one of the eight>    see POSITIONS in hohfeld.js
//       counterparty: <role id>
//       act: <law>#<article>[#<term>]   the act the position is about, as in the contract
//       anker:                          where the text says so (W3C TextQuoteSelector style)
//         regelwerk: <$id>
//         artikel: '<number>'
//         citaat: <exact quote from the article text>
//         prefix: <optional, text just before the quote>
//         suffix: <optional, text just after the quote>
//       door: <who read it, e.g. 'voorbeeld, nog niet nagekeken door een jurist'>
//       toelichting: <optional, why the text reads this way>
//
// An annotation names one side of a relation; its correlative follows from hohfeld.js and is
// not written down. Quotes are compared with runs of whitespace collapsed to one space, because
// article texts are wrapped at a fixed width and a quote may span a line break.
import * as yaml from 'js-yaml';
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex } from '../lib/attestation/bytes.js';
import { isPosition } from './hohfeld.js';

const squash = (s) => String(s ?? '').replace(/\s+/g, ' ').trim();
const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** One entry in canonical form: strings trimmed, quotes squashed, optional fields left out. */
function normalizeEntry(e, i) {
  const where = `relaties[${i}]`;
  for (const k of ['holder', 'position', 'counterparty', 'act', 'door']) {
    if (typeof e?.[k] !== 'string' || !e[k].trim()) throw new Error(`${where}: '${k}' ontbreekt`);
  }
  if (!isPosition(e.position)) throw new Error(`${where}: onbekende positie '${e.position}'`);
  const a = e.anker ?? {};
  for (const k of ['regelwerk', 'artikel', 'citaat']) {
    if (a[k] === undefined || a[k] === null || !String(a[k]).trim()) throw new Error(`${where}: 'anker.${k}' ontbreekt`);
  }
  return {
    holder: e.holder.trim(),
    position: e.position,
    counterparty: e.counterparty.trim(),
    act: e.act.trim(),
    anker: {
      regelwerk: String(a.regelwerk).trim(),
      artikel: String(a.artikel).trim(),
      citaat: squash(a.citaat),
      prefix: a.prefix ? squash(a.prefix) : undefined,
      suffix: a.suffix ? squash(a.suffix) : undefined,
    },
    door: e.door.trim(),
    toelichting: e.toelichting ? squash(e.toelichting) : undefined,
  };
}

/**
 * Read relaties.yaml. Returns the entries in canonical form, the relations they assert (ground
 * 'annotatie', path '<regelwerk>#<artikel>') and their anchors, all in file order.
 */
export function loadAnnotations(yamlText) {
  const doc = yaml.load(yamlText) ?? {};
  const list = doc.relaties ?? [];
  if (!Array.isArray(list)) throw new Error("'relaties' is geen lijst");
  const entries = list.map(normalizeEntry);
  const relations = entries.map((e) => ({
    holder: e.holder,
    position: e.position,
    counterparty: e.counterparty,
    act: e.act,
    ground: { element: 'annotatie', path: `${e.anker.regelwerk}#${e.anker.artikel}` },
  }));
  const anchors = entries.map((e) => ({ ...e.anker }));
  return { entries, relations, anchors };
}

function countOccurrences(haystack, needle) {
  let n = 0;
  for (let i = haystack.indexOf(needle); i !== -1; i = haystack.indexOf(needle, i + 1)) n++;
  return n;
}

/**
 * Anchors that do not resolve in the regelwerk files ({ content }): the regelwerk or article is
 * missing, the quote is not in the article text, or it occurs more than once and prefix/suffix
 * do not tell the places apart. An empty list means every anchor was found exactly once.
 */
export function checkAnchors(annotations, files) {
  const texts = new Map();
  for (const f of files) {
    const doc = yaml.load(f.content);
    for (const a of doc?.articles ?? []) texts.set(`${doc.$id}#${String(a.number)}`, squash(a.text));
  }
  const anchors = annotations.anchors ?? annotations;
  const problems = [];
  for (const anchor of anchors) {
    const key = `${anchor.regelwerk}#${anchor.artikel}`;
    const text = texts.get(key);
    let reden = null;
    if (text === undefined) {
      reden = [...texts.keys()].some((k) => k.startsWith(`${anchor.regelwerk}#`)) ? 'artikel-ontbreekt' : 'regelwerk-ontbreekt';
    } else {
      const citaat = squash(anchor.citaat);
      const withContext = `${anchor.prefix ? squash(anchor.prefix) + ' ' : ''}${citaat}${anchor.suffix ? ' ' + squash(anchor.suffix) : ''}`;
      // Context may sit flush against the quote or across a space; try both.
      const flush = `${anchor.prefix ? squash(anchor.prefix) : ''}${citaat}${anchor.suffix ? squash(anchor.suffix) : ''}`;
      const n = Math.max(countOccurrences(text, withContext), countOccurrences(text, flush));
      if (n === 0) reden = 'citaat-niet-gevonden';
      else if (n > 1) reden = 'meerduidig';
    }
    if (reden) problems.push({ ...anchor, reden });
  }
  return problems.sort((a, b) => byKey(`${a.regelwerk}#${a.artikel}#${a.citaat}`, `${b.regelwerk}#${b.artikel}#${b.citaat}`));
}

/**
 * Fingerprint of a set of annotations: SHA-256 (hex) over the JCS of the canonical entries,
 * sorted by their own JCS text, so the order in the file does not matter. Accepts the result of
 * loadAnnotations or a list of raw entries.
 */
export async function annotationsDigest(annotations) {
  const entries = Array.isArray(annotations) ? annotations.map(normalizeEntry) : annotations.entries;
  const sorted = entries.map((e) => [jcs(e), e]).sort((a, b) => byKey(a[0], b[0])).map(([, e]) => e);
  return sha256Hex(jcs(sorted));
}

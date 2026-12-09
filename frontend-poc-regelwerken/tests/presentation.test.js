// The deck against the app: every slide is a kind the deck renders, every route opens a
// screen and a package that exist, and every highlight names an anchor that a view carries.
// A typo in dias.yaml would otherwise show only mid-talk, as a slide that points at nothing.
import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as yaml from 'js-yaml';
import { describe, expect, it } from 'vitest';
import { note } from '../src/verkenning/sections.js';

const src = resolve(import.meta.dirname, '../src');
const slides = yaml.load(readFileSync(resolve(src, 'presentation/dias.yaml'), 'utf8'));
const view = (name) => readFileSync(resolve(src, 'views', name), 'utf8');
const corpus = resolve(import.meta.dirname, '../../corpus-poc/regelwerken');
const packages = new Set(readdirSync(corpus, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name));
const roundsOf = (slug) => (yaml.load(readFileSync(resolve(corpus, slug, 'pakket.yaml'), 'utf8')).rondes ?? []).map((r) => r.nummer);
const KINDS = ['title', 'statement', 'section', 'demo', 'closing'];
/** The view a route opens, as App.vue picks it. */
const VIEWS = {
  testbaan: () => 'TestbaanView.vue',
  vaststellen: (slug) => (slug ? 'EstablishView.vue' : 'InboxView.vue'),
  winkel: (slug) => (slug ? 'PublishedView.vue' : 'StoreView.vue'),
  log: () => 'LogView.vue',
  verkenning: () => 'VerkenningView.vue',
};

/**
 * Whether the view carries this anchor: literally, or as a per-round anchor
 * `prefix-${r.round.nummer}` whose number is a round of the package on screen.
 */
function anchored(source, value, slug) {
  if (source.includes(`data-highlight="${value}"`)) return true;
  // The note's sections carry the slug of their heading.
  if (source.includes(':data-highlight="s.anchor"')) return note.sections.some((s) => s.anchor === value);
  const m = value.match(/^([a-z-]+-)(\d+)$/);
  if (!m || !slug) return false;
  const perRound = source.includes(`:data-highlight="\`${m[1]}\${r.round.nummer}\``);
  return perRound && roundsOf(slug).includes(Number(m[2]));
}

describe('the presentation', () => {
  it('has the story in order: a title first, a closing last', () => {
    expect(slides[0].kind).toBe('title');
    expect(slides.at(-1).kind).toBe('closing');
  });

  it.each(slides.map((s, i) => [i + 1, s]))('slide %i closes every bold it opens', (_, s) => {
    // An odd number of ** means a line was cut short: in YAML, " #" starts a comment, so
    // "PR #2181" unquoted loses everything from the #.
    for (const line of [s.title, s.subtitle, s.lead, ...(s.lines ?? []), ...(s.bullets ?? [])].filter(Boolean)) {
      expect((String(line).match(/\*\*/g) ?? []).length % 2, line).toBe(0);
    }
  });

  it.each(slides.map((s, i) => [i + 1, s]))('slide %i is a kind the deck renders', (_, s) => {
    expect(KINDS).toContain(s.kind);
    if (s.kind === 'demo') expect(s.route, 'a demo slide opens a screen').toBeTruthy();
  });

  it.each(slides.filter((s) => s.route).map((s) => [s.title, s]))('"%s" opens a screen that exists', (_, s) => {
    const [, section, slug] = s.route.split('/');
    expect(Object.keys(VIEWS)).toContain(section);
    if (slug) expect(packages.has(slug), `package ${slug}`).toBe(true);
  });

  it('rejects an anchor that is no heading of the note', () => {
    expect(anchored(view('VerkenningView.vue'), 'bestaat-niet')).toBe(false);
    expect(note.sections.map((x) => x.anchor)).toContain('herkomst');
  });

  it('rejects an anchor for a round the package does not have', () => {
    expect(anchored(view('TestbaanView.vue'), 'ronde-9', 'vlietdorp-kwijtschelding')).toBe(false);
    expect(anchored(view('PublishedView.vue'), 'nagerekend', 'vlietdorp-kwijtschelding')).toBe(false);
  });

  it.each(slides.filter((s) => s.highlight).map((s) => [s.title, s]))('"%s" points at an anchor a view carries', (_, s) => {
    const m = s.highlight.match(/^\[data-highlight="([^"]+)"\]$/);
    expect(m, 'highlight is a data-highlight selector').toBeTruthy();
    const [, section, slug] = s.route.split('/');
    expect(anchored(view(VIEWS[section](slug)), m[1], slug), `anchor ${m[1]} on ${s.route}`).toBe(true);
  });
});

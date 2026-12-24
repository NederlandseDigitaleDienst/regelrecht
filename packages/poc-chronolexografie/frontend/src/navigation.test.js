import { nextTick, reactive } from 'vue';
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

// The game itself is not played here: choosing a case and beginning a
// scenario only set `state`, as state.js does once the cell agrees.
const casus = {
  id: 'vakantieverlof',
  titel: 'Vakantieverlof',
  scenarios: [{ naam: 'Aanvraag wordt verleend' }, { naam: 'Bezwaar te laat: niet-ontvankelijk' }],
};
const state = reactive({ casus: null, scenario: null, fout: '' });
const calls = [];
// Set to make the cell refuse the next choice of a case.
let refuse = false;
// The source on an engine release (release.js); `weg` when it cannot be read.
const pinned = { weg: false };
vi.mock('./state.js', () => ({
  state,
  kiezen: async (id) => {
    calls.push(['kiezen', id]);
    if (refuse) return false;
    state.casus = { ...casus, id };
    state.scenario = null;
    return true;
  },
  beginScenario: async (naam) => {
    calls.push(['beginScenario', naam]);
    state.scenario = naam;
    return true;
  },
  naarKeuze: () => {
    calls.push(['naarKeuze']);
    state.casus = null;
    state.scenario = null;
  },
}));
vi.mock('./api.js', () => ({
  // `uit-bron` stands for a case from a hidden source (verborgen.js): the
  // address must not consult the hidden list, and opens any case the cell has.
  api: { casussen: async () => ({ casussen: [{ id: 'vakantieverlof' }, { id: 'uit-bron', bron: 'voorbeeld' }] }) },
  bronLijst: async () => [
    { naam: 'voorbeeld', verborgen: true },
    { naam: 'vast', verborgen: true, engine: 'engine-v1.2.3' },
  ],
  haalEenBron: async (naam) =>
    pinned.weg ? { naam, fout: 'bron niet beschikbaar' } : { naam, bestanden: { 'casussen/op-release.yaml': '' } },
}));

// The address bar and the history of one tab.
const listeners = {};
const entries = [];
const replaced = [];
const location = { pathname: '/', search: '', hash: '', replace: (url) => replaced.push(url) };
const go = (url) => Object.assign(location, { pathname: new URL(url, 'http://x').pathname });
vi.stubGlobal('window', {
  location,
  history: {
    state: null,
    pushState: (_s, _t, url) => {
      entries.push(url);
      go(url);
    },
    replaceState: (_s, _t, url) => go(url),
  },
  addEventListener: (type, fn) => (listeners[type] = fn),
});

const { followAddress, toChoice, unknown } = await import('./navigation.js');

const flush = async () => {
  for (let i = 0; i < 5; i++) await nextTick();
};

// Follow the address once for the whole file, as App.vue does on mounting;
// the page opens on the choice screen.
const started = vi.fn();
beforeAll(() => followAddress(started));

beforeEach(() => {
  unknown.value = null;
  started.mockClear();
  calls.length = 0;
  entries.length = 0;
  refuse = false;
  Object.assign(state, { casus: null, scenario: null, fout: '' });
});

describe('the address', () => {
  it('opens the scenario a link names, and writes each choice after that', async () => {
    go('/vakantieverlof/bezwaar-te-laat-niet-ontvankelijk');
    await listeners.popstate();
    expect(calls).toEqual([
      ['kiezen', 'vakantieverlof'],
      ['beginScenario', 'Bezwaar te laat: niet-ontvankelijk'],
    ]);
    expect(started).toHaveBeenCalledOnce();
    expect(entries).toEqual([]);

    state.scenario = 'Aanvraag wordt verleend';
    await flush();
    expect(entries).toEqual(['/vakantieverlof/aanvraag-wordt-verleend']);

    state.casus = null;
    state.scenario = null;
    await flush();
    expect(entries.at(-1)).toBe('/');
  });

  it('follows the browser back to the case, keeping it chosen', async () => {
    Object.assign(state, { casus, scenario: 'Aanvraag wordt verleend' });
    go('/vakantieverlof');
    await listeners.popstate();
    expect(state.casus.id).toBe('vakantieverlof');
    expect(state.scenario).toBeNull();
    expect(calls).toEqual([]);
  });

  it('follows the browser back to the choice screen', async () => {
    Object.assign(state, { casus });
    go('/');
    await listeners.popstate();
    expect(calls).toEqual([['naarKeuze']]);
  });

  it('names an unknown case or scenario, and leaves its address in the bar', async () => {
    go('/bestaat-niet');
    await listeners.popstate();
    expect(unknown.value).toEqual({ casus: 'bestaat-niet', weg: [] });
    expect(location.pathname).toBe('/bestaat-niet');

    go('/vakantieverlof/bestaat-niet');
    await listeners.popstate();
    expect(unknown.value).toEqual({ casus: 'Vakantieverlof', scenario: 'bestaat-niet' });
    expect(location.pathname).toBe('/vakantieverlof/bestaat-niet');
    // A mistyped link costs no saved game; the choice screen forgets it.
    expect(calls).not.toContainEqual(['naarKeuze']);

    await toChoice();
    expect(unknown.value).toBeNull();
    expect(location.pathname).toBe('/');
  });

  it('opens a case from a hidden source by its address', async () => {
    go('/uit-bron');
    await listeners.popstate();
    expect(unknown.value).toBeNull();
    expect(calls).toEqual([['kiezen', 'uit-bron']]);
    expect(location.pathname).toBe('/uit-bron');
  });

  it('sends a case of a source on an engine release on to the app of that release', async () => {
    go('/op-release/aanvraag-wordt-verleend');
    location.search = '?alle-casussen';
    await listeners.popstate();
    location.search = '';
    expect(replaced).toEqual(['/engine-v1.2.3/op-release/aanvraag-wordt-verleend?alle-casussen']);
    expect(unknown.value).toBeNull();
    expect(calls).toEqual([]);
  });

  it('names a source on a release that could not be read, for an unknown case', async () => {
    pinned.weg = true;
    go('/op-release');
    await listeners.popstate();
    pinned.weg = false;
    expect(unknown.value).toEqual({ casus: 'op-release', weg: ['vast'] });
    expect(location.pathname).toBe('/op-release');
  });

  it('stays on an address the cell could not open, so a reload tries it again', async () => {
    go('/vakantieverlof/aanvraag-wordt-verleend');
    refuse = true;
    await listeners.popstate();
    expect(location.pathname).toBe('/vakantieverlof/aanvraag-wordt-verleend');
    expect(calls).toEqual([['kiezen', 'vakantieverlof']]);
  });
});

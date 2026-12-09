// The decision in short, before it is taken and after: its outcome and the
// article it is taken under, never the letter. Once taken, the letter is
// sent with one button and can be read in a sheet on request.
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { artikelNaam } from '../gedeeld/keten';
import type { Berichtenspec, Gram, Vormen, Waarom } from '../gedeeld/types';
import BesluitWeergave from './BesluitWeergave.vue';
import { maakCasus } from '../testondersteuning/casus';

const vastleggen = vi.fn(async () => ({}));
const { maakBericht } = vi.hoisted(() => ({ maakBericht: vi.fn(() => ({ schendingen: [] as unknown[] })) }));
vi.mock('./api', () => ({ backofficeApi: { vastleggen: (...a: unknown[]) => vastleggen(...(a as [])) } }));
vi.mock('../gedeeld/api', () => ({ gedeeldApi: { klok: async () => ({ datum: '2026-11-25' }) } }));
// What goes into the frozen message is bericht.test.ts's concern; here only that the button sends one.
vi.mock('../gedeeld/bericht', async (eigen) => ({
  ...(await eigen<typeof import('../gedeeld/bericht')>()),
  templateVoor: () => ({ id: 'beschikking' }),
  maakBericht,
}));
vi.mock('../gedeeld/verzending', async (eigen) => ({
  ...(await eigen<typeof import('../gedeeld/verzending')>()),
  verzendvelden: () => ({ inhoud: 'brief', hash: 'h' }),
}));

enableAutoUnmount(afterEach);

const casus = maakCasus({ besluit: 'wet#2', uitkomst: 'verleend', vandaag: '2026-12-01' });
const besluit: Gram = {
  id: 'b',
  kind: 'BESCHIKKING',
  basis: 'wet#2',
  refers_to: 'a',
  outputs: { verleend: false },
  recorded_on: '2026-11-25',
  recording_actor: 'gemeente',
};
const berichten = { templates: [], verzending: { feit: 'beleid#9#bericht_verzonden' } } as unknown as Berichtenspec;
const vormen = { teksten: {}, indieningen: {}, besluiten: {}, berichten } as unknown as Vormen;

function toon(voorlopig: boolean, waarom: Waarom | null = null, verzenden = true) {
  return mount(BesluitWeergave, {
    props: { besluit, casus, vormen, celNaam: () => 'gemeente Voorbeeld', voorlopig, toegewezen: false, grammen: [besluit], waarom, verzenden },
    global: { stubs: { teleport: true, Bericht: { name: 'Bericht', template: '<div class="brief" />' } } },
  });
}
const knoppen = (w: ReturnType<typeof toon>) => w.findAll('nldd-button').map((b) => b.attributes('text'));

describe('the decision in short', () => {
  it('folds what the decision rests on into a sheet, and keeps the article it is taken under in view', async () => {
    const waarom: Waarom = {
      ingevuld: [{ law_id: 'wet', article: '2', term: 'loopbeperking', filled_by: 'finding' }],
      antwoorden: [],
      bevindingen: [],
    } as unknown as Waarom;
    for (const voorlopig of [true, false]) {
      const w = toon(voorlopig, waarom);
      const sheet = () => w.find('nldd-sheet[accessible-label="Onderbouwing"]');
      // Collapsed by default: the sheet is closed, and "Op grond van" stands outside it.
      expect(sheet().attributes('open')).toBeUndefined();
      const buiten = w.findAll('nldd-list-item').filter((r) => !sheet().element.contains(r.element));
      expect(buiten.map((r) => r.find('nldd-text-cell').attributes('text'))).toContain('Op grond van');
      // The list itself stands only in the sheet, not inline.
      const lijsten = w.findAll('nldd-list[accessible-label="Waarop het besluit rust"]');
      expect(lijsten.filter((l) => !sheet().element.contains(l.element))).toHaveLength(0);
      // The link opens it, with the article of each open term.
      await w.find('a[href="#waarop-het-besluit-rust"]').trigger('click');
      expect(sheet().attributes('open')).toBe('true');
      const rij = sheet().find('nldd-list[accessible-label="Waarop het besluit rust"] nldd-text-cell');
      expect(rij.attributes('supporting-text')).toContain(artikelNaam('wet#2'));
    }
  });

  it('keeps the sentence that it rests on nothing inline, with nothing to fold', () => {
    const w = toon(true, { ingevuld: [], antwoorden: [], bevindingen: [] });
    expect(w.find('a[href="#waarop-het-besluit-rust"]').exists()).toBe(false);
    expect(w.find('nldd-sheet[accessible-label="Onderbouwing"]').exists()).toBe(false);
    expect(w.text()).toContain('Dit besluit vulde geen open begrip in');
  });

  it('asks for what a preview rests on only on request, and says while it is computed', async () => {
    const zonder = mount(BesluitWeergave, {
      props: { besluit, casus, vormen, celNaam: () => 'gemeente Voorbeeld', voorlopig: true, toegewezen: false, waaromTeVragen: true },
      global: { stubs: { teleport: true } },
    });
    const titels = () => zonder.findAll('nldd-title').map((t) => t.attributes('text'));
    expect(titels()).toContain('Waarop het besluit rust');
    const link = zonder.find('nldd-link a[href="#waarop-het-besluit-rust"]');
    expect(link.text()).toBe('Bereken de onderbouwing');
    await link.trigger('click');
    expect(zonder.emitted('waarom')).toHaveLength(1);
    await zonder.setProps({ waaromLaadt: true });
    expect(zonder.find('nldd-activity-indicator').attributes('text')).toBe('De onderbouwing wordt berekend');
    expect(zonder.find('nldd-link a[href="#waarop-het-besluit-rust"]').exists()).toBe(false);
    await zonder.setProps({ waaromLaadt: false, waaromFout: 'De server is op dit moment te druk.' });
    const banner = zonder.find('nldd-banner');
    expect([banner.attributes('text'), banner.attributes('supporting-text')]).toEqual(['De onderbouwing lukt niet', 'De server is op dit moment te druk.']);
    // While the preview itself is computed anew, nothing to ask yet.
    await zonder.setProps({ waaromFout: '', waaromTeVragen: false });
    expect(titels()).not.toContain('Waarop het besluit rust');
  });

  it('shows the outcome and the article before it is taken, and no letter or way to send one', () => {
    const w = toon(true);
    const tag = w.find('nldd-title nldd-tag');
    expect([tag.attributes('text'), tag.attributes('color')]).toEqual(['Afgewezen', 'critical']);
    const grondslag = w.findAll('nldd-list-item').map((r) => r.findAll('nldd-text-cell').map((c) => c.attributes('text'))).find((r) => r[0] === 'Op grond van');
    expect(grondslag).toEqual(['Op grond van', artikelNaam('wet#2')]);
    expect(w.find('.brief').exists()).toBe(false);
    expect(knoppen(w)).not.toContain('Bericht verzenden');
    expect(w.find('a[href="#brief"]').exists()).toBe(false);
  });

  it('once taken, sends the letter with one button without showing it', async () => {
    const w = toon(false);
    expect(w.find('.brief').exists()).toBe(false);
    // A letter that keeps its template has no banner.
    expect(w.find('nldd-banner[variant="critical"]').exists()).toBe(false);
    const verzend = w.findAll('nldd-button').find((b) => b.attributes('text') === 'Bericht verzenden');
    expect(verzend).toBeDefined();
    await verzend?.trigger('click');
    await flushPromises();
    expect(vastleggen).toHaveBeenCalledWith(
      { cel: 'gemeente', feit: 'beleid#9#bericht_verzonden', velden: { inhoud: 'brief', hash: 'h' } },
      expect.any(String),
    );
    expect(w.emitted('verzonden')).toHaveLength(1);
  });

  it('offers no button to send the letter to whom may not send it, such as a reader', () => {
    expect(knoppen(toon(false, null, false))).not.toContain('Bericht verzenden');
  });

  it('names a violation of the letter beside the send button, since the letter itself is not on the screen', async () => {
    maakBericht.mockReturnValueOnce({ schendingen: [{ soort: 'deel', tekst: 'Ondertekening ontbreekt' }] });
    const w = toon(false);
    const banner = w.find('nldd-banner[variant="critical"]');
    expect(banner.attributes('text')).toBe('Het bericht heeft een fout');
    // A message with a violation does not go out; the button stays on and says so on a click.
    const verzend = w.findAll('nldd-button').find((b) => b.attributes('text') === 'Bericht verzenden');
    expect(verzend?.attributes('disabled')).toBeUndefined();
    await verzend?.trigger('click');
    await flushPromises();
    expect(vastleggen).not.toHaveBeenCalled();
  });

  it('shows the letter in a sheet only when asked', async () => {
    const w = toon(false);
    const sheet = () => w.find('nldd-sheet[accessible-label="Brief"]');
    expect(sheet().attributes('open')).toBeUndefined();
    await w.find('a[href="#brief"]').trigger('click');
    expect(sheet().attributes('open')).toBe('true');
    expect(sheet().find('.brief').exists()).toBe(true);
  });
});

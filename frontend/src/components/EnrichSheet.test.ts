import { afterEach, describe, expect, it, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import type { VueWrapper } from '@vue/test-utils';
import EnrichSheet from './EnrichSheet.vue';

type Request = (provider?: string, articles?: string[]) => Promise<{ alreadyRunning: boolean; tooMany: boolean; refusal?: string }>;

const started = { alreadyRunning: false, tooMany: false };

let mounted: VueWrapper | null = null;
afterEach(() => {
  mounted?.unmount();
  mounted = null;
});

async function flush(w: VueWrapper) {
  for (let i = 0; i < 4; i += 1) {
    await Promise.resolve();
    await w.vm.$nextTick();
  }
}

async function openSheet(articleNumber: string | null, request: Request) {
  const w = mount(EnrichSheet, { props: { articleNumber, request }, attachTo: document.body });
  mounted = w;
  (w.vm as unknown as { show: () => void }).show();
  await flush(w);
  return w;
}

// The sheet teleports to the body.
function inSheet(selector: string): HTMLElement[] {
  return [...document.body.querySelectorAll<HTMLElement>(`[data-testid="enrich-sheet"] ${selector}`)];
}
function field(value: string): HTMLElement {
  const el = inSheet('nldd-radio-button-field').find((f) => f.getAttribute('value') === value);
  if (!el) throw new Error(`no radio with value ${JSON.stringify(value)}`);
  return el;
}
// Pick a radio the way nldd-radio-button-group reports it.
function pick(value: string): void {
  field(value).dispatchEvent(
    new CustomEvent('change', { detail: { checked: true, value }, bubbles: true, composed: true }),
  );
}
async function submit(w: VueWrapper) {
  inSheet('form')[0]!.dispatchEvent(new Event('submit', { cancelable: true }));
  await flush(w);
}
const errorText = () =>
  inSheet('[data-testid="enrich-sheet-error"]')[0]?.getAttribute('supporting-text') ?? null;

describe('EnrichSheet', () => {
  const providerHelp = () => inSheet('[data-testid="enrich-sheet-provider-help"]')[0]?.textContent?.trim();

  it('says the default is the environment model when the traject sets none', async () => {
    await openSheet('3', vi.fn<Request>().mockResolvedValue(started));
    expect(providerHelp()).toBe('Standaard is het model dat voor deze omgeving is ingesteld.');
  });

  it('names the traject model as the default when the traject sets one', async () => {
    const w = mount(EnrichSheet, {
      props: { articleNumber: '3', request: vi.fn<Request>().mockResolvedValue(started), trajectProvider: 'opencode' },
      attachTo: document.body,
    });
    mounted = w;
    (w.vm as unknown as { show: () => void }).show();
    await flush(w);
    expect(providerHelp()).toBe('Standaard is het model van dit traject: VLAM (DeepSeek).');
  });

  it('falls back to the environment sentence for a traject model the menu does not know', async () => {
    const w = mount(EnrichSheet, {
      props: { articleNumber: '3', request: vi.fn<Request>().mockResolvedValue(started), trajectProvider: 'retired' },
      attachTo: document.body,
    });
    mounted = w;
    (w.vm as unknown as { show: () => void }).show();
    await flush(w);
    expect(providerHelp()).toBe('Standaard is het model dat voor deze omgeving is ingesteld.');
  });

  it('asks for the open article by default, with the default model', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet('3', request);
    expect(field('article').getAttribute('label')).toBe('Artikel 3');

    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, ['3']);
    expect(w.emitted('requested')).toEqual([[{ article: '3' }]]);
  });

  it('offers a check only for an article that has a model', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    await openSheet('3', request);
    expect(inSheet('nldd-radio-button-group[name="recipe"]')).toHaveLength(0);
    mounted?.unmount();

    const w = mount(EnrichSheet, {
      props: { articleNumber: '3', request, articleModel: { execution: {} } },
      attachTo: document.body,
    });
    mounted = w;
    (w.vm as unknown as { show: () => void }).show();
    await flush(w);
    expect(inSheet('nldd-radio-button-group[name="recipe"]')).toHaveLength(1);

    pick('verify');
    await flush(w);
    expect(inSheet('[data-testid="enrich-sheet-submit"]')[0]?.getAttribute('text')).toBe('Start controle');
    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, ['3'], 'verify');
  });

  it('does not ask for a check of the whole regelwerk when the reach changed after the choice', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = mount(EnrichSheet, {
      props: { articleNumber: '3', request, articleModel: { execution: {} } },
      attachTo: document.body,
    });
    mounted = w;
    (w.vm as unknown as { show: () => void }).show();
    await flush(w);

    pick('verify');
    pick('law');
    await flush(w);
    expect(inSheet('nldd-radio-button-group[name="recipe"]')).toHaveLength(0);
    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, undefined);
  });

  it('offers only the whole regelwerk on an annex and says annexes are left out', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet('Bijlage A', request);
    expect(inSheet('nldd-radio-button-field[value="article"]')).toHaveLength(0);
    expect(inSheet('[data-testid="enrich-sheet-annexes"]')[0]?.getAttribute('text')).toBe(
      'Bijlagen worden nog niet verrijkt',
    );

    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, undefined);
  });

  it('asks for the whole regelwerk when that is chosen', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet('3', request);

    pick('law');
    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, undefined);
    expect(w.emitted('requested')).toEqual([[{ article: null }]]);
  });

  it('offers no choice of reach without an open article', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet(null, request);
    expect(inSheet('nldd-radio-button-group[name="reach"]')).toHaveLength(0);

    await submit(w);

    expect(request).toHaveBeenCalledWith(undefined, undefined);
  });

  it('passes the chosen model, shown under its own name', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet('3', request);
    expect(field('opencode').getAttribute('label')).toContain('VLAM');

    pick('opencode');
    await submit(w);

    expect(request).toHaveBeenCalledWith('opencode', ['3']);
  });

  it.each([
    [{ alreadyRunning: true, tooMany: false }, 'loopt al een verrijking'],
    [{ alreadyRunning: false, tooMany: true }, 'te veel verrijkingen'],
  ])('reports a refusal in the sheet and reports no start', async (outcome, text) => {
    const w = await openSheet('3', vi.fn<Request>().mockResolvedValue(outcome));

    await submit(w);

    expect(errorText()).toContain(text);
    expect(w.emitted('requested')).toBeUndefined();
  });

  it('says which run is in the way when the server names it', async () => {
    const refusal = 'Er loopt al een verrijking van artikel 3. Wacht tot die klaar is, of kies een ander artikel.';
    const w = await openSheet(
      '3',
      vi.fn<Request>().mockResolvedValue({ alreadyRunning: true, tooMany: false, refusal }),
    );

    await submit(w);

    expect(errorText()).toBe(refusal);
  });

  it('reports a failed request in the sheet', async () => {
    const w = await openSheet('3', vi.fn<Request>().mockRejectedValue(new Error('500')));

    await submit(w);

    expect(errorText()).toContain('kon niet worden aangevraagd');
    expect(w.emitted('requested')).toBeUndefined();
  });

  it('starts from the defaults each time it opens', async () => {
    const request = vi.fn<Request>().mockResolvedValue({ alreadyRunning: true, tooMany: false });
    const w = await openSheet('3', request);
    pick('law');
    pick('claude');
    await submit(w);
    expect(errorText()).not.toBeNull();

    (w.vm as unknown as { show: () => void }).show();
    await flush(w);

    expect(errorText()).toBeNull();
    request.mockResolvedValue(started);
    await submit(w);
    expect(request).toHaveBeenLastCalledWith(undefined, ['3']);
  });

  it('does not send a second request while the first is under way', async () => {
    let finish: (outcome: typeof started) => void = () => {};
    const request = vi.fn<Request>().mockImplementation(
      () => new Promise((resolve) => { finish = resolve; }),
    );
    const w = await openSheet('3', request);

    await submit(w);
    await submit(w);
    finish(started);
    await flush(w);

    expect(request).toHaveBeenCalledTimes(1);
  });

  describe('readers in other laws', () => {
    const premie = { execution: { output: [{ name: 'premie' }] } };
    const found = {
      consumers: [
        { law_id: 'andere_wet', article: '7', target: 'premie', kind: 'source_output' },
        { law_id: 'derde_wet', article: '1', target: 'elders', kind: 'source_output' },
      ],
      complete: true,
    };
    async function openWith(loadReaders: () => Promise<typeof found | null>) {
      const w = mount(EnrichSheet, {
        props: { articleNumber: '2', articleModel: premie, request: vi.fn<Request>(), loadReaders },
        attachTo: document.body,
      });
      mounted = w;
      (w.vm as unknown as { show: () => void }).show();
      await flush(w);
      return w;
    }
    const rows = () => inSheet('[data-testid="enrich-sheet-readers"] nldd-text-cell').map((c) => c.getAttribute('text'));

    it('lists the readers of the article, and of the regelwerk when that is chosen', async () => {
      const w = await openWith(async () => found);
      expect(rows()).toEqual(['andere_wet, artikel 7']);

      pick('law');
      await flush(w);
      expect(rows()).toEqual(['andere_wet, artikel 7', 'derde_wet, artikel 1']);
    });

    it('says nothing when the lookup has no answer', async () => {
      await openWith(async () => null);
      expect(inSheet('[data-testid="enrich-sheet-readers-section"]')).toHaveLength(0);
    });

    it('says nothing when a complete answer has no readers', async () => {
      await openWith(async () => ({ consumers: [], complete: true }));
      expect(inSheet('[data-testid="enrich-sheet-readers-section"]')).toHaveLength(0);
    });

    it('says that the list may miss readers when the answer is not complete', async () => {
      await openWith(async () => ({ consumers: [], complete: false }));
      const section = inSheet('[data-testid="enrich-sheet-readers-section"]')[0];
      expect(section?.querySelector('nldd-title[slot="header"]')?.getAttribute('supporting-text')).toContain('mogelijk niet volledig');
    });

    it('counts the readers it does not list', async () => {
      const many = Array.from({ length: 7 }, (_, n) => ({
        law_id: 'andere_wet', article: String(n + 1), target: 'premie', kind: 'source_output',
      }));
      await openWith(async () => ({ consumers: many, complete: true }));
      expect(rows()).toHaveLength(6);
      expect(rows()[5]).toBe('En 2 andere');
    });

    it('drops the answer of an earlier opening that arrives late', async () => {
      const answers: Array<(answer: typeof found | null) => void> = [];
      const w = await openWith(() => new Promise((resolve) => { answers.push(resolve); }));
      (w.vm as unknown as { show: () => void }).show();
      await flush(w);

      answers[1]!({ consumers: [], complete: true });
      await flush(w);
      answers[0]!(found);
      await flush(w);

      expect(inSheet('[data-testid="enrich-sheet-readers-section"]')).toHaveLength(0);
    });

    it('still asks for the enrichment when the lookup fails', async () => {
      const w = await openWith(() => Promise.reject(new Error('500')));
      expect(inSheet('[data-testid="enrich-sheet-readers-section"]')).toHaveLength(0);
      const request = vi.fn<Request>().mockResolvedValue(started);
      await w.setProps({ request });
      await submit(w);
      expect(request).toHaveBeenCalledWith(undefined, ['2']);
    });
  });

  it('stays busy when it is opened again while a request is under way', async () => {
    let finish: (outcome: typeof started) => void = () => {};
    const request = vi.fn<Request>().mockImplementation(
      () => new Promise((resolve) => { finish = resolve; }),
    );
    const w = await openSheet('3', request);
    await submit(w);

    (w.vm as unknown as { show: () => void }).show();
    await flush(w);
    await submit(w);
    finish(started);
    await flush(w);

    expect(request).toHaveBeenCalledTimes(1);
  });

  it('asks for the article it was opened for when the reader moves on behind it', async () => {
    const request = vi.fn<Request>().mockResolvedValue(started);
    const w = await openSheet('3', request);

    await w.setProps({ articleNumber: null });
    await flush(w);

    expect(field('article').getAttribute('label')).toBe('Artikel 3');
    await submit(w);
    expect(request).toHaveBeenCalledWith(undefined, ['3']);
    expect(w.emitted('requested')).toEqual([[{ article: '3' }]]);
  });
});

/*
 * The computing part of the layered comparison on /concepts/other-languages:
 * three runtimes each compute one decision four times, the act alone and once
 * more after each regulation, and the page says under each step what they
 * answer: one sentence where they agree, a sentence each where they do not.
 *
 * Nothing in this file knows what the regulations say. The files and the order
 * they are added in come from the page (~/comparison/layers, as JSON), and an
 * answer is whatever the runtime returned, an error included: the first step
 * is meant to fail, and the page shows the runtime's own words for it.
 */
import { message } from '~/comparison/runtimes';
import { KEYS, RUNNERS, type Key, type Run, type Step } from '~/comparison/layer-runners';

const NAMES: Record<Key, string> = { regelrecht: 'RegelRecht', catala: 'Catala', openfisca: 'OpenFisca' };
const euro = new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR' });

// ----------------------------------------------------------- the component

/** What a runtime answered in one run, in a few words. */
function said(step: Step): string {
  const z = step.zorgtoeslag;
  if ('error' in z) return 'refuses to compute';
  const period = (n: number | undefined) => (n === undefined ? 'no objection period' : `${n} weeks to object`);
  const v = step.verblijfsvergunning;
  if (v) return `${period(z.weeks)} for the allowance, ${'error' in v ? 'an error' : period(v.weeks)} for the residence permit`;
  const amount = z.amount === undefined ? 'no amount' : `${euro.format(z.amount)} a year`;
  return z.weeks === undefined ? amount : `${amount}, with ${z.weeks} weeks to object`;
}

const sentence = (text: string) => `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;

class LayerComparison extends HTMLElement {
  connectedCallback() {
    const json = this.querySelector('[data-layers]')?.textContent;
    const button = this.querySelector<HTMLElement>('[data-run]');
    if (!json || !button) return;
    const data = JSON.parse(json) as Run;
    this.querySelectorAll<HTMLElement>('[data-compute]').forEach((el) => (el.hidden = false));
    const status = this.querySelector<HTMLElement>('[data-status]');
    const set = (attr: string, n: number, text: string) => this.querySelector(`[${attr}="${n}"]`)?.setAttribute('text', text);

    /** One line per step: what the runtimes that answered say, as one sentence where they agree. */
    const show = (results: Partial<Record<Key, Step[] | string>>) => {
      const done = KEYS.filter((k) => Array.isArray(results[k]));
      const broken = KEYS.filter((k) => typeof results[k] === 'string');
      data.display.forEach((runs, n) => {
        if (!done.length) {
          set('data-verify', n, broken.length === KEYS.length ? 'None of the three runtimes loaded.' : 'Computing…');
          return;
        }
        const told = (k: Key) =>
          runs.map((r) => sentence(`${r.label ? `${r.label}: ` : ''}${said((results[k] as Step[])[r.index])}`)).join(' ');
        const same = done.every((k) => told(k) === told(done[0]));
        const who = done.map((k) => NAMES[k]).join(', ').replace(/, (?=[^,]*$)/, ' and ');
        const waiting = done.length + broken.length < KEYS.length ? ' The others are still loading.' : '';
        set(
          'data-verify',
          n,
          same
            ? `${who}${done.length > 1 ? ' agree' : ''}. ${told(done[0])}${waiting}`
            : `${done.map((k) => `${NAMES[k]}: ${told(k)}`).join(' ')}${waiting}`,
        );
        // A refusal in the runtime's own words, and a runtime that did not load.
        const errors = done.flatMap((k) =>
          runs.flatMap((r) => {
            const z = (results[k] as Step[])[r.index].zorgtoeslag;
            return 'error' in z ? [`${NAMES[k]}: “${z.error}”`] : [];
          }),
        );
        const lost = broken.map((k) => `${NAMES[k]} did not load: ${results[k] as string}`);
        const detail = [...(errors.length ? [`In their own words. ${errors.join(' ')}`] : []), ...lost].join(' ');
        set('data-detail', n, detail || 'Computed just now, in this browser, by each language’s own runtime.');
      });
    };

    let running = false;
    button.addEventListener('click', async () => {
      if (running) return;
      running = true;
      button.setAttribute('loading', '');
      status?.setAttribute('text', 'Loading the runtimes and computing…');
      const results: Partial<Record<Key, Step[] | string>> = {};
      show(results);
      await Promise.all(
        KEYS.map(async (key) => {
          try {
            results[key] = await RUNNERS[key](data);
          } catch (err) {
            results[key] = message(err);
          }
          show(results);
        }),
      );
      const failed = KEYS.filter((k) => typeof results[k] === 'string');
      status?.setAttribute(
        'text',
        failed.length
          ? `${failed.map((k) => NAMES[k]).join(' and ')} did not load. What the others answered is under each step.`
          : 'Done. What the three runtimes answered is under each step.',
      );
      button.removeAttribute('loading');
      running = false;
    });
  }
}

customElements.define('rr-layer-comparison', LayerComparison);

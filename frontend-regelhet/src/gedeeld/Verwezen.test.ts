// The name of an article as a link to where an editor shows it, on the
// screens of the back office, where the UI spec says so (`law_links`): the
// article a record rests on, the decision an application asks for, what
// filled an open term, and where a row of a table comes from. A link opens
// in a new window. Without a link for the regelwerk, and on the side of the
// applicant unless the UI spec names it, the name stays text, as before.
import { mount } from '@vue/test-utils';
import type { VueWrapper } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';
import Gegevens from './Gegevens.vue';
import { artikelNaam } from './keten';
import TabelUitKroniek from './TabelUitKroniek.vue';
import type { Waarom } from './types';
import WaaromLijst from './WaaromLijst.vue';
import { zetWetlinks } from './wetlinks';

const EDITOR = 'https://editor.example/wetten/{law}/{article}';

afterEach(() => zetWetlinks([], 'backoffice'));

/** Every link on the screen: its text, address, window and rel. */
const links = (w: VueWrapper) =>
  w.findAll('a').map((a) => ({ tekst: a.text(), href: a.attributes('href'), target: a.attributes('target'), rel: a.attributes('rel') }));

function gegevens() {
  return mount(Gegevens, {
    props: {
      waarden: { gevraagd: 'wet_x#5h', naam: 'A. de Vries' },
      teksten: { gevraagd: { label: 'Gevraagd besluit', names_article: true } },
      label: 'Gegevens',
      bij: [{ naam: 'grondslag', label: 'Op grond van', waarde: artikelNaam('wet_x#4:13') }],
      herkomst: { naam: `Volgt uit ${artikelNaam('wet_y#2')}.` },
    },
  });
}

describe('a link to an article', () => {
  it('names the article a record rests on and the decision it asks for as a link, in a new window', () => {
    zetWetlinks([{ law: 'wet_x', url: EDITOR }], 'backoffice');
    expect(links(gegevens())).toEqual([
      { tekst: 'Wet x artikel 4:13', href: 'https://editor.example/wetten/wet_x/4:13', target: '_blank', rel: 'noopener' },
      { tekst: 'Wet x artikel 5h', href: 'https://editor.example/wetten/wet_x/5h', target: '_blank', rel: 'noopener' },
    ]);
  });

  it('links where a value came from, inside its popover', () => {
    zetWetlinks([{ law: 'wet_y', url: EDITOR }], 'backoffice');
    const w = gegevens();
    const [link] = w.findAll('nldd-popover a');
    expect(link!.attributes('href')).toBe('https://editor.example/wetten/wet_y/2');
    expect(link!.element.closest('p')!.textContent).toBe('Volgt uit Wet y artikel 2.');
  });

  it('leaves every name text without a link for its regelwerk, or on the side of the applicant', () => {
    const zonder = gegevens();
    expect(links(zonder)).toEqual([]);
    expect(zonder.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toContain('Wet x artikel 4:13');
    zetWetlinks([{ law: 'wet_x', url: EDITOR }], 'burger');
    expect(links(gegevens())).toEqual([]);
    zetWetlinks([{ law: 'wet_x', url: EDITOR, surfaces: ['burger'] }], 'burger');
    expect(links(gegevens()).map((l) => l.tekst)).toEqual(['Wet x artikel 4:13', 'Wet x artikel 5h']);
  });

  it('names what filled an open term as a link in its line, between the words around it', () => {
    zetWetlinks([{ law: 'wet_x', url: EDITOR }], 'backoffice');
    const waarom: Waarom = {
      ingevuld: [{ law_id: 'wet_x', article: '3', term: 'inkomen', filled_by: { regulation: { law_id: 'wet_x', article: '7' } } }],
      antwoorden: [],
      bevindingen: [],
    };
    const w = mount(WaaromLijst, { props: { waarom, celNaam: (c: string) => c, beslisser: 'gemeente' } });
    const cel = w.find('nldd-text-cell');
    expect(cel.attributes('supporting-text')).toBeUndefined();
    const regel = cel.find('[slot="supporting-text"]');
    expect(regel.text()).toBe('Wet x artikel 3 · ingevuld door Wet x artikel 7');
    expect(regel.findAll('a').map((a) => a.attributes('href'))).toEqual([
      'https://editor.example/wetten/wet_x/3',
      'https://editor.example/wetten/wet_x/7',
    ]);
  });

  it('links what a row of a table comes from to the article of that fact', () => {
    zetWetlinks([{ law: 'telling', url: EDITOR }], 'backoffice');
    const w = mount(TabelUitKroniek, {
      props: {
        tabel: { naam: 'T1', kolommen: [{ name: 'wijk', label: 'Wijk' }] },
        rijen: [{ waarden: { wijk: 'Noord' }, herkomst: [{ cel: 'bureau', wat: 'telling#3#telling_ontvangen', stuk: 't2', op: '2026-02-02' }] }],
      },
    });
    expect(links(w)).toEqual([
      { tekst: 'Telling ontvangen', href: 'https://editor.example/wetten/telling/3', target: '_blank', rel: 'noopener' },
    ]);
  });
});

// A web address is a link only in a text of the case itself (the help of the
// UI spec, a record of the corpus or of an employee). What an applicant typed
// stays text: a link in it would reach the employee as if the case put it
// there (review of #87).
describe('a web address', () => {
  const PHISHING = 'https://inloggen.voorbeeld-phishing.example/bevestig';

  it('in what a fictitious applicant typed is never a link on the back office', () => {
    const w = mount(Gegevens, {
      props: {
        waarden: { naam_aanvrager: 'Vereniging Voorbeeld', toelichting: `Zie ${PHISHING} voor onze gegevens.` },
        label: 'Gegevens',
      },
    });
    expect(w.findAll('a')).toHaveLength(0);
    expect(w.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toContain(`Zie ${PHISHING} voor onze gegevens.`);
  });

  it('in a row of a table is text, also in a fact a policy recorded from the application, unless the UI spec marks the column', () => {
    // A request fact that takes its fields from the application (`bij_aanvraag`): a fact, but its words are the applicant's.
    const rij = { waarden: { bron: `bron: ${PHISHING}` }, herkomst: [{ cel: 'gemeente', wat: 'wet_x#9#verzoek_gedaan', stuk: 's1', op: '2026-02-02' }] };
    const zonder = mount(TabelUitKroniek, { props: { tabel: { naam: 'T1', kolommen: [{ name: 'bron', label: 'Bron' }] }, rijen: [rij] } });
    expect(zonder.findAll('a')).toHaveLength(0);
    expect(zonder.findAll('nldd-text-cell').map((c) => c.attributes('text'))).toContain(`bron: ${PHISHING}`);
    const gemarkeerd = mount(TabelUitKroniek, { props: { tabel: { naam: 'T1', kolommen: [{ name: 'bron', label: 'Bron', link: true }] }, rijen: [rij] } });
    expect(gemarkeerd.findAll('a').map((a) => a.attributes('href'))).toContain(PHISHING);
  });

  it('in the help of a table from the UI spec is a link', () => {
    const w = mount(TabelUitKroniek, {
      props: { tabel: { naam: 'T1', help: `Te controleren op ${PHISHING}.`, kolommen: [{ name: 'wijk', label: 'Wijk' }] }, rijen: [] },
    });
    expect(w.findAll('a').map((a) => a.attributes('href'))).toEqual([PHISHING]);
  });
});

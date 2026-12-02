import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import {
  STANDAARDSOORT,
  berichtsoortVoor,
  bevries,
  heeftBrief,
  isVerzending,
  lijstvelden,
  maakBericht,
  rechtsmiddelenVan,
  sha256,
  verzendingenVan,
  verzendvelden,
  verzondenBericht,
} from './bericht';
import Bericht from './Bericht.vue';
import type { Berichtenspec, Berichtsoort, Gram, Stand, Vormen, Waarom } from './types';

// A fictitious allowance of a fictitious municipality: two parts that add up
// to the amount granted. Neutral on purpose; the template is generic.
const aanvraag: Gram = {
  id: 'a1',
  kind: 'AANVRAAG',
  basis: 'voorbeeldwet#3',
  fields: { naam_aanvrager: 'Anna Voorbeeld', adres_aanvrager: 'Voorbeeldlaan 2, Wilgendaal', jaar: 2027, kanaal: 'portaal' },
  recorded_on: '2026-10-13',
  recording_actor: 'gemeente',
};

const besluit = (outputs: Record<string, unknown>, kind = 'BESCHIKKING'): Gram => ({
  id: 'b2c3d4e5-0000-4000-8000-000000000000',
  kind,
  basis: 'voorbeeldwet#4',
  refers_to: 'a1',
  outputs,
  fields: {},
  recorded_on: '2026-10-20',
  recording_actor: 'gemeente',
});

/** The chain of the decision, with the outcomes the specification reads. */
const keten = (a: number, b: number): Waarom => ({
  ingevuld: [],
  antwoorden: [],
  bevindingen: [],
  keten: [
    {
      soort: 'artikel',
      wet: 'voorbeeldwet',
      artikel: '4',
      stappen: [
        { soort: 'uitkomst', naam: 'deel_wonen', waarde: a },
        { soort: 'uitkomst', naam: 'deel_reizen', waarde: b },
        { soort: 'uitkomst', naam: 'totaal', waarde: a + b },
        { soort: 'hook', wet: 'algemene_wet_bestuursrecht', artikel: '3:46' },
      ],
    },
  ],
} as unknown as Waarom);

const vormen = {
  indieningen: {
    'voorbeeldwet#3': { soort: 'AANVRAAG', basis: 'voorbeeldwet#3', velden: [], besluit: 'voorbeeldwet#4', cel: 'gemeente' },
    'algemene_wet_bestuursrecht#7:1': {
      soort: 'BEZWAAR',
      basis: 'algemene_wet_bestuursrecht#7:1',
      velden: [],
      besluit: 'algemene_wet_bestuursrecht#7:11',
      cel: 'gemeente',
      termijn: 'termijn_einddatum',
    },
  },
  besluiten: {},
  eigen: { cel: 'gemeente', cel_naam: 'gemeente Wilgendaal', handelingen: [] },
  andere_cellen: [],
  teksten: {},
} as unknown as Vormen;

const soort: Berichtsoort = {
  id: 'beschikking',
  patroon: 'beschikking',
  vastlegging: { rol: 'besluit', artikel: 'voorbeeldwet#4', rechtskarakter: 'BESCHIKKING', uitkomst: 'toegekend' },
  sjabloon: 'besluit',
  sleutels: {
    toekenning: { uitkomst: 'toegekend', is: true },
    afwijzing: { uitkomst: 'toegekend', is: false },
    bedrag: { uitkomst: 'bedrag', vorm: 'bedrag' },
    jaar: { veld: 'jaar', vorm: 'tekst' },
    aanvraagdag: { record: 'recorded_on', vorm: 'datum' },
    wonen: { keten: 'deel_wonen', vorm: 'bedrag' },
    reizen: { keten: 'deel_reizen', vorm: 'bedrag' },
    totaal: { keten: 'totaal', vorm: 'bedrag' },
    bezwaarzin: { zin: 'bezwaarzin' },
    bezwaardag: { uitkomst: 'termijn_einddatum', vorm: 'datum' },
    kanaal: { veld: 'kanaal' },
    // A value that is also a condition: the paragraph stands when it has one.
    toelichting: { veld: 'toelichting', vorm: 'tekst' },
  },
  delen: [
    { id: 'kop', plek: 'kop', bron: { regels: ['naam_aanvrager', 'adres_aanvrager'] } },
    { id: 'inleiding', plek: 'inleiding', bron: { tekst: [''] } },
    { id: 'dictum', plek: 'dictum', vereist_door: 'Awb 1:3', bron: { tekst: ['Besluit'] }, nldd: 'nldd-box' },
    { id: 'grondslag', plek: 'grondslag', vereist_door: 'Awb 3:47', bron: { wet: 'grondslag' } },
    { id: 'motivering', plek: 'motivering', vereist_door: 'Awb 3:46', bron: { tekst: ['Motivering'], wet: 'keten' } },
    { id: 'specificatie', plek: 'specificatie', als: 'toekenning', bron: { tabel: { rijen: ['wonen', 'reizen'], totaal: 'totaal' } }, nldd: 'nldd-table' },
    { id: 'ondertekening', plek: 'ondertekening', vereist_door: 'Awb 10:10', bron: { wet: 'ondertekening' } },
    { id: 'rechtsmiddelen', plek: 'rechtsmiddelen', vereist_door: 'Awb 3:45', bron: { tekst: ['Bezwaar'], wet: 'rechtsmiddelen' }, nldd: 'nldd-box' },
  ],
  invarianten: [
    { soort: 'bedrag_is_totaal', bedrag: 'bedrag', specificatie: 'specificatie' },
    {
      soort: 'oordeel_past',
      oordelen: {
        toekenning: { sleutel: 'bedrag', groter_dan: 0 },
        afwijzing: { een_van: [{ sleutel: 'bedrag', gelijk: 0 }, { sleutel: 'bedrag', niet_gevuld: true }] },
      },
    },
  ],
  kanaal: { sleutel: 'kanaal', waarden: { portaal: 'portaal', papier: 'papier' } },
  status: { bekendgemaakt: { uitkomst: 'bekendgemaakt', is: true } },
};

const spec: Berichtenspec = {
  berichtsoorten: [soort],
  tekstlaag: {
    afzender: { organisatie: 'Het college van Wilgendaal', in_mandaat: true, namens: 'namens deze,', rollen: { beslisser: 'de teamleider' } },
    zinnen: { bezwaarzin: ', uiterlijk op {bezwaardag}' },
    sjablonen: [
      {
        id: 'besluit',
        betreft_bij: { toekenning: 'Toelage {jaar} toegekend', afwijzing: 'Uw aanvraag voor {jaar}' },
        aanhef: 'Geachte mevrouw Voorbeeld,',
        ondertekenaar: 'beslisser',
        slot: 'Met vriendelijke groet,',
        alineas: [
          { tekst: 'U vroeg op {aanvraagdag} een toelage aan.' },
          { kop: 'Besluit', als: 'toekenning', tekst: 'Wij beoordelen uw aanvraag positief en kennen u {bedrag} toe.' },
          { kop: 'Besluit', als: 'afwijzing', tekst: 'Wij wijzen uw aanvraag af.' },
          { kop: 'Motivering', tekst: 'U voldoet aan de voorwaarden.' },
          { kop: 'Motivering', als: 'toelichting', tekst: '{toelichting}' },
          { kop: 'Bezwaar', tekst: 'U kunt bezwaar maken binnen zes weken{bezwaarzin}.' },
        ],
      },
    ],
  },
};

/** Text with ordinary spaces: an amount is written with a no-break space after the euro sign. */
const t = (s: string | undefined) => s?.replace(/\u00a0/g, ' ');

const namen = (cel: string) => (cel === 'rechtbank' ? 'Rechtbank Wilgendaal' : 'gemeente Wilgendaal');
const maak = (g: Gram, w: Waarom, extra: Partial<Parameters<typeof maakBericht>[1]> = {}) =>
  maakBericht(soort, { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, g], waarom: w, afzender: 'gemeente', celNaam: namen, ...extra }, spec);

describe('a record as a message', () => {
  it('fills every part from the record and the text layer, and every invariant holds', () => {
    const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01', bekendgemaakt: true });
    const b = maak(g, keten(20000, 12272));
    expect(b.schendingen).toEqual([]);
    expect(b.onderwerp).toBe('Toelage 2027 toegekend');
    expect(b.geadresseerde).toEqual(['Anna Voorbeeld', 'Voorbeeldlaan 2, Wilgendaal']);
    const deel = (id: string) => b.onderdelen.find((o) => o.id === id);
    expect(t(deel('dictum')?.alineas[0]?.tekst)).toBe('Wij beoordelen uw aanvraag positief en kennen u € 322,72 toe.');
    expect(deel('grondslag')?.opsomming.length).toBe(1);
    expect(t(deel('specificatie')?.tabel?.totaal?.waarde)).toBe('€ 322,72');
    expect(deel('rechtsmiddelen')?.alineas[0]?.tekst).toBe('U kunt bezwaar maken binnen zes weken, uiterlijk op 1 december 2026.');
    expect(deel('ondertekening')?.alineas.map((a) => a.tekst)).toEqual(['Het college van Wilgendaal', 'namens deze,', 'de teamleider']);
    expect(b.status).toBe('bekendgemaakt');
    expect(deel('motivering')?.alineas.map((a) => a.tekst)).toEqual(['U voldoet aan de voorwaarden.']);
    const met = maak({ ...g, fields: { toelichting: 'Uw kosten zijn aangetoond.' } }, keten(20000, 12272));
    expect(met.onderdelen.find((o) => o.id === 'motivering')?.alineas.map((a) => a.tekst)).toEqual([
      'U voldoet aan de voorwaarden.',
      'Uw kosten zijn aangetoond.',
    ]);
    expect(b.kanaal?.grond).toEqual(['Awb 2:8', 'Awb 2:10']);
    // The parts stand in the order of the places, whatever order the spec lists them in.
    expect(b.onderdelen.map((o) => o.plek)).toEqual(['inleiding', 'dictum', 'grondslag', 'motivering', 'specificatie', 'ondertekening', 'rechtsmiddelen']);
  });

  it('catches an amount in the decision that is not the total of its specification', () => {
    // The fault this guards against: "positief beoordeeld", € 0,00 in the decision, € 322,72 in the specification.
    const g = besluit({ toegekend: true, bedrag: 0, termijn_einddatum: '2026-12-01' });
    const b = maak(g, keten(20000, 12272));
    expect(b.schendingen.map((s) => s.soort).sort()).toEqual(['bedrag_is_totaal', 'oordeel_past']);
    expect(t(b.schendingen.find((s) => s.soort === 'bedrag_is_totaal')?.tekst)).toBe(
      'Het bedrag in het besluit (€ 0,00) is niet het totaal van de specificatie (€ 322,72).',
    );
    expect(b.status).toBe('vastgesteld');
  });

  it('holds for a refusal without a specification, and catches a refusal with an amount', () => {
    const af = maak(besluit({ toegekend: false, bedrag: 0 }), keten(0, 0));
    expect(af.schendingen).toEqual([]);
    expect(af.onderdelen.find((o) => o.id === 'specificatie')).toBeUndefined();
    expect(af.onderdelen.find((o) => o.id === 'dictum')?.alineas[0]?.tekst).toBe('Wij wijzen uw aanvraag af.');
    const fout = maak(besluit({ toegekend: false, bedrag: 32272 }), keten(20000, 12272));
    expect(fout.schendingen.map((s) => s.tekst)).toContain("Het oordeel 'afwijzing' past niet bij de uitkomst van het stuk.");
  });

  it('catches a specification whose rows do not add up to its total', () => {
    const w = keten(20000, 12272);
    (w.keten![0]!.stappen![2] as { waarde: number }).waarde = 30000;
    const b = maak(besluit({ toegekend: true, bedrag: 30000 }), w);
    expect(b.schendingen.map((s) => t(s.tekst))).toContain('Het totaal van de specificatie (€ 300,00) is niet de som van haar regels (€ 322,72).');
  });

  it('shows a required part that is empty as missing, and a key without a value as a gap', () => {
    const zonder = { ...soort, delen: soort.delen.map((d) => (d.id === 'motivering' ? { ...d, bron: {} } : d)) };
    const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01' });
    const b = maakBericht(zonder, { gram: g, rol: 'besluit', vormen, grammen: [g], waarom: keten(20000, 12272), afzender: 'gemeente' }, spec);
    expect(b.onderdelen.find((o) => o.id === 'motivering')?.ontbreekt).toBe(true);
    // Without the application, the day and the year are not there: a gap, not an empty word.
    expect(b.onderdelen.find((o) => o.id === 'inleiding')?.alineas[0]?.tekst).toBe('U vroeg op 20 oktober 2026 een toelage aan.');
    expect(b.onderwerp).toBe('Toelage [jaar ontbreekt] toegekend');
    expect(b.schendingen.map((s) => s.soort)).toEqual(expect.arrayContaining(['ontbreekt', 'sleutel_zonder_waarde']));
  });

  it('shows a key the spec gives no source as a violation, and a wrong legal character', () => {
    const half = { ...soort, sleutels: { ...soort.sleutels, jaar: undefined } } as unknown as Berichtsoort;
    const b = maakBericht(half, { gram: besluit({ toegekend: true, bedrag: 32272 }, 'EXECUTOGRAM'), rol: 'besluit', vormen, grammen: [aanvraag], waarom: keten(20000, 12272), afzender: 'gemeente' }, spec);
    expect(b.onderwerp).toBe('Toelage [jaar: geen bron] toegekend');
    expect(b.schendingen.map((s) => s.soort)).toEqual(expect.arrayContaining(['sleutel_zonder_bron', 'rechtskarakter']));
  });

  it('finds the kind of message by role, article and fact, and gives a decision without one the Awb parts', () => {
    const g = besluit({ toegekend: true });
    expect(berichtsoortVoor(g, 'besluit', spec)?.id).toBe('beschikking');
    expect(berichtsoortVoor(aanvraag, 'indiening', spec)).toBeUndefined();
    expect(berichtsoortVoor({ ...g, basis: 'anderewet#1' }, 'besluit', spec)).toBe(STANDAARDSOORT);
    // Two kinds on one article: the condition of the binding picks.
    const buiten = { ...soort, id: 'buiten_behandeling', vastlegging: { ...soort.vastlegging, als: { uitkomst: 'buiten', is: true } } };
    const twee = { ...spec, berichtsoorten: [buiten, soort] };
    expect(berichtsoortVoor(besluit({ buiten: true }), 'besluit', twee)?.id).toBe('buiten_behandeling');
    expect(berichtsoortVoor(besluit({ buiten: false }), 'besluit', twee)?.id).toBe('beschikking');
    const b = maakBericht(STANDAARDSOORT, { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, g], waarom: keten(1, 1), afzender: 'gemeente Wilgendaal', celNaam: namen });
    expect(b.onderwerp).toBe('Besluit op uw aanvraag van 13 oktober 2026');
    expect(b.onderdelen.find((o) => o.plek === 'rechtsmiddelen')?.alineas[0]?.tekst).toBe('U kunt bezwaar indienen bij gemeente Wilgendaal.');
    expect(rechtsmiddelenVan({ ...g, outputs: { termijn_einddatum: '2026-12-01' } }, vormen, namen).termijn).toEqual({ einde: '2026-12-01' });
  });

  it('shows a paragraph under another heading when a condition holds, and its points lettered or numbered', () => {
    /** The spec with the paragraph 'Motivering' changed, and the kind of message with `extra`. */
    const met = (alinea: Record<string, unknown>, extra: Partial<Berichtsoort> = {}) => {
      const s: Berichtsoort = { ...soort, ...extra };
      const sjabloon = spec.tekstlaag!.sjablonen![0]!;
      const alineas = sjabloon.alineas!.map((a) => (a.kop === 'Motivering' && !a.als ? { ...a, ...alinea } : a));
      const eigen: Berichtenspec = { berichtsoorten: [s], tekstlaag: { ...spec.tekstlaag, sjablonen: [{ ...sjabloon, alineas }] } };
      return (g: Gram) => ({ s, eigen, b: maakBericht(s, { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente', celNaam: namen }, eigen) });
    };
    const toe = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01' });
    const af = besluit({ toegekend: false, bedrag: 0 });
    const motivering = (b: ReturnType<typeof maakBericht>) => b.onderdelen.find((o) => o.id === 'motivering')!;
    // In the text layer: `kop_bij` per condition. The part still takes the paragraph by its own heading.
    const bij = met({ kop_bij: { afwijzing: 'Waarom wij afwijzen' }, punten: ['voorwaarde een', 'voorwaarde twee voor {jaar}'], punten_als: 'letters' });
    expect(motivering(bij(toe).b).titel).toBe('Motivering');
    expect(motivering(bij(af).b).titel).toBe('Waarom wij afwijzen');
    expect(motivering(bij(af).b).alineas[0]).toEqual({
      kop: 'Waarom wij afwijzen',
      tekst: 'U voldoet aan de voorwaarden.',
      punten: ['voorwaarde een', 'voorwaarde twee voor 2027'],
      punten_als: 'letters',
    });
    expect(bij(af).b.schendingen).toEqual([]);
    // In the spec: the field of the paragraph that holds the heading under a condition, and the marking per part.
    const uit = met(
      { kop_kort: 'Kort gezegd', punten: ['een', 'twee'] },
      { kop_uit: { afwijzing: 'kop_kort' }, delen: soort.delen.map((d) => (d.id === 'motivering' ? { ...d, punten_als: 'cijfers' as const } : d)) },
    );
    expect(motivering(uit(toe).b).alineas[0]!.kop).toBe('Motivering');
    expect(motivering(uit(af).b).alineas[0]).toMatchObject({ kop: 'Kort gezegd', punten_als: 'cijfers' });
    // Without either, a paragraph shows its own heading and bullets, as before.
    expect(motivering(maak(af, keten(0, 0))).alineas[0]).toEqual({ kop: 'Motivering', tekst: 'U voldoet aan de voorwaarden.', punten: [] });
    // Shown: an ordered list with letters, or one with numbers; bullets otherwise.
    const toon = (x: ReturnType<ReturnType<typeof met>>, g: Gram) =>
      mount(Bericht, { props: { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente', spec: x.eigen } });
    expect(toon(bij(toe), toe).find('ol.punten-letters').findAll('li').map((l) => l.text())).toEqual(['voorwaarde een', 'voorwaarde twee voor 2027']);
    expect(toon(uit(toe), toe).find('ol.punten-cijfers').findAll('li')).toHaveLength(2);
    const bol = met({ punten: ['een', 'twee'] });
    const m = toon(bol(toe), toe);
    expect(m.find('ol').exists()).toBe(false);
    expect(m.find('ul').findAll('li')).toHaveLength(2);
    // A condition of a heading the spec gives no source is a violation, not a silent no.
    const zonder = met({ kop_bij: { soms: 'Soms' } });
    expect(zonder(toe).b.schendingen.map((s) => s.soort)).toEqual(['sleutel_zonder_bron']);
  });

  it('orders its places as the kind of message says, with a closing line under the signature', () => {
    const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01', klaargezet_op: '2026-10-21' });
    const sjabloon = spec.tekstlaag!.sjablonen![0]!;
    const laag = { ...spec.tekstlaag, sjablonen: [{ ...sjabloon, alineas: [...sjabloon.alineas!, { kop: 'Stand', tekst: 'Vastgesteld op {aanvraagdag} · klaargezet op {klaardag}' }] }] };
    const met = (extra: Partial<Berichtsoort>) => {
      const s: Berichtsoort = {
        ...soort,
        sleutels: { ...soort.sleutels, klaardag: { uitkomst: 'klaargezet_op', vorm: 'datum' } },
        // Named out of order on purpose: the place gives the order, not the list.
        delen: [{ id: 'stand', plek: 'slotregel', bron: { tekst: ['Stand'] } }, ...soort.delen],
        ...extra,
      };
      const eigen: Berichtenspec = { berichtsoorten: [s], tekstlaag: laag };
      const bronnen = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente', celNaam: namen };
      return { b: maakBericht(s, bronnen, eigen), m: () => mount(Bericht, { props: { ...bronnen, spec: eigen } }) };
    };
    // The order of a message: the remedy after the signature, the closing line after both.
    const gewoon = met({});
    expect(gewoon.b.schendingen).toEqual([]);
    expect(gewoon.b.onderdelen.map((o) => o.plek)).toEqual(['inleiding', 'dictum', 'grondslag', 'motivering', 'specificatie', 'ondertekening', 'rechtsmiddelen', 'slotregel']);
    // An order of its own: the remedy before the signature, the closing line last.
    const eigen = met({ volgorde: ['kop', 'inleiding', 'dictum', 'grondslag', 'motivering', 'specificatie', 'rechtsmiddelen', 'ondertekening', 'slotregel'] });
    expect(eigen.b.schendingen).toEqual([]);
    expect(eigen.b.onderdelen.map((o) => o.plek)).toEqual(['inleiding', 'dictum', 'grondslag', 'motivering', 'specificatie', 'rechtsmiddelen', 'ondertekening', 'slotregel']);
    const stand = eigen.b.onderdelen.at(-1)!;
    expect(stand).toMatchObject({ titel: '', nldd: 'nldd-text', alineas: [{ tekst: 'Vastgesteld op 20 oktober 2026 · klaargezet op 21 oktober 2026' }] });
    // Shown: the closing line as text without a heading, after the signature.
    const m = eigen.m();
    expect(m.find('.brief-slotregel').text()).toBe('Vastgesteld op 20 oktober 2026 · klaargezet op 21 oktober 2026');
    const tekst = m.text();
    expect(tekst.indexOf('U kunt bezwaar maken')).toBeLessThan(tekst.indexOf('Met vriendelijke groet,'));
    expect(tekst.indexOf('Met vriendelijke groet,')).toBeLessThan(tekst.indexOf('Vastgesteld op'));
    const m2 = gewoon.m().text();
    expect(m2.indexOf('Met vriendelijke groet,')).toBeLessThan(m2.indexOf('U kunt bezwaar maken'));
    // An order that leaves a place out loses no part: the place keeps its turn after those named.
    const half = met({ volgorde: ['rechtsmiddelen', 'ondertekening'] });
    expect(half.b.onderdelen.map((o) => o.plek)).toEqual(['rechtsmiddelen', 'ondertekening', 'inleiding', 'dictum', 'grondslag', 'motivering', 'specificatie', 'slotregel']);
    // A key of the closing line without a value is a visible gap, as in any paragraph.
    const leeg = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01' });
    const s: Berichtsoort = { ...soort, sleutels: { ...soort.sleutels, klaardag: { uitkomst: 'klaargezet_op', vorm: 'datum' } }, delen: [...soort.delen, { id: 'stand', plek: 'slotregel', bron: { tekst: ['Stand'] } }] };
    const zonder = maakBericht(s, { gram: leeg, rol: 'besluit', vormen, grammen: [aanvraag, leeg], waarom: keten(20000, 12272), afzender: 'gemeente' }, { berichtsoorten: [s], tekstlaag: laag });
    expect(zonder.onderdelen.at(-1)!.alineas[0]!.tekst).toBe('Vastgesteld op 20 oktober 2026 · klaargezet op [klaardag ontbreekt]');
    expect(zonder.schendingen.map((x) => x.soort)).toEqual(['sleutel_zonder_waarde']);
  });

  it('reads a field of a fact the same cell recorded about the same submission, and of no other record', () => {
    const FEIT = 'voorbeeldwet#9#aanvulling_gevraagd';
    const feit = (id: string, extra: Partial<Gram> = {}, velden: Record<string, unknown> = {}): Gram => ({
      id,
      kind: 'EXECUTOGRAM',
      basis: 'voorbeeldwet#9',
      fact: 'aanvulling_gevraagd',
      fields: { aanvraag: 'a1', gevraagd: `gevraagd in ${id}`, ...velden },
      recorded_on: '2026-10-15',
      recording_actor: 'gemeente',
      ...extra,
    });
    const s: Berichtsoort = {
      ...soort,
      sleutels: { ...soort.sleutels, toelichting: { feit: FEIT, veld: 'gevraagd', vorm: 'tekst' }, gevraagd: { feit: FEIT, veld: 'gevraagd', gevuld: true } },
    };
    const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01' });
    const lees = (...andere: Gram[]) => {
      const b = maakBericht(s, { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, ...andere, g], waarom: keten(20000, 12272), afzender: 'gemeente', celNaam: namen }, { ...spec, berichtsoorten: [s] });
      expect(b.schendingen).toEqual([]);
      // The paragraph 'Motivering' under `als: toelichting` is the text of the key, when it has a value.
      return b.onderdelen.find((o) => o.id === 'motivering')!.alineas.map((a) => a.tekst)[1];
    };
    // The fact about the application the decision answers.
    expect(lees(feit('f1'))).toBe('gevraagd in f1');
    // Of two, the last one; one recorded after the decision does not count.
    expect(lees(feit('f1'), feit('f2', { recorded_on: '2026-10-18' }))).toBe('gevraagd in f2');
    expect(lees(feit('f2', { recorded_on: '2026-10-18' }), feit('f1'))).toBe('gevraagd in f2');
    expect(lees(feit('f1'), feit('f3', { recorded_on: '2026-10-21' }))).toBe('gevraagd in f1');
    // Not a record of another cell, of another fact, or about another submission; nor one that links to nothing.
    expect(lees(feit('f1', { recording_actor: 'rechtbank' }))).toBeUndefined();
    expect(lees(feit('f1', { fact: 'iets_anders' }))).toBeUndefined();
    const ander: Gram = { ...aanvraag, id: 'a2' };
    expect(lees(ander, feit('f1', {}, { aanvraag: 'a2' }))).toBeUndefined();
    expect(lees(feit('f1', {}, { aanvraag: undefined }))).toBeUndefined();
    // A fact about the decision itself is about the same submission too.
    expect(lees(feit('f1', { refers_to: g.id, recorded_on: '2026-10-20' }, { aanvraag: undefined }))).toBe('gevraagd in f1');
    // With a test it is a condition; in a text without a value it is a visible gap.
    const b = maakBericht(
      { ...s, sleutels: { ...s.sleutels, jaar: { feit: FEIT, veld: 'gevraagd' } } },
      { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente' },
      spec,
    );
    expect(b.onderwerp).toBe('Toelage [jaar ontbreekt] toegekend');
    expect(b.schendingen.map((x) => x.soort)).toEqual(['sleutel_zonder_waarde']);
  });

  it('shows the employee the concept with its violations, and the citizen a notice', () => {
    const g = besluit({ toegekend: true, bedrag: 0 });
    const props = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente', spec };
    const m = mount(Bericht, { props: { ...props, concept: true, weergave: 'medewerker' as const } });
    const banners = m.findAll('nldd-banner').map((x) => x.attributes('text'));
    expect(banners).toEqual(['Concept: nog niet vastgesteld', '2 invarianten geschonden']);
    expect(m.find('nldd-tag').attributes('text')).toBe('Concept');
    expect(m.find('nldd-table').exists()).toBe(true);
    const burger = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(burger.findAll('nldd-banner').map((x) => x.attributes('text'))).toEqual(['Dit bericht is niet in orde']);
    expect(burger.find('.brief-lint-tekst').text()).toBe('Het college van Wilgendaal');
    expect(m.find('.brief-stempel').text()).toBe('Concept');
  });
});

describe('a message as a letter, with an annex', () => {
  /** The rows of a calculation per item, as a model gives them: grouped by kind, the amount per row. */
  const regels = [
    { soort: 'Wonen', post: 'huur', plaats: 'Wilgendaal', aantal: 3, deel: 1, per_eenheid: 65800, bedrag: 197400 },
    { soort: 'Wonen', post: 'energie', plaats: 'Voorbeeldstad', aantal: 1, deel: 1, per_eenheid: 113700, bedrag: 113700 },
    { soort: 'Wonen en reizen', post: 'vervoer', plaats: 'Elders', aantal: 2, deel: 2, per_eenheid: 85600, bedrag: 85600 },
  ];
  const metBijlage: Berichtsoort = {
    ...soort,
    sleutels: { ...soort.sleutels, regels: { uitkomst: 'regels' }, modeltotaal: { uitkomst: 'modeltotaal', vorm: 'bedrag' } },
    delen: [
      ...soort.delen.filter((d) => d.id !== 'specificatie'),
      {
        id: 'berekening',
        plek: 'bijlage',
        als: 'toekenning',
        bron: {
          bijlage: {
            labels: 'per_post',
            rijen: 'regels',
            groep: 'soort',
            bedrag: 'bedrag',
            bedragen: ['per_eenheid', 'bedrag'],
            kolommen: [
              { kop: 'kop_post', tekst: 'cel_post' },
              { kop: 'kop_aantal', tekst: 'cel_aantal', onder: 'cel_deel', onder_als: { veld: 'deel', groter_dan: 1 } },
              { kop: 'kop_bedrag', tekst: 'cel_bedrag' },
            ],
            totaal: 'modeltotaal',
          },
        },
      },
    ],
    invarianten: [{ soort: 'bedrag_is_totaal', bedrag: 'bedrag', specificatie: 'berekening' }],
  };
  const laag = {
    ...spec.tekstlaag!,
    briefhoofd: { lint: 'Gemeente Wilgendaal', retouradres: 'Retouradres Postbus 1, 9999 ZZ Wilgendaal', voettekst: ['Gemeente Wilgendaal', 'Postbus 1'] },
    bijlagen: {
      per_post: {
        titel: 'Berekening per post',
        groep: '{soort}',
        kop_post: 'Post',
        cel_post: '{post} {plaats}',
        kop_aantal: 'Aantal',
        cel_aantal: '{aantal}',
        cel_deel: 'gedeeld door {deel}',
        kop_bedrag: 'Bedrag',
        cel_bedrag: '{bedrag}',
        samen: 'Samen voor {groep}',
        totaal: 'Totaal',
      },
    },
  };
  const metSpec: Berichtenspec = { berichtsoorten: [metBijlage], tekstlaag: laag };
  const g = (bedrag: number) => besluit({ toegekend: true, bedrag, regels, modeltotaal: 396700, termijn_einddatum: '2026-12-01' });
  const bouw = (x: Gram, extra: Partial<Parameters<typeof maakBericht>[1]> = {}) =>
    maakBericht(metBijlage, { gram: x, rol: 'besluit', vormen, grammen: [aanvraag, x], waarom: keten(1, 1), afzender: 'gemeente', celNaam: namen, ...extra }, metSpec);

  it('groups the rows of the model with a sum per group and the total of the model, which is the amount decided', () => {
    const b = bouw(g(396700));
    expect(b.schendingen).toEqual([]);
    const bijlage = b.onderdelen.find((o) => o.id === 'berekening')!.bijlage!;
    expect(bijlage.kolommen).toEqual(['Post', 'Aantal', 'Bedrag']);
    expect(bijlage.groepen.map((x) => x.titel)).toEqual(['Wonen', 'Wonen en reizen']);
    expect(bijlage.groepen[0]!.rijen.map((r) => r.cellen[0]!.tekst)).toEqual(['huur Wilgendaal', 'energie Voorbeeldstad']);
    expect(bijlage.groepen[1]!.rijen[0]!.cellen[1]).toEqual({ tekst: '2', onder: 'gedeeld door 2' });
    expect(bijlage.groepen[0]!.rijen[0]!.cellen[1]!.onder).toBeUndefined();
    expect(bijlage.groepen.map((x) => t(x.subtotaal?.waarde))).toEqual(['€ 3.111,00', '€ 856,00']);
    expect(t(bijlage.totaal?.waarde)).toBe('€ 3.967,00');
    // The letter: the band with the sender, the return address, the references, the annex, the footer.
    expect(b.lint).toBe('Gemeente Wilgendaal');
    expect(b.retouradres).toBe('Retouradres Postbus 1, 9999 ZZ Wilgendaal');
    expect(b.uwBriefVan).toBe('13 oktober 2026');
    expect(b.voettekst).toEqual(['Gemeente Wilgendaal', 'Postbus 1']);
  });

  it('catches a total that is not the amount decided, and rows that do not make the total of the model', () => {
    const nul = bouw(g(0));
    expect(nul.schendingen.map((s) => t(s.tekst))).toContain('Het bedrag in het besluit (€ 0,00) is niet het totaal van de specificatie (€ 3.967,00).');
    const scheef = bouw(besluit({ toegekend: true, bedrag: 400000, regels, modeltotaal: 400000 }));
    expect(scheef.schendingen.map((s) => t(s.tekst))).toContain('De regels van de bijlage tellen op tot € 3.967,00, maar het totaal is € 4.000,00.');
  });

  /** The message of `x` with the texts of the annex changed, and further keys on the kind of message. */
  const metTeksten = (teksten: Record<string, string>, x: Gram = g(396700), bron: Partial<NonNullable<NonNullable<Berichtsoort['delen'][number]['bron']>['bijlage']>> = {}) => {
    const eigen: Berichtsoort = {
      ...metBijlage,
      delen: metBijlage.delen.map((d) => (d.bron?.bijlage ? { ...d, bron: { bijlage: { ...d.bron.bijlage, ...bron } } } : d)),
    };
    const eigenSpec: Berichtenspec = { berichtsoorten: [eigen], tekstlaag: { ...laag, bijlagen: { per_post: { ...laag.bijlagen.per_post, ...teksten } } } };
    return maakBericht(eigen, { gram: x, rol: 'besluit', vormen, grammen: [aanvraag, x], waarom: keten(1, 1), afzender: 'gemeente', celNaam: namen }, eigenSpec);
  };

  it('lets a text of an annex name a key of the kind of message beside the fields of a row', () => {
    const b = metTeksten({ groep: '{soort} in {jaar}', samen: 'Samen voor {groep}, aangevraagd op {aanvraagdag}' });
    expect(b.schendingen).toEqual([]);
    const bijlage = b.onderdelen.find((o) => o.id === 'berekening')!.bijlage!;
    expect(bijlage.groepen.map((x) => x.titel)).toEqual(['Wonen in 2027', 'Wonen en reizen in 2027']);
    expect(bijlage.groepen[0]!.subtotaal?.label).toBe('Samen voor Wonen in 2027, aangevraagd op 20 oktober 2026');
    // A field of the row comes first: `{bedrag}` in a cell is the amount of the row, not the key of that name.
    expect(t(bijlage.groepen[0]!.rijen[0]!.cellen[2]!.tekst)).toBe('€ 1.974,00');
    // A key without a value is a visible gap and a violation, as in a paragraph.
    const gat = metTeksten({ groep: '{soort}: {toelichting}' });
    expect(gat.onderdelen.find((o) => o.id === 'berekening')!.bijlage!.groepen[0]!.titel).toBe('Wonen: [toelichting ontbreekt]');
    expect(gat.schendingen.map((s) => s.soort)).toEqual(['sleutel_zonder_waarde']);
    expect(gat.schendingen[0]!.tekst).toContain("De bijlage (de tekst 'groep') noemt {toelichting}");
  });

  it('gives a block a heading in lines, and fills the line of its sum as a cell', () => {
    const b = metTeksten(
      { kop_soort: 'Soort: {soort}', kop_jaar: 'Jaar: {jaar}', kop_plaats: 'Eerste plaats: {plaats}', samen: 'Samen voor {soort} ({groep})' },
      g(396700),
      { groepkop: ['kop_soort', 'kop_jaar', 'kop_plaats'] },
    );
    expect(b.schendingen).toEqual([]);
    const bijlage = b.onderdelen.find((o) => o.id === 'berekening')!.bijlage!;
    // A line is filled from the first row of the block and from the keys; the blocks are those of the field.
    expect(bijlage.groepen.map((x) => x.kop)).toEqual([
      ['Soort: Wonen', 'Jaar: 2027', 'Eerste plaats: Wilgendaal'],
      ['Soort: Wonen en reizen', 'Jaar: 2027', 'Eerste plaats: Elders'],
    ]);
    expect(bijlage.groepen.map((x) => x.rijen.length)).toEqual([2, 1]);
    // The text `groep` stays the name of the block in the line of the sum; other names are fields of its first row.
    expect(bijlage.groepen.map((x) => x.subtotaal?.label)).toEqual(['Samen voor Wonen (Wonen)', 'Samen voor Wonen en reizen (Wonen en reizen)']);
    // Shown: a row per line over the rows of the block.
    const x = g(396700);
    const eigen = { ...metBijlage, delen: metBijlage.delen.map((d) => (d.bron?.bijlage ? { ...d, bron: { bijlage: { ...d.bron.bijlage, groepkop: ['kop_soort', 'kop_jaar'] } } } : d)) };
    const m = mount(Bericht, {
      props: {
        gram: x,
        rol: 'besluit' as const,
        vormen,
        grammen: [aanvraag, x],
        waarom: keten(1, 1),
        afzender: 'gemeente',
        spec: { berichtsoorten: [eigen], tekstlaag: { ...laag, bijlagen: { per_post: { ...laag.bijlagen.per_post, kop_soort: 'Soort: {soort}', kop_jaar: 'Jaar: {jaar}' } } } },
      },
    });
    expect(m.findAll('.bijlage-blokkop nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Soort: Wonen', 'Jaar: 2027', 'Soort: Wonen en reizen', 'Jaar: 2027']);
    // Without `groepkop` the heading is the one text `groep`, as before.
    const een = mount(Bericht, { props: { gram: x, rol: 'besluit' as const, vormen, grammen: [aanvraag, x], waarom: keten(1, 1), afzender: 'gemeente', spec: metSpec } });
    expect(een.findAll('.bijlage-blokkop nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Wonen', 'Wonen en reizen']);
  });

  it('prints as a letter: the band, the return address, the column of references, the stamp of a concept', () => {
    const x = g(396700);
    const props = { gram: x, rol: 'besluit' as const, vormen, grammen: [aanvraag, x], waarom: keten(1, 1), afzender: 'gemeente', spec: metSpec };
    const m = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(m.find('.brief-lint-tekst').text()).toBe('Gemeente Wilgendaal');
    expect(m.find('.brief-retour').text()).toBe('Retouradres Postbus 1, 9999 ZZ Wilgendaal');
    expect(m.findAll('.brief-kenmerken dt').map((d) => d.text())).toEqual(['Datum', 'Onze referentie', 'Uw brief van', 'Betreft', 'Verzonden via', 'Bijlage']);
    expect(m.find('.brief-bijlage').exists()).toBe(true);
    expect(m.find('.brief-voet').text()).toContain('Postbus 1');
    expect(m.find('.brief-stempel').exists()).toBe(false);
    const concept = mount(Bericht, { props: { ...props, concept: true, weergave: 'medewerker' as const } });
    expect(concept.find('.brief-stempel').text()).toBe('Concept');
  });
});

describe('a message sent', () => {
  const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01', bekendgemaakt: true });
  const verzendspec: Berichtenspec = {
    ...spec,
    verzending: { feit: 'voorbeeldbeleid#9#bericht_verzonden', doorsturen: 'voorbeeldbeleid#9#bericht_doorgestuurd', velden: { bsn: { veld: 'bsn' } } },
  };
  const feit = (velden: Record<string, unknown>, id = 'v1'): Gram => ({
    id,
    kind: 'EXECUTOGRAM',
    basis: 'voorbeeldbeleid#9',
    fact: 'bericht_verzonden',
    fields: velden,
    recorded_on: '2026-10-21',
    recording_actor: 'gemeente',
  });

  it('tells which records have a letter apart from their page: a message sent and a submission the spec writes about, never a decision', () => {
    const ontvangst: Berichtsoort = { ...soort, id: 'ontvangstbevestiging', vastlegging: { rol: 'indiening', artikel: 'voorbeeldwet#3' } };
    const metOntvangst: Berichtenspec = { ...verzendspec, berichtsoorten: [soort, ontvangst] };
    const stand: Pick<Stand, 'rollen'> = { rollen: { [aanvraag.id]: 'indiening', [g.id]: 'besluit', v1: 'vastlegging' } };
    expect(heeftBrief(aanvraag, stand, metOntvangst)).toBe(true);
    expect(heeftBrief(aanvraag, stand, verzendspec)).toBe(false);
    // A decision has a message too, but its page is that message.
    expect(heeftBrief(g, stand, metOntvangst)).toBe(false);
    expect(heeftBrief(feit({ inhoud: '{}', hash: 'x' }), stand, verzendspec)).toBe(true);
  });

  it('hashes with SHA-256', () => {
    expect(sha256('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    expect(sha256('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  });

  it('records the message frozen, and shows it so after the spec and the text layer change', () => {
    const model = maak(g, keten(20000, 12272));
    const velden = verzendvelden(model, g, [{ ...aanvraag, fields: { ...aanvraag.fields, bsn: '999' } }, g], verzendspec, '2026-10-21');
    expect(velden).toMatchObject({ bsn: '999', berichtsoort: 'beschikking', vastlegging: g.id, kanaal: 'portaal', verzonden_op: '2026-10-21', vervangt: null });
    expect(velden.hash).toBe(sha256(velden.inhoud as string));
    const verzonden = feit(velden);
    expect(isVerzending(verzonden, verzendspec)).toBe(true);
    expect(verzendingenVan(g.id, [g, verzonden], verzendspec).map((x) => x.id)).toEqual(['v1']);

    // The text layer changes after the message went: the letter that went stays as it went.
    const anders: Berichtenspec = JSON.parse(JSON.stringify(verzendspec));
    anders.tekstlaag!.sjablonen![0]!.alineas![1]!.tekst = 'Wij kennen u niets toe.';
    anders.tekstlaag!.afzender!.organisatie = 'Een ander college';
    const props = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g, verzonden], waarom: keten(20000, 12272), afzender: 'gemeente', spec: anders };
    const nu = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(nu.text()).toContain('Wij kennen u niets toe.');
    const toen = mount(Bericht, { props: { ...props, verzonden, weergave: 'burger' as const } });
    expect(t(toen.text())).toContain('Wij beoordelen uw aanvraag positief en kennen u € 322,72 toe.');
    expect(toen.find('.brief-lint-tekst').text()).toBe('Het college van Wilgendaal');
    expect(toen.find('.brief-stempel').exists()).toBe(false);
    expect(verzondenBericht(verzonden)?.status).toBe('bekendgemaakt');
    // The citizen opens the fact itself: the same letter.
    const zelf = mount(Bericht, { props: { ...props, gram: verzonden, rol: undefined, weergave: 'burger' as const } });
    expect(t(zelf.text())).toContain('kennen u € 322,72 toe.');
    // The employee sees that it went, and when.
    const medewerker = mount(Bericht, { props: { ...props, verzonden, weergave: 'medewerker' as const } });
    expect(medewerker.findAll('nldd-banner').map((x) => x.attributes('text'))[0]).toBe('Verzonden op 21 oktober 2026, in het portaal, met een kennisgeving');
  });

  it('lists a fact of sending without its frozen content and with a short hash, and any other record as it is', () => {
    const velden = verzendvelden(maak(g, keten(20000, 12272)), g, [aanvraag, g], verzendspec, '2026-10-21');
    const lijst = lijstvelden(feit(velden), verzendspec);
    expect(lijst).not.toHaveProperty('inhoud');
    expect(lijst.hash).toBe((velden.hash as string).slice(0, 12));
    expect(lijst).toMatchObject({ berichtsoort: 'beschikking', vastlegging: g.id, kanaal: 'portaal', verzonden_op: '2026-10-21' });
    expect(lijstvelden(aanvraag, verzendspec)).toEqual(aanvraag.fields);
    // Content no letter can be read from stays in the list: it shows nowhere else.
    const kapot = feit({ ...velden, inhoud: 'geen json' });
    expect(lijstvelden(kapot, verzendspec)).toEqual(kapot.fields);
  });

  it('shows content that no longer matches its hash as not in order', () => {
    const model = maak(g, keten(20000, 12272));
    const velden = verzendvelden(model, g, [aanvraag, g], verzendspec, '2026-10-21');
    const geknoeid = feit({ ...velden, inhoud: (velden.inhoud as string).replace('322,72', '999,99') });
    expect(verzondenBericht(geknoeid)?.schendingen.map((s) => s.tekst)).toContain(
      'De inhoud van het verzonden bericht klopt niet met de hash die bij het verzenden werd vastgelegd.',
    );
  });
});

describe('a remark of the spec about the template', () => {
  // What the server says of the template of a kind of message, such as a paragraph no part takes.
  const melding = "the paragraph 'slotzin' of the template 'toekenning' stands in no part, so no message of this kind shows it";
  const metMelding: Berichtenspec = { ...spec, meldingen: [`${soort.id}: ${melding}`, 'een_andere_soort: iets anders'] };
  const g = besluit({ toegekend: true, bedrag: 32272, termijn_einddatum: '2026-12-01', bekendgemaakt: true });
  const bronnen = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten(20000, 12272), afzender: 'gemeente', celNaam: namen };

  it('is no violation of the message: the message is complete and may be sent', () => {
    const b = maakBericht(soort, bronnen, metMelding);
    expect(b.schendingen).toEqual([]);
    // Only what the spec says of this kind, without the name of the kind before it.
    expect(b.opmerkingen).toEqual([melding]);
    // Without such a remark the model says nothing of it.
    expect(maakBericht(soort, bronnen, spec)).not.toHaveProperty('opmerkingen');
  });

  it('is not frozen with a message sent, which keeps the content and the hash it would have without it', () => {
    const zonder = bevries(maakBericht(soort, bronnen, spec));
    const met = bevries(maakBericht(soort, bronnen, metMelding));
    expect(met).toEqual(zonder);
    expect(JSON.parse(met.inhoud)).not.toHaveProperty('opmerkingen');
    // A message sent before this distinction, with such a remark among its violations, reads as it was frozen.
    const oud = { ...JSON.parse(zonder.inhoud), schendingen: [{ soort: 'spec', tekst: `${soort.id}: ${melding}` }] };
    const inhoud = JSON.stringify(oud);
    const feit: Gram = { ...g, id: 'v-oud', kind: 'EXECUTOGRAM', fields: { inhoud, hash: sha256(inhoud), verzonden_op: '2026-10-21' } };
    expect(verzondenBericht(feit)?.schendingen).toEqual(oud.schendingen);
  });

  it('shows to the employee as a quiet line that folds open, not as a red banner, and not to the citizen', () => {
    const medewerker = mount(Bericht, { props: { ...bronnen, spec: metMelding, weergave: 'medewerker' as const } });
    const banners = medewerker.findAll('nldd-banner');
    expect(banners.map((x) => x.attributes('text'))).toContain('Alle invarianten gelden');
    expect(banners.some((x) => x.attributes('variant') === 'critical')).toBe(false);
    const regel = medewerker.find('details[data-opmerkingen]');
    expect(regel.attributes('open')).toBeUndefined();
    expect(regel.find('summary').text()).toBe('Eén alinea van het sjabloon heeft in dit bericht geen plek');
    expect(regel.findAll('li').map((x) => x.text())).toEqual([melding]);
    // More of them are counted.
    const twee = { ...metMelding, meldingen: [...metMelding.meldingen!, `${soort.id}: ${melding.replace('slotzin', 'aanhef')}`] };
    expect(mount(Bericht, { props: { ...bronnen, spec: twee, weergave: 'medewerker' as const } }).find('details[data-opmerkingen] summary').text()).toBe(
      "2 alinea's van het sjabloon hebben in dit bericht geen plek",
    );
    const burger = mount(Bericht, { props: { ...bronnen, spec: metMelding, weergave: 'burger' as const } });
    expect(burger.find('details[data-opmerkingen]').exists()).toBe(false);
    expect(burger.findAll('nldd-banner').map((x) => x.attributes('text'))).not.toContain('Dit bericht is niet in orde');
  });
});

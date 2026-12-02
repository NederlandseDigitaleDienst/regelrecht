import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import { maakBericht, templateVoor } from './bericht';
import { sha256 } from './sha256';
import { heeftBrief, isVerzending, lijstvelden, verzendingenVan, verzendvelden, verzondenBericht } from './verzending';
import type { Berichtmodel } from './bericht';
import Bericht from './Bericht.vue';
import type { Berichtenspec, Gram, Stand, Template, Vormen, Waarom } from './types';

// A fictitious allowance of a fictitious authority. Neutral on purpose: the
// template is generic, and no article of a real law is named here.
const aanvraag: Gram = {
  id: 'a1',
  kind: 'AANVRAAG',
  basis: 'voorbeeldwet#3',
  fields: { naam_aanvrager: 'Anna Voorbeeld', adres_aanvrager: 'Voorbeeldlaan 2, Wilgendaal', dagtekening: '2026-10-13' },
  recorded_on: '2026-10-13',
  recording_actor: 'gemeente',
};

const besluit = (outputs: Record<string, unknown>): Gram => ({
  id: 'b2c3d4e5-0000-4000-8000-000000000000',
  kind: 'BESCHIKKING',
  basis: 'voorbeeldwet#4',
  refers_to: 'a1',
  outputs,
  fields: {},
  recorded_on: '2026-10-20',
  recording_actor: 'gemeente',
});

/** The outputs of a decision as the law gives them: its own, and those of the hooks on its announcement. */
const uitkomsten = (extra: Record<string, unknown> = {}) => ({
  toegekend: true,
  bedrag: 32272,
  rechtsmiddel: 'BEZWAAR',
  rechtsmiddel_door: 'een belanghebbende',
  rechtsmiddel_bij: 'het bestuursorgaan',
  termijn_einddatum: '2026-12-01',
  wettelijk_voorschrift: 'voorbeeldwet#4',
  namens_bestuursorgaan: null,
  motivering_vermelden: true,
  wijze_van_toezending: 'portaal',
  ...extra,
});

/** The chain of the decision: a term the policy filled and one the authority found. */
const keten: Waarom = {
  ingevuld: [],
  antwoorden: [],
  bevindingen: [],
  keten: [
    {
      soort: 'artikel',
      wet: 'voorbeeldwet',
      artikel: '4',
      stappen: [
        { soort: 'begrip', naam: 'woont_in_gemeente', waarde: true, ingevuld_door: { regulation: { law_id: 'voorbeeldbeleid', article: '2' } } },
        { soort: 'begrip', naam: 'inkomen_laag', waarde: true, ingevuld_door: 'finding' },
        { soort: 'uitkomst', naam: 'toegekend', waarde: true },
      ],
    },
  ],
} as unknown as Waarom;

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
  besluiten: { 'voorbeeldwet#4': { uitleg: { bedrag: { type: 'amount', eenheid: 'eurocent' } } } },
  eigen: { cel: 'gemeente', cel_naam: 'gemeente Wilgendaal', handelingen: [] },
  andere_cellen: [],
  teksten: {},
} as unknown as Vormen;

const template: Template = {
  id: 'beschikking',
  naam: 'beschikking',
  besluit: 'voorbeeldwet#4',
  titel: 'Besluit op uw aanvraag',
  onderwerp: { toont: 'toegekend', tekst: { true: 'U krijgt een toelage', false: 'U krijgt geen toelage' } },
  geadresseerde: ['naam_aanvrager', 'adres_aanvrager'],
  ondertekenaar: 'beslisser',
  kanaal: 'wijze_van_toezending',
  aanhef: 'Geachte heer of mevrouw,',
  delen: [
    { toont: 'toegekend', nldd: 'nldd-box', kop: 'Ons besluit', tekst: { true: 'Wij kennen u {bedrag} toe.', false: 'Wij wijzen uw aanvraag af.' } },
    { toont: 'motivering_vermelden', uit: 'keten', nldd: 'nldd-rich-text', kop: 'Waarom wij zo besluiten' },
    { toont: 'wettelijk_voorschrift', nldd: 'nldd-list', kop: 'Grondslag' },
    { toont: 'namens_bestuursorgaan', nldd: 'nldd-text', tekst: 'Namens {namens_bestuursorgaan}' },
    {
      toont: 'rechtsmiddel',
      nldd: 'nldd-box',
      kop: 'Bent u het niet eens?',
      tekst: { BEZWAAR: 'U kunt bezwaar maken. Dat kan {rechtsmiddel_door}, bij {rechtsmiddel_bij}, uiterlijk op {termijn_einddatum}.' },
    },
  ],
  slot: 'Met vriendelijke groet,',
};

const spec: Berichtenspec = {
  templates: [template],
  tekstlaag: {
    afzender: { organisatie: 'Het college van Wilgendaal', rollen: { beslisser: 'het college' } },
    kanalen: { portaal: 'In het portaal, met een kennisgeving', papier: 'Op papier' },
    briefhoofd: { lint: 'Gemeente Wilgendaal', retouradres: 'Retouradres Postbus 1, 9999 ZZ Wilgendaal', voettekst: ['Gemeente Wilgendaal', 'Postbus 1'] },
  },
};

const t = (s: string | undefined) => s?.replace(/\u00a0/g, ' ');
const maak = (g: Gram, extra: Partial<Parameters<typeof maakBericht>[1]> = {}, s: Berichtenspec = spec): Berichtmodel => {
  const m = maakBericht(templateVoor(g, 'besluit', s)!, { gram: g, rol: 'besluit', vormen, grammen: [aanvraag, g], waarom: keten, afzender: 'gemeente', ...extra }, s);
  if (!m) throw new Error('no message');
  return m;
};
const tekst = (m: Berichtmodel) => t(m.onderdelen.flatMap((o) => [o.titel ?? '', ...o.alineas, ...o.regels.map((r) => `${r.label}: ${r.waarde}`)]).join('\n'));

describe('a record as a message, by its template', () => {
  it('shows every output the template places, in its words, and the subject, the address and the channel', () => {
    const m = maak(besluit(uitkomsten()));
    expect(m.onderwerp).toBe('U krijgt een toelage');
    expect(m.geadresseerde).toEqual(['Anna Voorbeeld', 'Voorbeeldlaan 2, Wilgendaal']);
    expect(m.kanaal).toEqual({ code: 'portaal', naam: 'In het portaal, met een kennisgeving' });
    expect(m.ondertekenaar).toBe('het college');
    const alles = tekst(m);
    expect(alles).toContain('Wij kennen u € 322,72 toe.');
    expect(alles).toContain('U kunt bezwaar maken. Dat kan een belanghebbende, bij het bestuursorgaan, uiterlijk op 1 december 2026.');
    expect(m.onderdelen.find((o) => o.id === 'wettelijk_voorschrift')?.regels.map((r) => r.waarde)).toHaveLength(1);
    expect(m.schendingen).toEqual([]);
  });

  it('leaves out a part whose output is null, such as no mandate', () => {
    const m = maak(besluit(uitkomsten()));
    expect(m.onderdelen.map((o) => o.id)).not.toContain('namens_bestuursorgaan');
    const namens = maak(besluit(uitkomsten({ namens_bestuursorgaan: 'de burgemeester' })));
    expect(tekst(namens)).toContain('Namens de burgemeester');
  });

  it('chooses the phrase by the value of the output, and shows a value without a phrase as a violation', () => {
    expect(tekst(maak(besluit(uitkomsten({ toegekend: false }))))).toContain('Wij wijzen uw aanvraag af.');
    const beroep = maak(besluit(uitkomsten({ rechtsmiddel: 'BEROEP' })));
    expect(beroep.schendingen.map((s) => s.soort)).toEqual(['geen_tekst']);
  });

  it('shows the chain as the statement of reasons: each term, its value, and who filled it', () => {
    const regels = maak(besluit(uitkomsten())).onderdelen.find((o) => o.id === 'motivering_vermelden')?.regels ?? [];
    expect(regels.map((r) => r.naam)).toEqual(['woont_in_gemeente', 'inkomen_laag']);
    expect(regels[1]?.toelichting).toBe('Zo hebben wij het vastgesteld');
    expect(regels[0]?.toelichting).toMatch(/^Volgens /);
  });

  it('refuses to send a part that shows the chain when the chain is missing, as when fetching it failed', () => {
    const zonder = maak(besluit(uitkomsten()), { waarom: null });
    expect(zonder.schendingen.map((s) => s.soort)).toEqual(['geen_keten']);
    expect(zonder.schendingen[0]?.tekst).toContain('Waarom wij zo besluiten');
    const zonderKeten = maak(besluit(uitkomsten()), { waarom: { ...keten, keten: undefined } });
    expect(zonderKeten.schendingen.map((s) => s.soort)).toEqual(['geen_keten']);
    // A chain that is there but names no filled term is no violation: the decision rests on nothing to explain.
    expect(maak(besluit(uitkomsten()), { waarom: { ...keten, keten: [] } }).schendingen).toEqual([]);
  });

  it('refuses to send what the law left undetermined, and marks a key without a value', () => {
    const m = maak(besluit(uitkomsten({ termijn_einddatum: { __unknown: true } })));
    expect(m.schendingen.map((s) => s.soort)).toContain('onbepaald');
    const leeg = maak(besluit(uitkomsten({ bedrag: null })));
    expect(leeg.schendingen.map((s) => s.soort)).toEqual(['sleutel_zonder_waarde']);
    expect(tekst(leeg)).toContain('[bedrag ontbreekt]');
  });

  it('finds the template by decision, submission or fact, and has no fallback', () => {
    const ontvangst: Template = { id: 'o', indiening: 'voorbeeldwet#3', volgt_uit: 'ontvangst_bevestigen', titel: 'Ontvangen', delen: [] };
    const herstel: Template = { id: 'h', feit: 'voorbeeldbeleid#5#verzoek', titel: 'Vul aan', delen: [] };
    const s: Berichtenspec = { ...spec, templates: [template, ontvangst, herstel] };
    expect(templateVoor(besluit(uitkomsten()), 'besluit', s)?.id).toBe('beschikking');
    expect(templateVoor(aanvraag, 'indiening', s)?.id).toBe('o');
    const feit: Gram = { ...aanvraag, id: 'f', basis: 'voorbeeldbeleid#5', fact: 'verzoek' };
    expect(templateVoor(feit, 'vastlegging', s)?.id).toBe('h');
    expect(templateVoor({ ...besluit({}), basis: 'anderewet#1' }, 'besluit', s)).toBeUndefined();
    // A message about a submission goes only where the output the template names says so.
    const bronnen = { gram: aanvraag, rol: 'indiening' as const, vormen, afzender: 'gemeente' };
    expect(maakBericht(ontvangst, { ...bronnen, uitkomsten: { ontvangst_bevestigen: false } }, s)).toBeNull();
    expect(maakBericht(ontvangst, { ...bronnen, uitkomsten: { ontvangst_bevestigen: true } }, s)?.soort).toBe('o');
  });

  it('prints as a letter: the band, the return address, the column of references, the stamp of a concept', () => {
    const g = besluit(uitkomsten());
    const props = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten, afzender: 'gemeente', spec };
    const m = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(m.find('.brief-lint-tekst').text()).toBe('Gemeente Wilgendaal');
    expect(m.find('.brief-retour').text()).toBe('Retouradres Postbus 1, 9999 ZZ Wilgendaal');
    expect(m.findAll('.brief-kenmerken dt').map((d) => d.text())).toEqual(['Datum', 'Onze referentie', 'Uw brief van', 'Betreft', 'Verzonden via']);
    expect(m.find('.brief-voet').text()).toContain('Postbus 1');
    expect(m.find('.brief-stempel').exists()).toBe(false);
    const concept = mount(Bericht, { props: { ...props, concept: true, weergave: 'medewerker' as const } });
    expect(concept.find('.brief-stempel').text()).toBe('Concept');
  });

  it('shows the employee what is wrong, and the citizen a notice', () => {
    const g = besluit(uitkomsten({ rechtsmiddel: 'BEROEP' }));
    const props = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g], waarom: keten, afzender: 'gemeente', spec };
    const medewerker = mount(Bericht, { props: { ...props, weergave: 'medewerker' as const } });
    expect(medewerker.findAll('nldd-banner').map((x) => x.attributes('text'))).toContain('1 fout in het bericht');
    const burger = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(burger.findAll('nldd-banner').map((x) => x.attributes('text'))).toEqual(['Dit bericht is niet in orde']);
  });
});

describe('a message sent', () => {
  const g = besluit(uitkomsten());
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
    const ontvangst: Template = { id: 'ontvangstbevestiging', indiening: 'voorbeeldwet#3', volgt_uit: 'ontvangst_bevestigen', titel: 'Ontvangen', delen: [] };
    const metOntvangst: Berichtenspec = { ...verzendspec, templates: [template, ontvangst] };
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

  it('records the message frozen, and shows it so after the template and the house style change', () => {
    const model = maak(g);
    const velden = verzendvelden(model, g, [{ ...aanvraag, fields: { ...aanvraag.fields, bsn: '999' } }, g], verzendspec, '2026-10-21');
    expect(velden).toMatchObject({ bsn: '999', berichtsoort: 'beschikking', vastlegging: g.id, kanaal: 'portaal', verzonden_op: '2026-10-21', vervangt: null });
    expect(velden.hash).toBe(sha256(velden.inhoud as string));
    const verzonden = feit(velden);
    expect(isVerzending(verzonden, verzendspec)).toBe(true);
    expect(verzendingenVan(g.id, [g, verzonden], verzendspec).map((x) => x.id)).toEqual(['v1']);

    // The template changes after the message went: the letter that went stays as it went.
    const anders: Berichtenspec = JSON.parse(JSON.stringify(verzendspec));
    anders.templates[0]!.delen[0]!.tekst = { true: 'Wij kennen u niets toe.', false: '' };
    anders.tekstlaag!.afzender!.organisatie = 'Een ander college';
    anders.tekstlaag!.briefhoofd!.lint = 'Een ander lint';
    const props = { gram: g, rol: 'besluit' as const, vormen, grammen: [aanvraag, g, verzonden], waarom: keten, afzender: 'gemeente', spec: anders };
    const nu = mount(Bericht, { props: { ...props, weergave: 'burger' as const } });
    expect(nu.text()).toContain('Wij kennen u niets toe.');
    const toen = mount(Bericht, { props: { ...props, verzonden, weergave: 'burger' as const } });
    expect(t(toen.text())).toContain('Wij kennen u € 322,72 toe.');
    expect(toen.find('.brief-lint-tekst').text()).toBe('Gemeente Wilgendaal');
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
    const velden = verzendvelden(maak(g), g, [aanvraag, g], verzendspec, '2026-10-21');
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
    const model = maak(g);
    const velden = verzendvelden(model, g, [aanvraag, g], verzendspec, '2026-10-21');
    const geknoeid = feit({ ...velden, inhoud: (velden.inhoud as string).replace('322,72', '999,99') });
    expect(verzondenBericht(geknoeid)?.schendingen.map((s) => s.tekst)).toContain(
      'De inhoud van het verzonden bericht klopt niet met de hash die bij het verzenden werd vastgelegd.',
    );
  });
});

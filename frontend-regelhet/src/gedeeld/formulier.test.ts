// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { aanvraagformulier, aanvraagVelden, beginwaarden, bekendeLijsten, controlemeldingen, gevraagd, herkomst, ingevuld, zichtbaar, herkomsten, herkomstenOpStuk, indieningTitel, inGroepen, kaalSchermveld, naamVeld, opVolgorde, schermveld, stukWaarde, tegenBesluitVelden, voorgevuldeWaarden, onbeantwoord } from './formulier';
import type { Formulierveld } from './formulier';
import type { Casus, Gram, Indieningsvorm, Vormen } from './types';

// A made-up application, not of any case: the form follows from what the
// server derives from the law and what the UI spec says of each field.
const vorm: Indieningsvorm = {
  soort: 'AANVRAAG',
  basis: 'voorbeeldwet#3',
  besluit: 'voorbeeldwet#3',
  cel: 'voorbeeldcel',
  velden: [
    { naam: 'nummer_aanvrager', type: 'string', mag_leeg: false, basis: 'voorbeeldwet#3' },
    { naam: 'wil_een_vergunning', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#3' },
    { naam: 'ondertekend', type: 'boolean', mag_leeg: true, basis: 'algemene_wet#4:2' },
    { naam: 'kanaal', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
    { naam: 'dagtekening', type: 'date', mag_leeg: true, basis: 'algemene_wet#4:2' },
  ],
  systeem: { nummer_aanvrager: {}, kanaal: { waarde: 'portaal' } },
  verborgen: ['kanaal'],
};

describe('aanvraagformulier', () => {
  it('asks what the law asks, but not what the system fills or the UI spec hides', () => {
    const f = aanvraagformulier(vorm, {}, '999990019');
    expect(f.invullen.map((s) => s.veld.naam)).toEqual(['wil_een_vergunning', 'ondertekend', 'dagtekening']);
    // The login fills the number and the form shows it; the channel is hidden.
    const getoond = f.groepen.flatMap((g) => g.velden);
    expect(getoond.filter((v) => v.systeem)).toEqual([
      expect.objectContaining({
        label: 'Nummer aanvrager',
        systeem: { waarde: '999990019', herkomst: 'Uit de inlog van de aanvrager.' },
      }),
    ]);
  });

  it('names a field after the regelwerk, unless the UI spec gives it a label and help', () => {
    const f = aanvraagformulier(vorm, { wil_een_vergunning: { label: 'Ik vraag een vergunning aan', help: 'Zet dit aan.' } }, null);
    expect(f.invullen.map((s) => [s.label, s.help])).toEqual([
      ['Ik vraag een vergunning aan', 'Zet dit aan.'],
      ['Ondertekend', ''],
      ['Dagtekening', ''],
    ]);
  });

  it('shows every field of the law in its order when the case has no UI spec', () => {
    const kaal = { ...vorm, systeem: undefined, verborgen: undefined };
    const f = aanvraagformulier(kaal, undefined, null);
    expect(f.invullen.map((s) => s.veld.naam)).toEqual(vorm.velden.map((v) => v.naam));
    expect(f.groepen).toHaveLength(1);
    expect(f.groepen[0]?.titel).toBe('');
  });

  it('orders and groups the fields as the UI spec says, and shows what the system fills with its origin', () => {
    const metSysteem: Indieningsvorm = {
      ...vorm,
      systeem: {
        nummer_aanvrager: { soort: 'inloggen', waarde: '999990019' },
        ondertekend: { soort: 'bron', bron: 'beleid_voorbeeld#8#geldt_als_ondertekend', waarde: true },
        dagtekening: { soort: 'datum', waarde: '2026-10-13' },
        kanaal: { soort: 'waarde', waarde: 'portaal' },
      },
    };
    const teksten = {
      nummer_aanvrager: { group: 'Uw gegevens' },
      wil_een_vergunning: { group: 'Uw aanvraag' },
      dagtekening: { group: 'Over deze aanvraag' },
      ondertekend: { group: 'Over deze aanvraag' },
    };
    const volgorde = ['nummer_aanvrager', 'wil_een_vergunning', 'dagtekening', 'ondertekend'];
    const f = aanvraagformulier(metSysteem, teksten, null, volgorde);
    expect(f.groepen.map((g) => [g.titel, g.velden.map((v) => v.veld.naam)])).toEqual([
      ['Uw gegevens', ['nummer_aanvrager']],
      ['Uw aanvraag', ['wil_een_vergunning']],
      ['Over deze aanvraag', ['dagtekening', 'ondertekend']],
    ]);
    const veld = (naam: string) => f.groepen.flatMap((g) => g.velden).find((v) => v.veld.naam === naam);
    expect(veld('ondertekend')?.systeem).toEqual({ waarde: true, herkomst: 'Volgt uit Beleid voorbeeld artikel 8.' });
    expect(veld('dagtekening')?.systeem?.herkomst).toBe('De dag van indiening, volgens de klok van het systeem.');
    expect(f.invullen.map((s) => s.veld.naam)).toEqual(['wil_een_vergunning']);
  });
});

describe('opVolgorde', () => {
  it('puts the fields the UI spec names first, in its order, and the rest after in the order of the law', () => {
    const velden = ['a', 'b', 'c', 'd'].map((naam) => ({ naam }));
    expect(opVolgorde(velden, ['c', 'a']).map((v) => v.naam)).toEqual(['c', 'a', 'b', 'd']);
    expect(opVolgorde(velden).map((v) => v.naam)).toEqual(['a', 'b', 'c', 'd']);
  });
});

describe('inGroepen', () => {
  it('puts a field under the group where that group first stands, so no heading shows twice', () => {
    const velden = [
      { naam: 'a', groep: 'Een' },
      { naam: 'b', groep: 'Twee' },
      { naam: 'c', groep: 'Een' },
      { naam: 'd', groep: '' },
    ];
    expect(inGroepen(velden).map((g) => [g.titel, g.velden.map((v) => v.naam)])).toEqual([
      ['Een', ['a', 'c']],
      ['Twee', ['b']],
      ['', ['d']],
    ]);
  });

  it('leaves a field without a group where it stands, not with an earlier one', () => {
    const velden = [
      { naam: 'x', groep: '' },
      { naam: 'y', groep: 'G' },
      { naam: 'z', groep: '' },
    ];
    expect(inGroepen(velden).map((g) => [g.titel, g.velden.map((v) => v.naam)])).toEqual([
      ['', ['x']],
      ['G', ['y']],
      ['', ['z']],
    ]);
  });
});

describe('herkomstenOpStuk', () => {
  const vorm = {
    systeem: {
      naam: { soort: 'inloggen', inlog: 'naam' },
      middel: { soort: 'inlogmiddel', waarde: 'DigiD' },
      ondertekend: { soort: 'waarde', waarde: true, bron: 'beleid#8#ondertekend' },
      gevraagd: { soort: 'waarde', waarde: 'kaart' },
      dag: { soort: 'datum' },
      besluit: { soort: 'gevraagd_besluit', waarde: 'wet#1' },
      over: { soort: 'verwezen' },
    },
  } as unknown as Indieningsvorm;

  it('keeps only a value a rule derived, not how the form works', () => {
    expect(herkomstenOpStuk(vorm)).toEqual({ ondertekend: 'Volgt uit Beleid artikel 8.' });
  });

  it('leaves every line to the page that explains the form', () => {
    expect(Object.keys(herkomsten(vorm))).toHaveLength(7);
  });
});

describe('schermveld on a form (on_form)', () => {
  const teksten = {
    bereikbaar: {
      label: 'Ik ben bereikbaar',
      help: 'Hulp',
      when_false: 'Nee',
      on_form: { decision: { label: 'Bereikbaar verklaard', when_false: 'Niet verklaard' }, 'awb#7:11': { label: 'Bereikbaar bij bezwaar' } },
      record: { label: 'Bereikbaar (stuk)' },
    },
  };
  const veld = { naam: 'bereikbaar', type: 'boolean', basis: 'wet#1' };

  it('takes the texts of the kind of form, then of the form itself, over the field own', () => {
    expect(schermveld(veld, teksten).label).toBe('Ik ben bereikbaar');
    const opBesluit = schermveld(veld, teksten, false, ['decision', 'wet#107']);
    expect([opBesluit.label, opBesluit.help, opBesluit.nee]).toEqual(['Bereikbaar verklaard', 'Hulp', 'Niet verklaard']);
    expect(schermveld(veld, teksten, false, ['decision', 'awb#7:11']).label).toBe('Bereikbaar bij bezwaar');
    expect(schermveld(veld, teksten, false, ['application', 'wet#1']).label).toBe('Ik ben bereikbaar');
    // A recorded submission keeps its own texts.
    expect(schermveld(veld, teksten, true, ['decision', 'awb#7:11']).label).toBe('Bereikbaar (stuk)');
  });

  it('names a field of the application by the texts the UI spec gives it on that form', () => {
    const f = aanvraagformulier(
      { ...vorm, velden: [{ naam: 'bereikbaar', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#3' }], systeem: {} },
      { bereikbaar: { label: 'Algemeen', on_form: { application: { label: 'Op elke aanvraag' }, 'voorbeeldwet#3': { label: 'Op deze aanvraag' } } } },
    );
    expect(f.invullen[0]!.label).toBe('Op deze aanvraag');
  });
});

describe('stukWaarde', () => {
  it('names an article as a screen does where the server marks the field (names_article), and leaves other text alone', () => {
    const teksten = { besluit: { names_article: true }, code: {} };
    expect(stukWaarde('besluit', 'proefwet#4:2', teksten)).toBe('Proefwet artikel 4:2');
    expect(stukWaarde('code', 'a#b', teksten)).toBe('A#b');
    expect(stukWaarde('besluit', 'zonder hekje', teksten)).toBe('Zonder hekje');
  });

  it('names the requested decision on the form by its article too', () => {
    const f = aanvraagformulier({
      ...vorm,
      velden: [{ naam: 'gevraagd', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' }],
      systeem: { gevraagd: { soort: 'gevraagd_besluit', waarde: 'proefwet#4:2' } },
    });
    expect(f.groepen[0]!.velden[0]!.systeem?.waarde).toBe('Proefwet artikel 4:2');
  });
});

describe('herkomst', () => {
  it('says for each kind of fill where the value comes from', () => {
    expect(herkomst({ soort: 'inloggen' })).toBe('Uit de inlog van de aanvrager.');
    expect(herkomst({ soort: 'inloggen', inlog: 'naam', waarde: 'A' })).toBe('Uit de inlog van de aanvrager.');
    expect(herkomst({ soort: 'waarde', waarde: 'x' })).toBe('Hetzelfde bij elke aanvraag.');
    expect(herkomst({ soort: 'gevraagd_besluit', waarde: 'w#1' })).toBe('Het besluit dat de wet bij deze aanvraag noemt.');
    expect(herkomst({ soort: 'inlogmiddel', waarde: 'DigiD' })).toBe('Het middel waarmee de aanvrager inlogde.');
    expect(herkomst({ soort: 'bron', bron: 'proefwet#4:2#x' })).toBe('Volgt uit Proefwet artikel 4:2.');
  });
});

describe('aanvraagVelden', () => {
  it('sends what the applicant filled in, and nothing the system fills', () => {
    const velden = aanvraagVelden(vorm, { wil_een_vergunning: true, ondertekend: undefined, nummer_aanvrager: 'x', kanaal: 'y' });
    // The server fills those itself and refuses them from the request.
    expect(velden).toEqual({ wil_een_vergunning: true });
  });
});

describe('een veld dat het scherm in delen vraagt', () => {
  const delen = {
    adres_aanvrager: [
      { naam: 'straat_huisnummer', label: 'Straat en huisnummer', autocomplete: 'street-address' },
      { naam: 'postcode', label: 'Postcode', autocomplete: 'postal-code', width: '12ch' },
      { naam: 'woonplaats', label: 'Woonplaats' },
    ],
  };
  const metAdres: Indieningsvorm = {
    ...vorm,
    velden: [{ naam: 'adres_aanvrager', type: 'string', mag_leeg: true, basis: 'algemene_wet#4:2' }],
    systeem: {},
    verborgen: [],
  };

  it('asks one input per part, each by its own label', () => {
    const f = aanvraagformulier(metAdres, {}, null, [], delen);
    expect(f.invullen.map((v) => v.veld.naam)).toEqual([
      'adres_aanvrager.straat_huisnummer',
      'adres_aanvrager.postcode',
      'adres_aanvrager.woonplaats',
    ]);
    expect(f.invullen.map((v) => v.label)).toEqual(['Straat en huisnummer', 'Postcode', 'Woonplaats']);
    expect(f.invullen[1]?.deel).toEqual({
      veld: 'adres_aanvrager',
      naam: 'postcode',
      autocomplete: 'postal-code',
      width: '12ch',
    });
  });

  it('requires every part of a field the UI spec requires, though the law lets it be empty', () => {
    const f = aanvraagformulier(metAdres, {}, null, [], delen, ['adres_aanvrager']);
    expect(f.invullen.map((v) => v.verplicht)).toEqual([true, true, true]);
    expect(aanvraagformulier(metAdres, {}, null, [], delen).invullen.some((v) => v.verplicht)).toBe(false);
  });

  it('joins the parts into the one value the law asks, in the order of the UI spec', () => {
    const velden = aanvraagVelden(
      metAdres,
      {
        'adres_aanvrager.postcode': '1234 AB',
        'adres_aanvrager.straat_huisnummer': 'Wilgenlaan 12',
        'adres_aanvrager.woonplaats': 'Wilgendaal',
      },
      delen,
    );
    expect(velden).toEqual({ adres_aanvrager: 'Wilgenlaan 12, 1234 AB, Wilgendaal' });
  });

  it('leaves a part the applicant skipped out of the value, and the field out when all are empty', () => {
    expect(
      aanvraagVelden(metAdres, { 'adres_aanvrager.straat_huisnummer': 'Wilgenlaan 12', 'adres_aanvrager.postcode': '  ' }, delen),
    ).toEqual({ adres_aanvrager: 'Wilgenlaan 12' });
    expect(aanvraagVelden(metAdres, { 'adres_aanvrager.woonplaats': '' }, delen)).toEqual({});
  });
});

describe('a checkbox the UI spec chooses (widget)', () => {
  const metBron: Indieningsvorm = {
    ...vorm,
    velden: [{ naam: 'bereikbaar', type: 'boolean', mag_leeg: true, basis: 'voorbeeldwet#3' }],
    systeem: {},
    voorgevuld: { bereikbaar: { waarde: true, bron: 'beleid#5#bereikbaar' } },
  };
  const teksten = { bereikbaar: { widget: 'checkbox' } };

  it('starts unchecked, also where the law lets it be empty and a source prefills it yes', () => {
    const f = aanvraagformulier(metBron, teksten);
    // A question, not something already known: a statement is made by checking it.
    expect(f.invullen.map((v) => [v.veld.naam, v.vinkje, v.systeem])).toEqual([['bereikbaar', true, undefined]]);
    expect(beginwaarden(f.invullen)).toEqual({ bereikbaar: false });
    expect(voorgevuldeWaarden(metBron, teksten)).toEqual({});
    // Without the key the prefill stands, as before.
    expect(voorgevuldeWaarden(metBron)).toEqual({ bereikbaar: true });
    expect(aanvraagformulier(metBron).invullen).toEqual([]);
  });

  it('sends no when left unchecked', () => {
    expect(aanvraagVelden(metBron, { bereikbaar: false })).toEqual({ bereikbaar: false });
  });
});

describe('beginwaarden', () => {
  it('starts a yes-or-no the law requires at no, and leaves the rest empty', () => {
    const velden = vorm.velden.map((v) => schermveld(v));
    expect(beginwaarden(velden)).toEqual({ wil_een_vergunning: false });
  });
});

describe('tegenBesluitVelden', () => {
  it('leaves out what the decision already holds', () => {
    const bezwaar: Indieningsvorm = {
      ...vorm,
      velden: [
        { naam: 'gronden', type: 'string', mag_leeg: true },
        { naam: 'termijn_einddatum', type: 'date', mag_leeg: false },
      ],
    };
    const velden = tegenBesluitVelden(bezwaar, { outputs: { termijn_einddatum: '2026-11-24' } }, {});
    expect(velden.map((s) => s.veld.naam)).toEqual(['gronden']);
  });

  it('leaves out what the announcement of the decision holds, a record of its own', () => {
    const bezwaar: Indieningsvorm = {
      ...vorm,
      velden: [
        { naam: 'gronden', type: 'string', mag_leeg: true },
        { naam: 'termijn_einddatum', type: 'date', mag_leeg: false },
      ],
    };
    const besluit = { id: 'b', kind: 'BESCHIKKING', basis: 'wet#1', outputs: {}, recorded_on: '2026-10-13', recording_actor: 'gemeente' };
    const bekendmaking = { id: 'k', kind: 'BEKENDMAKING', basis: 'wet#1', refers_to: 'b', outputs: { termijn_einddatum: '2026-11-24' }, recorded_on: '2026-10-13', recording_actor: 'gemeente' };
    const anders = { id: 'x', kind: 'BEKENDMAKING', basis: 'wet#1', refers_to: 'ander', outputs: { gronden: 'nee' }, recorded_on: '2026-10-13', recording_actor: 'gemeente' };
    const velden = tegenBesluitVelden(bezwaar, besluit, {}, [besluit, bekendmaking, anders]);
    expect(velden.map((s) => s.veld.naam)).toEqual(['gronden']);
  });
});

describe('schermveld', () => {
  it('names the article a field comes from in words, never by its key', () => {
    const veld = vorm.velden.find((v) => v.naam === 'dagtekening')!;
    expect(schermveld(veld).veld.basis).toBe('Algemene wet artikel 4:2');
    expect(schermveld({ ...veld, basis: 'proefwet#4:2' }).veld.basis).toBe('Proefwet artikel 4:2');
    // The field itself is left as it is: the value still goes under its own name.
    expect(veld.basis).toBe('algemene_wet#4:2');
  });

  it('takes the record texts on a screen that shows a recorded submission, and the form texts where it gives none', () => {
    const teksten = {
      kaart: { group: 'Vraag de kaart aan als', label: 'Bestuurder', help: 'Zet dit aan als u rijdt.', record: { group: 'Gevraagde kaart', help: '' } },
    };
    const veld = { naam: 'kaart', type: 'boolean' as const };
    expect(schermveld(veld, teksten)).toMatchObject({ groep: 'Vraag de kaart aan als', label: 'Bestuurder', help: 'Zet dit aan als u rijdt.' });
    // The label `record` does not give comes from the form; an empty help puts nothing under it.
    expect(schermveld(veld, teksten, true)).toMatchObject({ groep: 'Gevraagde kaart', label: 'Bestuurder', help: '' });
    expect(kaalSchermveld('kaart', teksten).groep).toBe('Gevraagde kaart');
  });
});

describe('indieningTitel', () => {
  const metNaam: Indieningsvorm = { ...vorm, systeem: { ...vorm.systeem, naam_aanvrager: { soort: 'inloggen', inlog: 'naam' } } };
  const vormen = { indieningen: { 'voorbeeldwet#3': metNaam, 'voorbeeldwet#9': vorm } } as unknown as Vormen;
  const casus = {
    cel: 'voorbeeldcel',
    titel: 'Voorbeeldvergunning',
  } as unknown as Casus;
  const stuk = (over: Partial<Gram>): Gram => ({
    id: 's',
    kind: 'AANVRAAG',
    basis: 'voorbeeldwet#3',
    fields: {},
    recorded_on: '2026-10-13',
    recording_actor: 'voorbeeldcel',
    ...over,
  });

  it('finds the field the login fills with the name, not the one it fills with the identifier', () => {
    expect(naamVeld(metNaam)).toBe('naam_aanvrager');
    expect(naamVeld(vorm)).toBeUndefined();
  });

  it('takes the field the UI spec marks as the name over the login, where the form has it', () => {
    // A name the authority fills from a register, hidden on the form, not from the login.
    const uitRegister: Indieningsvorm = { ...vorm, velden: [...vorm.velden, { naam: 'statutaire_naam', type: 'string', mag_leeg: true }] };
    expect(naamVeld(uitRegister, 'statutaire_naam')).toBe('statutaire_naam');
    // A form without that field keeps to the login's name, or to none.
    expect(naamVeld(metNaam, 'statutaire_naam')).toBe('naam_aanvrager');
    expect(naamVeld(vorm, 'statutaire_naam')).toBeUndefined();
    const gemarkeerd = { indieningen: { 'voorbeeldwet#3': uitRegister }, weergavenaam: 'statutaire_naam' } as unknown as Vormen;
    expect(indieningTitel(stuk({ fields: { statutaire_naam: 'Vereniging Voorbeeld' } }), casus, gemarkeerd)).toBe('Voorbeeldvergunning · Vereniging Voorbeeld');
    // Without the mark the row keeps the title alone, as before.
    const ongemarkeerd = { indieningen: { 'voorbeeldwet#3': uitRegister } } as unknown as Vormen;
    expect(indieningTitel(stuk({ fields: { statutaire_naam: 'Vereniging Voorbeeld' } }), casus, ongemarkeerd)).toBe('Voorbeeldvergunning');
  });

  it('names an application by what it asks for and the applicant', () => {
    expect(indieningTitel(stuk({ fields: { naam_aanvrager: 'P. Voorbeeld' } }), casus, vormen)).toBe('Voorbeeldvergunning · P. Voorbeeld');
  });

  it('names an objection by its kind and the applicant of the application it is about', () => {
    const aanvraag = stuk({ id: 'a', fields: { naam_aanvrager: 'P. Voorbeeld' } });
    const besluit = stuk({ id: 'b', kind: 'BESCHIKKING', refers_to: 'a' });
    const bezwaar = stuk({ id: 'z', kind: 'BEZWAAR', basis: 'voorbeeldwet#9', refers_to: 'b' });
    expect(indieningTitel(bezwaar, casus, vormen, [aanvraag, besluit, bezwaar])).toBe('Bezwaar voorbeeldvergunning · P. Voorbeeld');
  });

  it('keeps to what is asked when no name is known', () => {
    expect(indieningTitel(stuk({ basis: 'voorbeeldwet#9', fields: { naam_aanvrager: 'P. Voorbeeld' } }), casus, vormen)).toBe('Voorbeeldvergunning');
    expect(indieningTitel(stuk({ fields: { naam_aanvrager: ' ' } }), casus, vormen)).toBe('Voorbeeldvergunning');
    expect(indieningTitel(stuk({}), casus, undefined)).toBe('Voorbeeldvergunning');
  });

  it('stops at a loop of links', () => {
    const a = stuk({ id: 'a', kind: 'BEZWAAR', basis: 'voorbeeldwet#9', refers_to: 'b' });
    const b = stuk({ id: 'b', kind: 'BEZWAAR', basis: 'voorbeeldwet#9', refers_to: 'a' });
    expect(indieningTitel(a, casus, vormen, [a, b])).toBe('Bezwaar voorbeeldvergunning');
  });
});

describe('ingevuld', () => {
  it('fills a text of the UI spec with the values of the form', () => {
    expect(ingevuld('U vraagt een vergunning aan voor {jaar} bij {orgaan}.', { jaar: 2028, orgaan: 'het bestuursorgaan' })).toBe(
      'U vraagt een vergunning aan voor 2028 bij het bestuursorgaan.',
    );
    expect(ingevuld('Ingediend op {dag}.', { dag: '2026-10-13' })).toBe('Ingediend op 13 oktober 2026.');
    expect(ingevuld('Zonder iets in te vullen.', {})).toBe('Zonder iets in te vullen.');
  });

  it('gives nothing while a value it names is unknown, so the screen keeps its own sentence', () => {
    expect(ingevuld('Voor {jaar}.', {})).toBeUndefined();
    expect(ingevuld('Voor {jaar}.', { jaar: ' ' })).toBeUndefined();
    expect(ingevuld(undefined, { jaar: 2028 })).toBeUndefined();
    expect(ingevuld('', { jaar: 2028 })).toBeUndefined();
  });
});

describe('zichtbaar', () => {
  const voorwaarden = {
    tenaamstelling: { field: 'eigen_rekening', equals: false },
    toelichting: { field: 'tenaamstelling', equals: 'anders' },
  };

  it('shows a field while the field its condition names holds the value it names', () => {
    expect(zichtbaar('tenaamstelling', voorwaarden, { eigen_rekening: false })).toBe(true);
    expect(zichtbaar('tenaamstelling', voorwaarden, { eigen_rekening: true })).toBe(false);
    // Not yet answered is no answer of `false`.
    expect(zichtbaar('tenaamstelling', voorwaarden, {})).toBe(false);
    // A field without a condition, or a UI spec without any, shows always.
    expect(zichtbaar('iban', voorwaarden, {})).toBe(true);
    expect(zichtbaar('tenaamstelling', undefined, {})).toBe(true);
  });

  it('shows a field only while the field its condition names shows itself', () => {
    expect(zichtbaar('toelichting', voorwaarden, { eigen_rekening: false, tenaamstelling: 'anders' })).toBe(true);
    expect(zichtbaar('toelichting', voorwaarden, { eigen_rekening: true, tenaamstelling: 'anders' })).toBe(false);
    expect(zichtbaar('a', { a: { field: 'b', equals: 1 }, b: { field: 'a', equals: 1 } }, { a: 1, b: 1 })).toBe(false);
  });

  it('does not send a field the form does not show now, whatever it held', () => {
    const v: Indieningsvorm = { ...vorm, velden: [...vorm.velden, { naam: 'eigen_rekening', type: 'boolean' }, { naam: 'tenaamstelling', type: 'string' }] };
    const waarden = { wil_een_vergunning: true, eigen_rekening: true, tenaamstelling: 'P. Voorbeeld' };
    expect(aanvraagVelden(v, waarden, {}, voorwaarden)).toEqual({ wil_een_vergunning: true, eigen_rekening: true });
    expect(aanvraagVelden(v, { ...waarden, eigen_rekening: false }, {}, voorwaarden)).toEqual({ ...waarden, eigen_rekening: false });
    // Without conditions, as before.
    expect(aanvraagVelden(v, waarden)).toEqual(waarden);
  });
});

describe('controlemeldingen', () => {
  // A made-up check: a rule says whether a member number is known.
  const controles: Vormen['controles'] = {
    lidnummer: {
      from: 'regeling_x#4#lidnummer_bekend',
      messages: {
        true: { tone: 'success', text: 'Lidnummer {lidnummer} is bekend bij {vereniging}.' },
        false: { tone: 'warning', text: 'Dit lidnummer kennen we niet.' },
        '3': { tone: 'error', text: 'Drie.' },
      },
      pending: 'We gaan {lidnummer} na.',
    },
  };
  const gerekend = (lidnummer: unknown, waarde: unknown) => ({
    velden: { lidnummer },
    uitkomsten: { lidnummer: { bron: 'regeling_x#4#lidnummer_bekend', waarde } },
  });

  it('gives the message of the value the rule gave, with the values of the form in it', () => {
    const nu = { lidnummer: 'L-1' };
    expect(controlemeldingen(controles, nu, gerekend('L-1', true), { ...nu, vereniging: 'Club Y' })).toEqual({
      lidnummer: { toon: 'success', tekst: 'Lidnummer L-1 is bekend bij Club Y.' },
    });
    expect(controlemeldingen(controles, nu, gerekend('L-1', false))).toEqual({
      lidnummer: { toon: 'warning', tekst: 'Dit lidnummer kennen we niet.' },
    });
    // A number is its text; a field the text names without a value drops out.
    expect(controlemeldingen(controles, nu, gerekend('L-1', 3)).lidnummer?.toon).toBe('error');
    expect(controlemeldingen(controles, nu, gerekend('L-1', true)).lidnummer?.tekst).toBe('Lidnummer L-1 is bekend bij.');
  });

  it('shows nothing for an empty field or a value without a message', () => {
    expect(controlemeldingen(controles, {}, gerekend('L-1', true))).toEqual({});
    expect(controlemeldingen(controles, { lidnummer: '  ' }, gerekend('  ', true))).toEqual({});
    expect(controlemeldingen(controles, { lidnummer: 'L-1' }, gerekend('L-1', 'anders'))).toEqual({});
    expect(controlemeldingen(controles, { lidnummer: 'L-1' }, gerekend('L-1', { rij: 1 }))).toEqual({});
    expect(controlemeldingen(undefined, { lidnummer: 'L-1' }, gerekend('L-1', true))).toEqual({});
  });

  it('says it is pending while the rule gives nothing, or has not seen the value the field holds now', () => {
    const wacht = { lidnummer: { toon: 'info', tekst: 'We gaan L-2 na.' } };
    expect(controlemeldingen(controles, { lidnummer: 'L-2' })).toEqual(wacht);
    expect(controlemeldingen(controles, { lidnummer: 'L-2' }, gerekend('L-2', null))).toEqual(wacht);
    // Computed on the value before: not about this one.
    expect(controlemeldingen(controles, { lidnummer: 'L-2' }, gerekend('L-1', true))).toEqual(wacht);
    // Without `pending`, nothing until the rule says something.
    const zonder = { lidnummer: { ...controles.lidnummer!, pending: undefined } };
    expect(controlemeldingen(zonder, { lidnummer: 'L-2' }, gerekend('L-1', true))).toEqual({});
  });
});

describe('a prefill confirmed with a checkbox that starts checked (confirm_prefill.checked)', () => {
  // A made-up member number and the club it belongs to, both prefilled from a register.
  const metLid: Indieningsvorm = {
    ...vorm,
    velden: [
      { naam: 'lidnummer', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
      { naam: 'vereniging', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
      { naam: 'lid_bevestigd', type: 'boolean', mag_leeg: true, basis: 'voorbeeldwet#3' },
    ],
    systeem: {},
    verborgen: ['lid_bevestigd'],
    voorgevuld: { lidnummer: { waarde: 'L-1', bron: 'register#2#lidnummer' }, vereniging: { waarde: 'Club Y' } },
  };
  const spec = { lidnummer: { label: 'Klopt: {lidnummer}', with: ['vereniging'], as: 'lid_bevestigd', checked: true } };

  it('starts checked, with the prefill in the fields it confirms', () => {
    expect(voorgevuldeWaarden(metLid, {}, spec)).toEqual({ lidnummer: 'L-1', vereniging: 'Club Y', lid_bevestigd: true });
    // Without `checked` it starts unchecked and the inputs empty, as before.
    const { checked: _, ...uit } = spec.lidnummer;
    expect(voorgevuldeWaarden(metLid, {}, { lidnummer: uit })).toEqual({});
    // Without a prefill there is nothing to confirm: no checkbox, an empty field.
    expect(voorgevuldeWaarden({ ...metLid, voorgevuld: {} }, {}, spec)).toEqual({});
  });

  it('shows the checkbox alone while checked, and unchecked the inputs holding the prefill, the field required', () => {
    const waarden = voorgevuldeWaarden(metLid, {}, spec);
    const velden = (w: Record<string, unknown>) =>
      aanvraagformulier(metLid, {}, null, [], {}, [], new Set(), { spec, waarden: w }).invullen.map((v) => [v.veld.naam, !!v.verplicht, w[v.veld.naam] ?? null]);
    expect(velden(waarden)).toEqual([['lid_bevestigd', false, true]]);
    expect(aanvraagVelden(metLid, waarden, {}, {}, spec)).toEqual({ lidnummer: 'L-1', vereniging: 'Club Y', lid_bevestigd: true });
    const uit = { ...waarden, lid_bevestigd: false };
    expect(velden(uit)).toEqual([
      ['lid_bevestigd', false, false],
      ['lidnummer', true, 'L-1'],
      ['vereniging', false, 'Club Y'],
    ]);
    // What the applicant changes is what goes in, with the confirmation as no.
    expect(aanvraagVelden(metLid, { ...uit, lidnummer: 'L-2' }, {}, {}, spec)).toEqual({ lidnummer: 'L-2', vereniging: 'Club Y', lid_bevestigd: false });
  });
});

describe('bekendeLijsten', () => {
  // Made-up prefills of a register and what the system fills, in the order of the UI spec.
  const veld = (naam: string, groep: string, aanpasbaar: boolean): Formulierveld => ({
    veld: { naam, type: 'string', basis: 'voorbeeldwet#3' },
    label: naam,
    help: '',
    groep,
    systeem: { waarde: 'x', herkomst: '', ...(aanpasbaar ? { aanpasbaar: true } : {}) },
  });
  const velden = [
    veld('nummer', '', false),
    veld('lidnummer', 'Lid', true),
    veld('adres', '', true),
    veld('plaats', 'Woonplaats', true),
    veld('vereniging', 'Lid', true),
    veld('datum', '', false),
  ];
  const vorm = (l: ReturnType<typeof bekendeLijsten>) =>
    l.map((g) => [g.titel, g.velden.map((r) => `${r.veld.veld.naam}${r.aanpassen ? `[${r.aanpassen.join(',')}]` : ''}`)]);

  it('makes a list per group in the order of the fields, the fields without a group in one, each prefill with its own button', () => {
    expect(vorm(bekendeLijsten(velden))).toEqual([
      ['', ['nummer', 'adres[adres]', 'datum']],
      ['Lid', ['lidnummer[lidnummer]', 'vereniging[vereniging]']],
      ['Woonplaats', ['plaats[plaats]']],
    ]);
  });

  it('puts a set changed together where its first field stands, with one button for all of it', () => {
    expect(vorm(bekendeLijsten(velden, { plaats: ['lidnummer', 'adres'] }))).toEqual([
      ['', ['nummer', 'datum']],
      ['Lid', ['lidnummer[lidnummer,adres,plaats]', 'adres', 'plaats', 'vereniging[vereniging]']],
    ]);
    // A field the form does not show as a prefill to change is no part of a set.
    expect(vorm(bekendeLijsten(velden, { lidnummer: ['nummer'] }))[1]).toEqual(['Lid', ['lidnummer[lidnummer]', 'vereniging[vereniging]']]);
  });
});

describe('onbeantwoord', () => {
  const vraag = (naam: string, erbij: Partial<Formulierveld> = {}): Formulierveld =>
    ({ ...schermveld({ naam, type: 'boolean', mag_leeg: false, basis: 'wet#1' }, { [naam]: { widget: 'choice' } }), ...erbij }) as Formulierveld;

  it('holds a required question with yes and no against the form until it has an answer', () => {
    expect(onbeantwoord([vraag('partner')], {})).toEqual({ partner: 'Kies ja of nee' });
    expect(onbeantwoord([vraag('partner')], { partner: false })).toEqual({});
  });

  it('holds nothing against a question the system fills, which the applicant cannot answer', () => {
    expect(onbeantwoord([vraag('partner', { systeem: { waarde: undefined, herkomst: 'Uit de basisregistratie.' } })], {})).toEqual({});
  });
});

// A fictional invulhulp of two screens, as the kern gives it: the first
// executes `voorbeeldregeling#1` (a yes-or-no in, two outputs out), the
// second is the form of the submission of `voorbeeldwet#2`, whose field
// `vraagt_kaart` takes an output of the first.
import type { Vormen } from 'regelrecht-frontend-regelhet/src/gedeeld/types';
import type { Invulhulp } from './invulhulp';

export const HULP: Invulhulp = {
  id: 'HULP',
  titel: 'Kom ik in aanmerking?',
  aanhef: 'We bewaren niets.',
  schermen: [
    {
      id: 'vragen',
      titel: 'Uw situatie',
      artikel: 'voorbeeldregeling#1',
      velden: [{ naam: 'kan_lopen', type: 'boolean', mag_leeg: false, basis: 'voorbeeldregeling#1' }],
      uitvoer: [
        { naam: 'komt_in_aanmerking', type: 'boolean' },
        { naam: 'reden', type: 'string' },
      ],
    },
    {
      id: 'aanvraag',
      titel: 'Uw aanvraag',
      indiening: 'voorbeeldwet#2',
      koppelingen: { vraagt_kaart: 'voorbeeldregeling#1#komt_in_aanmerking' },
      velden: [
        { naam: 'vraagt_kaart', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#2' },
        { naam: 'adres', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#2' },
      ],
    },
  ],
};

export const VORMEN = {
  indieningen: {
    'voorbeeldwet#2': {
      soort: 'AANVRAAG',
      basis: 'voorbeeldwet#2',
      velden: HULP.schermen[1]?.velden ?? [],
      besluit: 'voorbeeldwet#2',
      cel: 'voorbeeldloket',
      systeem: {},
      verborgen: [],
    },
  },
  besluiten: {},
  teksten: {
    kan_lopen: { on_form: { 'voorbeeldregeling#1': { label: 'Kunt u lopen?' } } },
    komt_in_aanmerking: { on_form: { 'voorbeeldregeling#1': { label: 'Kaart', when_true: 'U komt in aanmerking', when_false: 'U komt niet in aanmerking' } } },
    vraagt_kaart: { label: 'Ik vraag een kaart aan' },
  },
  volgorde: [],
  invulhulpen: [HULP],
} as unknown as Vormen & { invulhulpen: Invulhulp[] };

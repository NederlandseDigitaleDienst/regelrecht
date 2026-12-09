// The simulated DigiD of the citizens' build: pick a test citizen or type a
// name and a number, and the screen logs in by number and name only. The
// server checks the number; the screen shows its reason when it refuses.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import { ApiError } from '@regelrecht/frontend-shared';
import { submit, submitButton } from '../testondersteuning/formulier';
import DigidSimulatieView from './DigidSimulatieView.vue';

/** Records each login; the answer comes from `antwoord`, outside the spy. */
const digid = vi.fn<(bsn: string, naam: string) => void>();
const inlogstap = vi.fn<(gebruikersnaam: string, wachtwoord: string) => void>();
let antwoord: () => Promise<Response> = async () => new Response('{}');

const BSN = { claim: 'bsn', label: 'BSN', soort: 'bsn', cijfers: 9 };
const KVK = { claim: 'kvk_nummer', label: 'KvK-nummer', soort: 'kvk', cijfers: 8 };
const BURGERS = [
  { soort: 'burger', sub: 'burger-999990032', rollen: ['regelhet-burger'], identiteit: '999990032', naam: 'Anna Voorbeeld' },
  { soort: 'burger', sub: 'burger-999990020', rollen: ['regelhet-burger'], identiteit: '999990020', naam: 'Bram Proef' },
];
const BEDRIJVEN = [
  { soort: 'burger', sub: 'bedrijf-99990011', rollen: ['regelhet-burger'], identiteit: '99990011', label: 'KvK-nummer', naam: 'Bakkerij De Wilg' },
];
const STAP = { cel: 'dienst', cel_naam: 'Erkende dienst', dienst: 'urn:x', wachtwoord: 'welkom', gebruikersnamen: ['bakker', 'kapper'] };
/** What the server says the case asks, per test. */
let simulatie: { identiteit: object; inlogstap: object | null } = { identiteit: BSN, inlogstap: null };
let personen: object[] = BURGERS;

vi.mock('./api', () => ({
  inloggenApi: {
    simulatie: async () => simulatie,
    testpersonen: async () => personen,
    digid: (bsn: string, naam: string) => {
      digid(bsn, naam);
      return antwoord();
    },
    inlogstap: (g: string, w: string) => {
      inlogstap(g, w);
      return antwoord();
    },
    testlogin: vi.fn(),
  },
}));

async function toon() {
  const leeg = { render: () => null };
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/toegang', component: DigidSimulatieView },
      { path: '/burger', component: leeg },
    ],
  });
  await router.push('/toegang');
  const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
  await flushPromises();
  return { w, router };
}

const veld = (w: Awaited<ReturnType<typeof toon>>['w'], label: string) =>
  w.findAll('nldd-form-field').find((f) => f.attributes('label') === label)!.find('nldd-text-field');

beforeEach(() => {
  digid.mockReset();
  inlogstap.mockReset();
  antwoord = async () => new Response('{}');
  simulatie = { identiteit: BSN, inlogstap: null };
  personen = BURGERS;
});

describe('the simulated DigiD', () => {
  it('never switches a button off, and asks a name and a number before it logs in', async () => {
    const { w } = await toon();
    expect(w.findAll('nldd-button[disabled]')).toHaveLength(0);
    expect(veld(w, 'Naam').attributes('required')).toBeDefined();
    expect(veld(w, 'BSN').attributes('required')).toBeDefined();
    expect(w.find('nldd-validation-item[id="digid-nummer-cijfers"]').attributes('match')).toBe('^[0-9]{9}$');
    expect(submitButton(w, 'Inloggen').element.closest('nldd-form')).not.toBeNull();
  });

  it('says it is a simulation, not DigiD', async () => {
    const { w } = await toon();
    expect(w.find('nldd-top-title-bar').attributes('text')).toBe('Gesimuleerde DigiD');
    expect(w.find('nldd-banner').attributes('text')).toBe('Dit is een simulatie, geen echte DigiD');
  });

  it('logs in as a test citizen picked from the list, by number and name', async () => {
    const { w, router } = await toon();
    const opties = w.findAll('option').map((o) => o.text());
    expect(opties).toEqual(['Anna Voorbeeld, BSN 999990032', 'Bram Proef, BSN 999990020']);
    await w.find('select').setValue('999990020');
    await submit(w, 'Inloggen als deze testpersoon');
    expect(digid).toHaveBeenCalledWith('999990020', 'Bram Proef');
    expect(router.currentRoute.value.path).toBe('/burger');
  });

  it('logs in with a name and a number typed in', async () => {
    const { w, router } = await toon();
    await veld(w, 'Naam').trigger('input', { detail: { value: 'Chris Testpersoon' } });
    await veld(w, 'BSN').trigger('input', { detail: { value: '999990044' } });
    await submit(w, 'Inloggen');
    expect(digid).toHaveBeenCalledWith('999990044', 'Chris Testpersoon');
    expect(router.currentRoute.value.path).toBe('/burger');
  });

  it("shows the server's reason for a number it refuses at the field, and stays", async () => {
    antwoord = async () => {
      throw new ApiError('x', { status: 400, body: JSON.stringify({ fout: 'Dit BSN haalt de elfproef niet. Kijk de cijfers na.' }) });
    };
    const { w, router } = await toon();
    await veld(w, 'BSN').trigger('input', { detail: { value: '999990033' } });
    await submit(w, 'Inloggen');
    // The reason stands at the field it is about, which the form marks invalid.
    const bsn = veld(w, 'BSN');
    const item = w.find(`nldd-validation-item[id="${bsn.attributes('unmet')}"]`);
    expect(item.text()).toBe('Dit BSN haalt de elfproef niet. Kijk de cijfers na.');
    expect(bsn.attributes('invalid')).toBeDefined();
    expect(w.find('nldd-banner[variant="critical"]').exists()).toBe(false);
    expect(router.currentRoute.value.path).toBe('/toegang');
  });

  it('puts a failure of the server below the forms, not at a field it says nothing about', async () => {
    antwoord = async () => {
      throw new ApiError('x', { status: 503, body: '' });
    };
    const { w } = await toon();
    await veld(w, 'Naam').trigger('input', { detail: { value: 'Chris Testpersoon' } });
    await veld(w, 'BSN').trigger('input', { detail: { value: '999990044' } });
    await submit(w, 'Inloggen');
    expect(veld(w, 'BSN').attributes('unmet')).toBeUndefined();
    expect(veld(w, 'BSN').attributes('invalid')).toBeUndefined();
    expect(w.find('nldd-inline-dialog[icon-color="critical"]').attributes('text')).toBe('Inloggen lukt nu niet');
  });
});

describe('the simulated eHerkenning of a case that logs in on a KvK number', () => {
  it('offers the test businesses of the case and logs in by KvK number', async () => {
    simulatie = { identiteit: KVK, inlogstap: null };
    personen = BEDRIJVEN;
    const { w, router } = await toon();
    expect(w.find('nldd-top-title-bar').attributes('text')).toBe('Gesimuleerde eHerkenning');
    expect(w.findAll('option').map((o) => o.text())).toEqual(['Bakkerij De Wilg, KvK-nummer 99990011']);
    await submit(w, 'Inloggen als dit testbedrijf');
    expect(digid).toHaveBeenCalledWith('99990011', 'Bakkerij De Wilg');
    expect(router.currentRoute.value.path).toBe('/burger');
  });

  it('asks for a KvK number of eight digits when one is typed in', async () => {
    simulatie = { identiteit: KVK, inlogstap: null };
    personen = [];
    const { w } = await toon();
    const nummer = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'KvK-nummer')!;
    expect(nummer.find('nldd-text-field').attributes('maxlength')).toBe('8');
    await veld(w, 'Naam').trigger('input', { detail: { value: 'Bloemist' } });
    await nummer.find('nldd-text-field').trigger('input', { detail: { value: '90123456' } });
    await submit(w, 'Inloggen');
    expect(digid).toHaveBeenCalledWith('90123456', 'Bloemist');
  });

  it('logs in with a user name of the login step and its password', async () => {
    simulatie = { identiteit: KVK, inlogstap: STAP };
    personen = [];
    const { w, router } = await toon();
    expect(w.find('nldd-banner').attributes('supporting-text')).toContain('welkom');
    expect(w.findAll('option').map((o) => o.text())).toEqual(['bakker', 'kapper']);
    await w.find('select').setValue('kapper');
    await w.find('nldd-password-field').trigger('input', { detail: { value: 'welkom' } });
    await submit(w, 'Inloggen');
    expect(inlogstap).toHaveBeenCalledWith('kapper', 'welkom');
    expect(digid).not.toHaveBeenCalled();
    expect(router.currentRoute.value.path).toBe('/burger');
  });
});

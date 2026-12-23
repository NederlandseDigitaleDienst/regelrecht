import { beforeEach, describe, expect, it, vi } from 'vitest';
import { lawValidity, validityNotice } from './lawValidity';
import { apiFetchJson } from '../lib/apiFetch';

vi.mock('../lib/apiFetch', () => ({ apiFetchJson: vi.fn() }));
const fetchJson = vi.mocked(apiFetchJson);

// Braces: a returned mock would run as the teardown.
beforeEach(() => { fetchJson.mockReset(); });

describe('lawValidity', () => {
  const past = { bwb_id: 'BWBR0000001', valid_to: '2017-12-31' };

  it('takes the date of repeal from BWB for a file whose last day has passed', async () => {
    const answer = { status: 'ended', last_day: '2017-12-31', repealed_on: '2018-04-14' };
    fetchJson.mockResolvedValue(answer);
    expect(await lawValidity(past)).toEqual(answer);
  });

  it('keeps to the file when BWB does not confirm the end', async () => {
    fetchJson.mockRejectedValue(new Error('502'));
    expect(await lawValidity(past)).toEqual({ status: 'ended', last_day: '2017-12-31' });
  });
});

describe('validityNotice', () => {
  const TODAY = '2026-12-22';

  it.each([
    // The first day without force, which BWB gives when a repeal reaches back.
    [{ last_day: '2006-12-31', repealed_on: '2007-04-14' }, '14 april 2007'],
    [{ last_day: '2025-12-31' }, '1 januari 2026'],
  ])('says from which day an ended regelwerk has lapsed: %o', (ended, date) => {
    expect(validityNotice({ status: 'ended', ...ended }, TODAY)).toEqual({
      ended: true,
      text: `Vervallen per ${date}`,
      bannerText: `Regeling vervallen per ${date}`,
      inList: true,
    });
  });

  it('says that it has lapsed when no date is known', () => {
    expect(validityNotice({ status: 'ended', last_day: null }, TODAY)?.bannerText).toBe('Regeling vervallen');
  });

  it.each([
    ['2027-12-22', true],
    ['2027-12-23', false],
  ])('puts an end to come after %s in the list: %s', (last_day, inList) => {
    expect(validityNotice({ status: 'in_force', last_day }, TODAY)).toMatchObject({ ended: false, inList });
  });

  it('names the day an end to come takes effect', () => {
    expect(validityNotice({ status: 'in_force', last_day: '2027-03-31' }, TODAY)?.text)
      .toBe('Vervalt per 1 april 2027');
  });

  it('turns an end to come into an end once the last day has passed', () => {
    expect(validityNotice({ status: 'in_force', last_day: '2026-12-21' }, TODAY)?.text)
      .toBe('Vervallen per 22 december 2026');
  });

  it('says nothing about the rest', () => {
    expect(validityNotice(undefined, TODAY)).toBeNull();
    expect(validityNotice({ status: 'in_force' }, TODAY)).toBeNull();
    expect(validityNotice({ status: 'not_yet_in_force' }, TODAY)).toBeNull();
    expect(validityNotice({ status: 'unknown' }, TODAY)).toBeNull();
  });
});

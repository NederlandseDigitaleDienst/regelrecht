// Whether the citizen's web transport tells "not logged in" from an outage.
import { ApiError } from '@regelrecht/frontend-shared';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const haal = vi.fn();
vi.mock('../../gedeeld/sessie', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../gedeeld/sessie')>()),
  cookieSessie: { haal: (pad: string) => haal(pad) },
}));

const { vervoer } = await import('./cookie');

describe('toegang', () => {
  beforeEach(() => haal.mockReset());

  it('does not ask who is in without a session', async () => {
    haal.mockResolvedValueOnce({ authenticated: false });
    expect(await vervoer.toegang()).toEqual({ binnen: false, naam: null });
    expect(haal).toHaveBeenCalledTimes(1);
  });

  it('lets a citizen with a session in, under their name', async () => {
    haal.mockResolvedValueOnce({ authenticated: true }).mockResolvedValueOnce({ sub: 's', naam: 'Test Burger', burger: true, rollen: [] });
    expect(await vervoer.toegang()).toEqual({ binnen: true, naam: 'Test Burger' });
  });

  it('takes a 401 for not logged in, and anything else for an outage', async () => {
    haal.mockResolvedValueOnce({ authenticated: true }).mockRejectedValueOnce(new ApiError('niet ingelogd', { status: 401 }));
    expect(await vervoer.toegang()).toEqual({ binnen: false, naam: null });
    haal.mockRejectedValueOnce(new ApiError('', { status: 503 }));
    const storing = await vervoer.toegang();
    expect(storing.binnen).toBe(false);
    expect(storing.storing).toBeTruthy();
  });
});

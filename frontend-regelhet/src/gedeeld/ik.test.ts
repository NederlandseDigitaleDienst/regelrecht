import { beforeEach, describe, expect, it, vi } from 'vitest';

const ik = vi.fn();
const status = vi.fn(async () => ({ authenticated: true }));
vi.mock('./api', () => ({ gedeeldApi: { status: () => status(), ik: () => ik() } }));

const wie = { sub: 'a', naam: 'Anna', rollen: [] };

describe('laadIk', () => {
  it('does not ask who is logged in without a session, which the server would answer with 401', async () => {
    vi.resetModules();
    ik.mockReset();
    status.mockResolvedValueOnce({ authenticated: false });
    const { laadIk, geenToegang } = await import('./ik');
    expect(await laadIk()).toBeNull();
    expect(ik).not.toHaveBeenCalled();
    expect(geenToegang.value).toBeNull();
  });

  beforeEach(() => {
    vi.resetModules();
    ik.mockReset();
  });

  it('asks again after a server failure, rather than keeping it as "nobody logged in"', async () => {
    const { laadIk, geenToegang } = await import('./ik');
    ik.mockRejectedValueOnce(new Error('netwerk weg')).mockResolvedValueOnce(wie);
    expect(await laadIk()).toBeNull();
    expect(geenToegang.value?.soort).toBe('storing');
    expect(await laadIk()).toEqual(wie);
    expect(ik).toHaveBeenCalledTimes(2);
  });

  it('keeps a newer question when an older one fails late', async () => {
    const { laadIk } = await import('./ik');
    let faal: (e: unknown) => void = () => {};
    ik.mockReturnValueOnce(new Promise((_, reject) => (faal = reject))).mockResolvedValueOnce(wie);
    const oud = laadIk();
    const nieuw = laadIk(true);
    faal(new Error('netwerk weg'));
    await oud;
    expect(await nieuw).toEqual(wie);
    // The newer answer stays cached: no third question.
    expect(await laadIk()).toEqual(wie);
    expect(ik).toHaveBeenCalledTimes(2);
  });
});

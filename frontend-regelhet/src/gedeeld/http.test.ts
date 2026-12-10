// @vitest-environment node
// What a screen shows when a call fails: the server's reason, or a short line
// in its place, never the body of a page the platform put in front of it.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '@regelrecht/frontend-shared';
import { foutTekst } from './http';
import { NIET_BEREIKBAAR, TE_DRUK, TE_LANG, cookieSessie, koppelingTekst, reden } from './sessie';

const PAGINA = '<!DOCTYPE html><html><head><title>503 Service Unavailable</title></head><body><h1>Service Unavailable</h1></body></html>';

afterEach(() => vi.unstubAllGlobals());

describe('the message of a failed call', () => {
  it("is the server's own reason when it gives one", () => {
    expect(reden(JSON.stringify({ fout: 'Een BSN bestaat uit negen cijfers.' }), 400)).toBe('Een BSN bestaat uit negen cijfers.');
  });

  it('is a short line for a page of the platform, never its body', () => {
    for (const status of [502, 503, undefined]) {
      expect(reden(PAGINA, status)).toBe(NIET_BEREIKBAAR);
    }
    expect(NIET_BEREIKBAAR).toContain('blijft staan');
  });

  it('says the server is too busy when it refuses with a reason of its own (503)', () => {
    const vol = JSON.stringify({ fout: 'the server is computing as much as it may at once; try again in a moment' });
    expect(reden(vol, 503)).toBe(TE_DRUK);
    expect(TE_DRUK).toContain('blijft staan');
  });

  it('names the linked server that did not answer (503) or refused (502), not the server itself', () => {
    const elders = JSON.stringify({
      fout: "the server of 'keuringsdienst' does not answer; nothing was recorded, try again later",
      koppeling: { cel: 'keuringsdienst', cel_naam: 'Keuringsdienst Voorbeeld' },
    });
    const tekst = reden(elders, 503);
    expect(tekst).toBe(koppelingTekst('Keuringsdienst Voorbeeld', 503));
    expect(tekst).toContain('De server van Keuringsdienst Voorbeeld is op dit moment niet bereikbaar');
    expect(tekst).toContain('niets vastgelegd');
    expect(tekst).not.toBe(TE_DRUK);
    expect(reden(elders, 502)).toContain('weigerde een vraag van deze server');
    expect(foutTekst(new ApiError(tekst, { status: 503, body: elders }))).toBe(tekst);
  });

  it('says the server took too long when the platform stopped waiting (504)', () => {
    expect(reden(PAGINA, 504)).toBe(TE_LANG);
    expect(reden('', 504)).toBe(TE_LANG);
  });

  it('breaks a call off on its signal', async () => {
    const fetch = vi.fn(async (_url: string, init?: RequestInit) => {
      expect(init?.signal?.aborted).toBe(true);
      throw new DOMException('The operation was aborted.', 'AbortError');
    });
    vi.stubGlobal('fetch', fetch);
    const afbreken = new AbortController();
    afbreken.abort();
    const fout = await cookieSessie.stuur('POST', '/api/backoffice/voorvertoning', {}, undefined, afbreken.signal).catch((e: unknown) => e);
    expect(fetch).toHaveBeenCalledOnce();
    // Not a server that cannot be reached: the screen broke it off itself.
    expect((fout as DOMException).name).toBe('AbortError');
  });

  it('names the status of a refusal without a reason, not its text', () => {
    const tekst = reden('Failed to deserialize the JSON body into the target type', 422);
    expect(tekst).toContain('422');
    expect(tekst).not.toContain('deserialize');
  });

  it('comes from the cookie session for every kind of failure', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(PAGINA, { status: 503, headers: { 'content-type': 'text/html' } })));
    const fout = await cookieSessie.stuur('POST', '/api/indieningen', {}).catch((e: unknown) => e);
    expect(foutTekst(fout)).toBe(NIET_BEREIKBAAR);

    vi.stubGlobal('fetch', vi.fn(async () => Promise.reject(new TypeError('Failed to fetch'))));
    const weg = await cookieSessie.haal('/api/dossier').catch((e: unknown) => e);
    expect(foutTekst(weg)).toBe(NIET_BEREIKBAAR);
  });

  it('reads a 200 that is a page of the platform as unreachable, not as its parse error', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(PAGINA, { status: 200, headers: { 'content-type': 'text/html' } })));
    const fout = await cookieSessie.haal('/api/dossier').catch((e: unknown) => e);
    expect(foutTekst(fout)).toBe(NIET_BEREIKBAAR);
  });

  it('leaves an error of the code itself as it is', () => {
    expect(foutTekst(new TypeError("Cannot read properties of undefined (reading 'x')"))).toContain('undefined');
  });

  it('is never the raw body, also for an error made outside the session', () => {
    expect(foutTekst(new ApiError(PAGINA, { status: 503, body: PAGINA }))).toBe(NIET_BEREIKBAAR);
    // An error the app's core made has a message and no body.
    expect(foutTekst(new ApiError('Deze app is nog niet geactiveerd.', { status: 401 }))).toBe('Deze app is nog niet geactiveerd.');
  });
});

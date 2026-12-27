/**
 * The engine of the image and an engine release, both as real WASM, through
 * the module the editor uses. Mocked modules miss an error at start-up.
 *
 * Requires the WASM engine (`just wasm-build`) and the releases
 * (`just wasm-releases`).
 */
import { test, expect } from '@playwright/test';

const RELEASE = 'engine-v0.3.0';

const rulework = (id, schema) => `
$schema: https://raw.githubusercontent.com/MinBZK/regelrecht/refs/heads/main/schema/${schema}/schema.json
$id: ${id}
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
url: https://example.test/${id}
articles:
  - number: '1'
    text: De bijdrage bedraagt drie euro.
    url: https://example.test/${id}#1
    machine_readable:
      execution:
        output:
          - name: bijdrage
            type: number
        actions:
          - output: bijdrage
            value: 3
`;

test('a release starts beside the engine of the image, on first use and with laws of its own', async ({ page }) => {
  const fetched = [];
  page.on('request', (request) => {
    const { pathname } = new URL(request.url());
    if (pathname.startsWith('/wasm/')) fetched.push(pathname);
  });
  // Any page of the dev server will do; the module is loaded by hand.
  await page.route('**/leeg', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html>' }));
  await page.goto('/leeg');

  const main = await page.evaluate(async (yaml) => {
    const { useEngine } = await import('/src/composables/useEngine.ts');
    await useEngine().loadLawYaml(yaml, 'nieuwe_wet');
    const engine = await useEngine().initEngine();
    return { version: engine.version(), result: engine.executeWithTrace('nieuwe_wet', 'bijdrage', {}, '2025-06-01') };
  }, rulework('nieuwe_wet', 'v0.10.0'));
  expect(main.result.outputs.bijdrage).toBe(3);
  expect(fetched).toEqual(['/wasm/pkg/regelrecht_engine.js', '/wasm/pkg/regelrecht_engine_bg.wasm']);

  const release = await page.evaluate(async ([tag, old, recent]) => {
    const { useEngine } = await import('/src/composables/useEngine.ts');
    const { initEngine, loadLawYaml } = useEngine();
    await loadLawYaml(old, 'oude_wet', null, [], tag);
    const engine = await initEngine(tag);
    return {
      version: engine.version(),
      result: engine.executeWithTrace('oude_wet', 'bijdrage', {}, '2025-06-01'),
      laws: [engine.hasLaw('nieuwe_wet'), (await initEngine()).hasLaw('oude_wet')],
      refusal: await loadLawYaml(recent, 'nieuwe_wet', null, [], tag).then(() => null, (e) => e.error ?? String(e)),
    };
  }, [RELEASE, rulework('oude_wet', 'v0.8.25'), rulework('nieuwe_wet', 'v0.10.0')]);
  expect(release.version).toBe(RELEASE.replace('engine-v', ''));
  expect(release.version).not.toBe(main.version);
  expect(release.result.outputs.bijdrage).toBe(3);
  expect(release.laws).toEqual([false, false]);
  expect(release.refusal).toContain('0.10.0');
  expect(fetched.slice(2)).toEqual([`/wasm/${RELEASE}/regelrecht_engine.js`, `/wasm/${RELEASE}/regelrecht_engine_bg.wasm`]);
});

test('a text version too large for the release is not replaced by an older one', async ({ page }) => {
  await page.route('**/leeg', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html>' }));
  await page.goto('/leeg');
  const outcome = await page.evaluate(async ([tag, old]) => {
    const { useEngine } = await import('/src/composables/useEngine.ts');
    const { initEngine, loadLawYaml } = useEngine();
    const large = old.split('    machine_readable:')[0]
      .replace("valid_from: '2025-01-01'", "valid_from: '2026-01-01'")
      .replace('drie euro.', 'x'.repeat(1_100_000));
    await loadLawYaml(old, 'oude_wet', null, [large], tag);
    const engine = await initEngine(tag);
    const run = (date) => {
      try {
        return engine.executeWithTrace('oude_wet', 'bijdrage', {}, date).outputs.bijdrage;
      } catch (e) {
        return String(e.error ?? e);
      }
    };
    return [run('2025-06-01'), run('2026-06-01')];
  }, [RELEASE, rulework('oude_wet', 'v0.8.25')]);
  expect(outcome).toEqual([3, expect.stringContaining("Output 'bijdrage' not found")]);
});

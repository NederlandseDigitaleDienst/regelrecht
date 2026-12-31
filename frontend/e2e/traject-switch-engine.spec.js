/**
 * A switch of traject, on Home and in the open editor. The engines outlive the
 * editor view, so the next traject must not run on the regelwerken of the
 * previous one. The open regelwerk reads the same in both trajects.
 *
 * Requires the WASM engine (`just wasm-build`) and the releases
 * (`just wasm-releases`).
 */
import { test, expect } from '@playwright/test';
import { mockAuthedEditor, expectScenarioResult, TEST_TRAJECT_REF as A, TEST_TRAJECT_B_REF as B } from './helpers.js';
import { mockCorpusApi } from './helpers-corpus.js';

const FILE = 'bijdrage.feature';
const TITLE = 'De bijdrage volgt het tarief';

const rulework = (id, schema, execution) => `$schema: https://raw.githubusercontent.com/MinBZK/regelrecht/refs/heads/main/schema/${schema}/schema.json
$id: ${id}
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
url: https://example.test/${id}
articles:
  - number: '1'
    text: Een verzonnen artikel.
    url: https://example.test/${id}#1
    machine_readable:
      execution:
${execution}`;

const openLaw = (schema) => rulework('wet_bijdrage', schema, `        input:
          - name: tarief
            type: number
            source:
              regulation: wet_tarief
              output: tarief
        output:
          - name: bijdrage
            type: number
        actions:
          - output: bijdrage
            value: $tarief
`);

const dependency = (schema, value) => rulework('wet_tarief', schema, `        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: ${value}
`);

const scenario = (value) => `Feature: Bijdrage

  Scenario: ${TITLE}
    Given the calculation date is "2025-06-01"
    When I evaluate "bijdrage" of "wet_bijdrage"
    Then output "bijdrage" equals ${value}
`;

const navigate = (page, path) =>
  page.evaluate((to) => document.querySelector('#app').__vue_app__.config.globalProperties.$router.push(to), path);

/** Opens the regelwerk in traject A, where its scenario passes. */
async function openInA(page, schema) {
  await page.setViewportSize({ width: 1600, height: 900 });
  const corpus = new Map([
    ['wet_bijdrage', { content: openLaw(schema) }],
    ['wet_tarief', { content: dependency(schema, 3) }],
  ]);
  await mockCorpusApi(page, corpus, { id: 'wet_bijdrage', scenarioFilename: FILE }, scenario(3));
  await mockAuthedEditor(page);
  await page.goto(`/trajecten/${A}/editor/wet_bijdrage/1`);
  await expectScenarioResult(page, TITLE, 'Geslaagd');
}

/** The same regelwerken in traject B, with another tarief. */
async function mockInB(page, schema) {
  await page.route(`**/api/trajects/${B}/corpus/laws/wet_tarief/versions`, (route) =>
    route.fulfill({ json: [dependency(schema, 5)] }));
  await page.route(`**/api/trajects/${B}/corpus/laws/*/scenarios/${FILE}`, (route) =>
    route.fulfill({ contentType: 'text/plain; charset=utf-8', body: scenario(5) }));
}

for (const { engine, schema, via } of [
  { engine: 'the engine of the image', schema: 'v0.10.0', via: 'on Home' },
  { engine: 'an engine release', schema: 'v0.8.25', via: 'on Home' },
  { engine: 'the engine of the image', schema: 'v0.10.0', via: 'in the open editor' },
]) {
  test(`after a switch ${via}, ${engine} runs the regelwerken of the new traject`, async ({ page }) => {
    test.setTimeout(90_000);
    await openInA(page, schema);
    await mockInB(page, schema);

    if (via === 'on Home') {
      await navigate(page, `/trajecten/${A}`);
      await expect(page.locator('[data-testid="scenario-status-btn"]')).toHaveCount(0);
      await navigate(page, `/trajecten/${B}`);
    }
    await navigate(page, `/trajecten/${B}/editor/wet_bijdrage/1`);
    await expectScenarioResult(page, TITLE, 'Geslaagd', 15_000);
  });
}

for (const [name, path] of [['nothing is open', ''], ['the regelwerk is missing', '/wet_onbekend/1']]) {
  test(`back from a traject where ${name}, the regelwerk is in the engine again`, async ({ page }) => {
    test.setTimeout(90_000);
    await openInA(page, 'v0.10.0');
    await navigate(page, `/trajecten/${B}/editor${path}`);
    await expect(page).toHaveURL(new RegExp(`/${B}/editor${path}$`));
    await page.waitForTimeout(500); // past the pause before a changed regelwerk loads
    await page.goBack();
    await expectScenarioResult(page, TITLE, 'Geslaagd', 15_000);
  });
}

for (const via of ['tab', 'link']) test(`a ${via} followed while the new traject is still loading opens the copy of that traject`, async ({ page }) => {
  test.setTimeout(90_000);
  await page.addInitScript(([ref, tabs]) => {
    localStorage.setItem(`regelrecht-open-tabs:${ref}`, JSON.stringify(tabs));
    localStorage.setItem(`regelrecht-active-tab:${ref}`, JSON.stringify(tabs[1]));
  }, [B, ['wet_bijdrage', 'wet_traag'].map((lawId) => ({ lawId, articleNumber: '1' }))]);
  await openInA(page, 'v0.10.0');
  await mockInB(page, 'v0.10.0');
  // The tab that was active in B never finishes loading.
  const slow = page.waitForRequest(`**/api/trajects/${B}/corpus/laws/wet_traag`);
  await page.route(`**/api/trajects/${B}/corpus/laws/wet_traag`, () => {});

  await navigate(page, `/trajecten/${B}/editor`);
  await slow;
  if (via === 'tab') await page.locator('nldd-document-tab-bar-item[data-tab-key="wet_bijdrage:1"]').click();
  else await navigate(page, `/trajecten/${B}/editor/wet_bijdrage/1`);
  await expect(page).toHaveURL(new RegExp(`/${B}/editor/wet_bijdrage/1$`));
  await expectScenarioResult(page, TITLE, 'Geslaagd', 15_000);
});

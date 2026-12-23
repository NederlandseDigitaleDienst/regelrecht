import { test, expect } from '@playwright/test';
import { mockAuthedEditor, TEST_TRAJECT_REF } from './helpers.js';

// The traject library (Home inside a traject): "In dit traject" with its quick
// search, "Recent bekeken" next to it, and "Toevoegen aan traject" and "Haal
// uit dit traject" on an open rulework.

const OWN = { source_id: 'traject-eigen', source_name: 'Eigen traject-repo', source_priority: 0 };
const CENTRAL = { source_id: 'central', source_name: 'Centraal corpus', source_priority: 2 };

/** `n` ruleworks in the traject's own repository: "Wet 001" … */
function ownLaws(n) {
  return Array.from({ length: n }, (_, i) => {
    const nr = String(i + 1).padStart(3, '0');
    return { law_id: `wet_${nr}`, display_name: `Wet ${nr}`, ...OWN };
  });
}
const CENTRAL_LAW = { law_id: 'centrale_wet', display_name: 'Centrale wet', ...CENTRAL };

function lawYaml(law) {
  const bwbId = law.bwb_id ? `bwb_id: ${law.bwb_id}\n` : '';
  return `$id: ${law.law_id}\n${bwbId}regulatory_layer: WET\npublication_date: '2025-01-01'\nvalid_from: '2025-01-01'\nname: ${law.display_name}\narticles:\n  - number: '1'\n    text: De tekst van artikel 1.\n`;
}

/**
 * Serve a traject whose own repository holds `own`, next to one rulework from
 * the central corpus. `changed` are the ids changed on the branch (all of `own`
 * by default), `picked` the ids on the traject's list. Returns the ids a
 * promote call was made for, and the list as it stands. With `validity` the
 * central rulework has a BWB id, about which BWB gives that answer. A copy made
 * by a promote reads as removable. `statuses` overrides the answer per BWB id.
 */
async function mockTrajectLibrary(page, own, { changed = own.map((law) => law.law_id), picked = [], validity, statuses = {} } = {}) {
  await mockAuthedEditor(page);
  const catalog = [...own, { ...CENTRAL_LAW, ...(validity && { bwb_id: 'BWBR0000001' }) }];
  const promoted = [];
  const json = (body, headers = {}) => ({
    status: 200,
    contentType: 'application/json',
    headers,
    body: JSON.stringify(body),
  });
  const base = `/api/trajects/${TEST_TRAJECT_REF}`;
  await page.route('**/api/harvest/validity?*', (route) => {
    const bwbId = new URL(route.request().url()).searchParams.get('bwb_id');
    return route.fulfill(json(statuses[bwbId] ?? validity));
  });
  await page.route(`**${base}/**`, (route, request) => {
    const url = new URL(request.url());
    const path = url.pathname.slice(base.length);
    if (path === '/corpus/changed-laws') return route.fulfill(json(changed));
    if (path === '/laws') return route.fulfill(json(picked));
    const pick = path.match(/^\/laws\/([^/]+)$/);
    if (pick && request.method() === 'PUT') {
      if (!picked.includes(pick[1])) picked.push(pick[1]);
      return route.fulfill({ status: 201, body: '' });
    }
    if (pick && request.method() === 'DELETE') {
      picked.splice(0, picked.length, ...picked.filter((id) => id !== pick[1]));
      return route.fulfill({ status: 204, body: '' });
    }
    if (path === '/corpus/laws') {
      const ids = url.searchParams.get('ids');
      const laws = ids ? catalog.filter((law) => ids.split(',').includes(law.law_id)) : [];
      return route.fulfill(json(laws, { 'X-Total-Count': String(laws.length) }));
    }
    const promote = path.match(/^\/corpus\/laws\/([^/]+)\/promote$/);
    if (promote && request.method() === 'POST') {
      const law = catalog.find((l) => l.law_id === promote[1]);
      promoted.push(law.law_id);
      // From here on the rulework sits in the traject's own repository.
      Object.assign(law, OWN);
      changed.push(law.law_id);
      picked.push(law.law_id);
      return route.fulfill(json({}));
    }
    const removable = path.match(/^\/corpus\/laws\/([^/]+)\/removable$/);
    if (removable) return route.fulfill(json({ removable: promoted.includes(removable[1]) }));
    const body = path.match(/^\/corpus\/laws\/([^/]+)$/);
    if (body && request.method() === 'DELETE') {
      const at = catalog.findIndex((l) => l.law_id === body[1]);
      if (body[1] === CENTRAL_LAW.law_id) Object.assign(catalog[at], CENTRAL);
      else catalog.splice(at, 1);
      for (const list of [changed, picked]) list.splice(0, list.length, ...list.filter((id) => id !== body[1]));
      return route.fulfill({ status: 204, body: '' });
    }
    if (body) {
      const law = catalog.find((l) => l.law_id === body[1]);
      if (!law) return route.fulfill({ status: 404, body: '' });
      return route.fulfill({ status: 200, contentType: 'text/yaml', body: lawYaml(law) });
    }
    return route.fulfill(json([]));
  });
  // A fetch puts this rulework in the traject's own repository.
  await page.route(`**${base}/corpus/fetches`, (route) => route.fulfill({ ...json({ job_id: 'job-1' }), status: 202 }));
  let polls = 0;
  await page.route(`**${base}/corpus/fetches/job-1`, (route) => {
    if (polls++ === 0) return route.fulfill({ ...json({ status: 'waiting' }), status: 202 });
    catalog.push({ law_id: 'voorbeeldregeling', display_name: 'Voorbeeldregeling', ...OWN });
    promoted.push('voorbeeldregeling');
    changed.push('voorbeeldregeling');
    return route.fulfill({ ...json({ status: 'done', law_id: 'voorbeeldregeling' }), status: 201 });
  });
  return { promoted, picked };
}

/** What "Recent bekeken" holds for the traject, most recent first. */
async function seedRecent(page, laws) {
  await page.addInitScript(
    ([key, value]) => localStorage.setItem(key, value),
    [
      `regelrecht-recent-laws:${TEST_TRAJECT_REF}`,
      JSON.stringify(laws.map((law) => ({ law_id: law.law_id, name: law.display_name }))),
    ],
  );
}

const sectionRows = (page, key) => page.locator(`nldd-list-item[data-section="${key}"]`);
const filterField = (page) => page.locator('nldd-search-field[data-testid="traject-laws-filter"]');
const addButton = (page) => page.locator('nldd-icon-button[data-testid="add-open-law-to-traject"]');
const removeButton = (page) => page.locator('nldd-icon-button[data-testid="remove-open-law-from-traject"]');

test('the quick search finds a rulework folded away under "Toon alle"', async ({ page }) => {
  await mockTrajectLibrary(page, ownLaws(25));
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);

  await expect(sectionRows(page, 'traject')).toHaveCount(20);
  await expect(page.getByRole('button', { name: 'Toon alle 25' })).toBeVisible();

  await filterField(page).locator('input').fill('wet 023');
  await expect(sectionRows(page, 'traject')).toHaveCount(1);
  await expect(sectionRows(page, 'traject').first()).toContainText('Wet 023');
  await expect(page.getByText('1 regelwerk', { exact: true })).toBeVisible();

  await filterField(page).locator('input').fill('bestaat niet');
  await expect(sectionRows(page, 'traject')).toHaveCount(0);
  await expect(page.getByText('Geen regelwerken gevonden')).toBeVisible();

  await filterField(page).locator('input').fill('');
  await expect(sectionRows(page, 'traject')).toHaveCount(20);
  await expect(page.getByRole('button', { name: 'Toon alle 25' })).toBeVisible();
});

test('a short list has no quick search', async ({ page }) => {
  await mockTrajectLibrary(page, ownLaws(5));
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);

  await expect(sectionRows(page, 'traject')).toHaveCount(5);
  await expect(filterField(page)).toHaveCount(0);
});

test('"Recent bekeken" leaves out what "In dit traject" already lists', async ({ page }) => {
  const own = ownLaws(5);
  await mockTrajectLibrary(page, own);
  await seedRecent(page, [own[1], CENTRAL_LAW]);
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);

  await expect(sectionRows(page, 'traject')).toHaveCount(5);
  await expect(sectionRows(page, 'recent')).toHaveCount(1);
  await expect(sectionRows(page, 'recent').first()).toContainText('Centrale wet');

  // Opening a rulework of the traject leaves the list as it was.
  await sectionRows(page, 'traject').nth(3).click();
  await expect(page).toHaveURL(/\/corpus\/wet_004/);
  await expect(sectionRows(page, 'recent')).toHaveCount(1);
  await expect(sectionRows(page, 'recent').first()).toContainText('Centrale wet');
});

test('the menu of "Recent bekeken" brings the ruleworks of the traject back, and remembers it', async ({ page }) => {
  const own = ownLaws(5);
  await mockTrajectLibrary(page, own);
  await seedRecent(page, [own[1], CENTRAL_LAW, own[3]]);
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);
  await expect(sectionRows(page, 'recent')).toHaveCount(1);

  await page.locator('[data-testid="recent-options"]').click();
  const option = page.locator('[data-testid="recent-includes-traject"]');
  await expect(option).toBeVisible();
  await option.click();
  await expect(sectionRows(page, 'recent')).toHaveCount(3);

  await page.reload();
  await expect(sectionRows(page, 'recent')).toHaveCount(3);
});

test('an open rulework from the central corpus can be added to the traject', async ({ page }) => {
  const { promoted } = await mockTrajectLibrary(page, ownLaws(3));
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}/corpus/${CENTRAL_LAW.law_id}`);

  await expect(addButton(page)).toBeVisible();
  await addButton(page).click();

  await expect(addButton(page)).toHaveCount(0);
  expect(promoted).toEqual([CENTRAL_LAW.law_id]);
  await expect(sectionRows(page, 'traject')).toHaveCount(4);
  await expect(sectionRows(page, 'traject').filter({ hasText: 'Centrale wet' })).toHaveCount(1);
});

test('an ended rulework is added only after a yes, and its copy can go again', async ({ page }) => {
  const validity = { status: 'ended', last_day: '2017-12-31' };
  const { promoted, picked } = await mockTrajectLibrary(page, ownLaws(3), { validity });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}/corpus/${CENTRAL_LAW.law_id}`);

  const dialog = page.locator('[data-testid="ended-law-dialog"]');
  await addButton(page).click();
  await expect(dialog.getByText('Regeling vervallen per 1 januari 2018')).toBeVisible();
  await dialog.getByRole('button', { name: 'Annuleer' }).click();
  await expect(dialog.getByText(/nog wel toevoegen/)).toBeHidden();
  expect(promoted).toEqual([]);

  await addButton(page).click();
  await dialog.getByRole('button', { name: 'Toch toevoegen' }).click();
  await expect(sectionRows(page, 'traject')).toHaveCount(4);
  expect(promoted).toEqual([CENTRAL_LAW.law_id]);

  await removeButton(page).click();
  await expect(sectionRows(page, 'traject')).toHaveCount(3);
  await expect(addButton(page)).toBeVisible();
  expect(picked).toEqual([]);
});

test('the sheet asks too before it fetches an ended rulework', async ({ page }) => {
  await mockTrajectLibrary(page, ownLaws(3), { validity: { status: 'ended', last_day: '2025-12-31' } });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);
  await page.getByRole('button', { name: 'Nieuw' }).first().click();
  await page.getByRole('menuitem', { name: 'Regelwerk toevoegen' }).click();
  await page.getByRole('textbox', { name: 'Zoek een regelwerk' }).fill('BWBR0000001');
  const fetchButton = page.getByRole('button', { name: 'Ophalen naar traject' });
  await fetchButton.click();

  const dialog = page.locator('nldd-modal-dialog[text="Regeling vervallen per 1 januari 2026"]');
  await expect(dialog.getByText(/Je kunt BWBR0000001 nog wel toevoegen/)).toBeVisible();
  // Escape closes the question only, not the sheet below it.
  await page.keyboard.press('Escape');
  await expect(dialog.getByText(/nog wel toevoegen/)).toBeHidden();
  await expect(fetchButton).toBeEnabled();

  await fetchButton.click();
  await dialog.getByRole('button', { name: 'Toch toevoegen' }).click();
  await expect(page).toHaveURL(/\/corpus\/voorbeeldregeling/);
});

test('a fetched rulework opens in the traject, can be enriched from there, and can go again', async ({ page }) => {
  await mockTrajectLibrary(page, ownLaws(3), { validity: { status: 'in_force' } });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);
  await page.getByRole('button', { name: 'Nieuw' }).first().click();
  await page.getByRole('menuitem', { name: 'Regelwerk toevoegen' }).click();
  await page.getByRole('textbox', { name: 'Zoek een regelwerk' }).fill('BWBR0000001');
  await page.getByRole('button', { name: 'Ophalen naar traject' }).click();
  await expect(page.getByText('In de wachtrij voor ophalen…')).toBeVisible();

  await expect(page).toHaveURL(/\/corpus\/voorbeeldregeling/);
  await expect(sectionRows(page, 'traject')).toHaveCount(4);

  await page.locator('[data-testid="enrich-open-law"]').click();
  const sheet = page.locator('nldd-sheet[data-testid="enrich-sheet"]');
  await expect(sheet.getByText('VLAM (DeepSeek)')).toBeVisible();
  await expect(sheet.getByText('Claude', { exact: true })).toBeVisible();
  await sheet.getByRole('button', { name: 'Annuleer' }).click();

  await removeButton(page).click();
  await expect(page).not.toHaveURL(/voorbeeldregeling/);
  await expect(sectionRows(page, 'traject')).toHaveCount(3);
});

test('a rulework of the traject\'s own repository goes on the list without a copy', async ({ page }) => {
  const own = ownLaws(3);
  const { promoted, picked } = await mockTrajectLibrary(page, own, { changed: ['wet_001'] });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}/corpus/wet_002`);

  await expect(sectionRows(page, 'traject')).toHaveCount(1);
  await addButton(page).click();

  await expect(addButton(page)).toHaveCount(0);
  expect(promoted).toEqual([]);
  expect(picked).toEqual(['wet_002']);
  await expect(sectionRows(page, 'traject')).toHaveCount(2);
});

test('a picked rulework without changes can be taken off the list', async ({ page }) => {
  const { picked } = await mockTrajectLibrary(page, ownLaws(3), { changed: [], picked: ['wet_002'] });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}/corpus/wet_002`);

  await expect(sectionRows(page, 'traject')).toHaveCount(1);
  await removeButton(page).click();

  await expect(sectionRows(page, 'traject')).toHaveCount(0);
  await expect(page.getByText('Nog geen regelwerken in dit traject.')).toBeVisible();
  expect(picked).toEqual([]);
  await expect(addButton(page)).toBeVisible();
});

test('a changed rulework cannot be taken off the list', async ({ page }) => {
  await mockTrajectLibrary(page, ownLaws(3), { picked: ['wet_001'] });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}/corpus/wet_001`);

  await expect(page.locator('nldd-toolbar[accessible-label="Regelwerkacties"]')).toBeVisible();
  await expect(sectionRows(page, 'traject')).toHaveCount(3);
  await expect(addButton(page)).toHaveCount(0);
  await expect(removeButton(page)).toHaveCount(0);
});

test('a rulework that no longer applies is marked in the list and on the rulework', async ({ page }) => {
  const own = ownLaws(3).map((law, i) => ({ ...law, bwb_id: `BWBR000000${i + 1}` }));
  const statuses = {
    BWBR0000001: { status: 'ended', last_day: '2025-12-31', repealed_on: '2026-01-01' },
    BWBR0000002: { status: 'in_force', last_day: '2099-12-31' },
    BWBR0000003: { status: 'in_force' },
  };
  await mockTrajectLibrary(page, own, { statuses });
  await page.goto(`/trajecten/${TEST_TRAJECT_REF}`);
  const badges = page.locator('[data-testid="law-validity-badge"]');
  const banner = page.locator('[data-testid="law-validity-banner"]');

  // The answer arrives after the list, and the row says it to a screen reader.
  await expect(sectionRows(page, 'traject')).toHaveCount(3);
  await expect(page.getByRole('button', { name: 'Wet 001, Vervallen per 1 januari 2026' })).toBeVisible();
  await expect(badges).toHaveCount(1);
  await badges.first().hover();
  await expect(page.locator('nldd-tooltip [popover]:popover-open')).toHaveText(/Vervallen per 1 januari 2026/);

  await sectionRows(page, 'traject').first().click();
  await expect(banner).toContainText('Regeling vervallen per 1 januari 2026');

  // An end far away is said on the rulework only.
  await sectionRows(page, 'traject').nth(1).click();
  await expect(banner).toContainText('Vervalt per 1 januari 2100');

  await sectionRows(page, 'traject').nth(2).click();
  await expect(page).toHaveURL(/\/corpus\/wet_003/);
  await expect(banner).toHaveCount(0);
});

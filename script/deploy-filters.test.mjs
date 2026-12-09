// Pint het gedrag van deploy-filters vast tegen de echte cargo-graaf van deze
// workspace.
//
// Waarom tegen de echte graaf en niet tegen een verzonnen fixture: de fout die
// dit script uitbant was een lijst die wegdreef van de werkelijkheid. Een
// fixture zou meedrijven. Deze test rekent dezelfde graaf na die de CI gebruikt,
// dus een crate die van eigenaar wisselt komt hier boven water.
//
// De `try`/`catch` in het script vangt alleen gegooide fouten. De gevallen
// hieronder dekken juist de stille kant: een verkeerde `kind === 'dev'`-check of
// een verschoven `dirOf` gooit niets, maar levert `false` op voor een component
// die had moeten uitrollen. Dat is precies de klasse fouten waarvoor het script
// bestaat.

import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('./deploy-filters.mjs', import.meta.url));

import { COMPONENTS, componentsFor, prefixesFor, workspaceGraph } from './deploy-filters.mjs';

// Eén keer afleiden; `cargo metadata` is de duurste stap in dit bestand.
const graph = workspaceGraph();

const namesOf = (changed) => componentsFor(changed, graph);
const allComponents = Object.keys(COMPONENTS);

test('dirOf leidt het cratepad af, relatief en met slash', () => {
  assert.equal(graph.dirOf('regelrecht-auth'), 'packages/auth/');
  assert.equal(graph.dirOf('regelrecht-law-model'), 'packages/law-model/');
  assert.equal(graph.dirOf('regelrecht-editor-api'), 'packages/editor-api/');

  // Geen absoluut pad en geen achtergebleven Cargo.toml: daar zou `startsWith`
  // stilzwijgend nooit meer matchen.
  for (const name of graph.byName.keys()) {
    const dir = graph.dirOf(name);
    assert.ok(dir.startsWith('packages/'), `${name} gaf ${dir}`);
    assert.ok(dir.endsWith('/'), `${name} gaf ${dir}`);
    assert.ok(!dir.includes('Cargo.toml'), `${name} gaf ${dir}`);
  }
});

test('de closure van editor-api bevat de twee crates die eerder ontbraken', () => {
  const closure = graph.closure('regelrecht-editor-api');
  assert.ok(closure.has('regelrecht-auth'));
  assert.ok(closure.has('regelrecht-law-model'));

  // law-model zit er indirect in, via pipeline en corpus; shared hangt er weer
  // onder. Valt de recursie weg, dan blijft alleen de directe laag over.
  assert.ok(closure.has('regelrecht-shared'));
  assert.ok(closure.has('regelrecht-engine'));
});

test('een dev-dependency telt niet mee voor de closure', () => {
  // harvester heeft law-model uitsluitend als dev-dependency: die code zit niet
  // in de binary, dus een wijziging erin hoeft dit image niet te bouwen.
  const harvester = graph.closure('regelrecht-harvester');
  assert.ok(harvester.has('regelrecht-shared'));
  assert.ok(
    !harvester.has('regelrecht-law-model'),
    'law-model is een dev-dependency van harvester en hoort niet in de closure',
  );

  // corpus heeft engine alleen als dev-dependency.
  const corpus = graph.closure('regelrecht-corpus');
  assert.ok(corpus.has('regelrecht-law-model'));
  assert.ok(corpus.has('regelrecht-github'));
  assert.ok(
    !corpus.has('regelrecht-engine'),
    'engine is een dev-dependency van corpus en hoort niet in de closure',
  );
});

test('een wijziging in packages/auth laat de editor uitrollen', () => {
  // Het gat waarvoor dit script is geschreven. Zonder de graaf stond auth in
  // geen enkele filter en rolde er niets uit.
  const hit = namesOf(['packages/auth/src/oidc.rs']);
  assert.equal(hit.editor, true);
  assert.equal(hit.admin, true);

  // pipeline leunt niet op auth, dus de drie pipeline-images blijven staan.
  assert.equal(hit['pipeline-api'], false);
  assert.equal(hit['harvester-worker'], false);
  assert.equal(hit['enrich-worker'], false);
  assert.equal(hit.docs, false);
});

test('een wijziging in packages/law-model raakt alle crate-componenten', () => {
  const hit = namesOf(['packages/law-model/src/lib.rs']);
  assert.equal(hit.editor, true);
  assert.equal(hit.admin, true);
  assert.equal(hit['pipeline-api'], true);
  assert.equal(hit['harvester-worker'], true);
  assert.equal(hit['enrich-worker'], true);

  // docs bouwt sinds de landingspagina de engine als WASM in een eigen stage
  // (docs/Dockerfile), dus het hangt net als de demo aan de crate-graaf.
  assert.equal(hit.docs, true);

  // De componenten zonder Rust-image blijven er buiten.
  assert.equal(hit.grafana, false);
  assert.equal(hit.lawmaking, false);
});

test('een pad dat bij geen enkel component hoort levert niets op', () => {
  // tui en arch-extract zitten in geen enkele closure: het zijn crates zonder
  // image. Zou hier iets `true` worden, dan is de closure te ruim en zegt een
  // groene filter niets meer.
  for (const path of [
    'packages/tui/src/main.rs',
    'packages/arch-extract/src/lib.rs',
    'README.md',
    'REVIEW.md',
  ]) {
    const hit = namesOf([path]);
    const geraakt = allComponents.filter((name) => hit[name]);
    assert.deepEqual(geraakt, [], `${path} raakte ${geraakt.join(', ')}`);
  }
});

test('de handmatige paden buiten de graaf blijven werken', () => {
  assert.equal(namesOf(['docs/src/content/docs/index.md']).docs, true);
  assert.equal(namesOf(['docs/src/content/docs/index.md']).editor, false);

  assert.equal(namesOf(['packages/grafana/dashboards/pipeline.json']).grafana, true);
  assert.equal(namesOf(['packages/grafana/dashboards/pipeline.json']).editor, false);

  assert.equal(namesOf(['frontend-lawmaking/src/App.vue']).lawmaking, true);
  assert.equal(namesOf(['frontend-lawmaking/src/App.vue']).editor, false);

  assert.equal(namesOf(['frontend/src/main.ts']).editor, true);
  assert.equal(namesOf(['frontend/src/main.ts']).lawmaking, false);

  // frontend-shared zit in elk image dat een frontend bouwt. Het portaal
  // hoorde hier vanaf het begin bij en stond er niet in: het kopieert het
  // pakket wel en draait `npm ci` op dezelfde lock.
  const shared = namesOf(['packages/frontend-shared/src/auth.ts']);
  assert.equal(shared.editor, true);
  assert.equal(shared.admin, true);
  assert.equal(shared.lawmaking, true);
  assert.equal(shared.demo, true);
  assert.equal(shared.poc, true);

  // De vergelijkingsdia's in de demo lezen de vergelijkingsmodule van de
  // docs-site. Een wijziging daar hoort in beide images te landen, anders
  // toont de dia andere code dan de pagina waar hij naar verwijst.
  const comparison = namesOf(['docs/src/comparison/layer-sources.ts']);
  assert.equal(comparison.demo, true);
  assert.equal(comparison.docs, true);
  assert.equal(comparison.editor, false);

  // napp gebruikt frontend-shared niet. Een uitrol van napp herstart de
  // enrich-worker (#1844), dus het pakket mag hem niet raken.
  assert.equal(shared['poc-napp'], false);
  assert.equal(namesOf(['packages/frontend-shared/package.json'])['poc-napp'], false);
});

test('het poc-portaal volgt zijn register, zijn corpus en zijn frontends', () => {
  // Het register bepaalt wat het portaal serveert en welke wachtwoorden het
  // verwacht. Het napp-image kopieert het niet, dus napp blijft staan.
  const register = namesOf(['pocs/registry.yaml']);
  assert.equal(register.poc, true);
  assert.equal(register['poc-napp'], false);

  // Het portaal bakt heel corpus-poc/ in; napp alleen zijn eigen wetten. Een
  // wijziging in de napp-casus raakt daarom allebei.
  const nappCorpus = namesOf(['corpus-poc/napp/law/kieswet/1989-09-28.yaml']);
  assert.equal(nappCorpus.poc, true);
  assert.equal(nappCorpus['poc-napp'], true);

  // Een andere casus raakt het portaal wel en napp niet.
  const andereCasus = namesOf(['corpus-poc/terugbetaalregimes/data/personas.yaml']);
  assert.equal(andereCasus.poc, true);
  assert.equal(andereCasus['poc-napp'], false);

  // De frontend van napp zit alleen in het napp-image.
  const nappFrontend = namesOf(['frontend-poc-napp/src/main.js']);
  assert.equal(nappFrontend['poc-napp'], true);
  assert.equal(nappFrontend.poc, false);

  // En de statische pocs alleen in het portaal.
  assert.equal(namesOf(['frontend-poc-terugbetaalregimes/src/App.vue']).poc, true);
  assert.equal(namesOf(['frontend-poc-terugbetaalregimes/src/App.vue'])['poc-napp'], false);
});

test('de wetsgeschiedenis volgt haar dienst, haar werker, haar frontend en haar gegevens, en niet het portaal', () => {
  for (const pad of [
    'packages/poc-wetsgeschiedenis/src/rij.rs',
    'packages/poc-wetsgeschiedenis/werker.py',
    'packages/poc-wetsgeschiedenis/afspeler/afspelen.py',
    'frontend-poc-wetsgeschiedenis/src/OphaalVenster.vue',
    'frontend-poc-wetsgeschiedenis/src/pagina.js',
    'corpus-poc/wetsgeschiedenis/gegevens/35968.json',
  ]) {
    assert.equal(namesOf([pad])['poc-wetsgeschiedenis'], true, pad);
  }
  assert.equal(namesOf(['packages/poc-wetsgeschiedenis/src/rij.rs']).poc, false);
  // De dienst hangt aan geen andere crate: een wijziging aan de engine raakt haar niet.
  assert.equal(namesOf(['packages/engine/src/lib.rs'])['poc-wetsgeschiedenis'], false);
  assert.equal(namesOf(['frontend-poc-wetsgeschiedenis/src/pagina.js']).poc, false);
  // Een wijziging aan een andere poc raakt haar niet.
  assert.equal(namesOf(['frontend-poc-terugbetaalregimes/src/App.vue'])['poc-wetsgeschiedenis'], false);
});

test('chronolexografie volgt zijn eigen corpus en zijn frontend', () => {
  // chronolexografie draait als WASM in de browser en zit in het poc-image.
  // Zijn corpus (de casussen, de gedeelde regelwerken, die van elke casus en
  // de cellen) staat in de map van de crate, dus de graaf vindt het.
  assert.equal('poc-chronolexografie' in COMPONENTS, false);
  const corpus = 'packages/poc-chronolexografie/corpus';
  for (const pad of [
    `${corpus}/casussen/bedrijfsparkeervergunning.yaml`,
    'corpus/regulation/nl/wet/leerplichtwet_1969/2026-08-01.yaml',
    'corpus/regulation/nl/wet/algemene_wet_bestuursrecht/2026-01-01.yaml',
    `${corpus}/cells/obs_de_klimop/cel.yaml`,
    `${corpus}/cells/reductions/reductie_algemene_wet_bestuursrecht/2026-01-01.yaml`,
    'packages/poc-chronolexografie/frontend/src/App.vue',
  ]) {
    const geraakt = namesOf([pad]);
    assert.equal(geraakt.poc, true, pad);
    assert.equal(geraakt['poc-napp'], false, pad);
  }

  // De crate en de cel volgen uit de graaf.
  assert.equal(namesOf(['packages/poc-chronolexografie/src/kern.rs']).poc, true);
  assert.equal(namesOf(['packages/cel/src/cell.rs']).poc, true);

  // De rest van het regelrecht-corpus raakt het niet: alleen de wetten die
  // het register noemt.
  assert.equal(namesOf(['corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml']).poc, false);
});

// The directories of the regelrecht corpus a file takes along: the list items
// (`- corpus/...`) of the register and the values (`: corpus/...`) of a
// manifest. Read by line, because this test runs without node_modules; a
// layout this misses finds nothing, and the test below then fails.
function regelrechtDirs(path) {
  const text = readFileSync(fileURLToPath(new URL(`../${path}`, import.meta.url)), 'utf8');
  return [...text.matchAll(/^\s*(?:-|[\w/]+:)\s+(corpus\/regulation\/\S+?)\/?\s*$/gm)].map(
    (m) => m[1],
  );
}

test('elke map uit het regelrecht-corpus die een image meeneemt, laat dat image bouwen', () => {
  for (const [component, bestand] of [
    ['poc', 'pocs/registry.yaml'],
    ['regelhet', 'packages/regelhet/bron.yaml'],
  ]) {
    const mappen = regelrechtDirs(bestand);
    assert.ok(mappen.length > 0, `${bestand} noemt geen map uit het regelrecht-corpus`);
    for (const map of mappen) {
      assert.equal(namesOf([`${map}/2025-01-01.yaml`])[component], true, `${bestand}: ${map}`);
    }
    // And the other way: no stale corpus directory in the filter.
    const inFilter = COMPONENTS[component].paths
      .filter((p) => p.startsWith('corpus/regulation/'))
      .map((p) => p.replace(/\/$/, ''));
    assert.deepEqual(inFilter.sort(), [...mappen].sort(), bestand);
  }
});

test('een engine-wijziging bouwt het poc-image, want dat bakt de engine als WASM', () => {
  // Het portaal zelf hangt niet aan de engine; het image bouwt hem wel, voor de
  // pocs in de browser. Met alleen de portaal-crate bleef het poc-image na een
  // engine-wijziging staan, terwijl napp en de demo wel meeschoven.
  const engine = namesOf(['packages/engine/src/engine.rs']);
  assert.equal(engine.poc, true);
  assert.equal(engine.demo, true);
  assert.equal(engine['poc-napp'], true);

  // En de portaal-crate telt nog steeds, naast de engine.
  assert.equal(namesOf(['packages/poc-portal/src/app.rs']).poc, true);
});

test('de beleidsassistent laat het poc-image bouwen', () => {
  // De assistent is JavaScript, geen crate, dus de cargo-graaf vindt hem
  // nooit — terwijl het portaal-image hem wel meekopieert. Zonder de
  // handmatige regel in COMPONENTS bouwt een wijziging hier geen image en
  // blijft productie stil op de oude assistent staan.
  const assistent = namesOf(['packages/poc-assistent/index.js']);
  assert.equal(assistent.poc, true);
  assert.equal(assistent.editor, false);
});

test('de gedeelde nginx-headers raken beide nginx-images', () => {
  // Het bestand ligt buiten docs/ en frontend-lawmaking/, terwijl beide images
  // het meekopiëren. Zonder deze regel scherpt iemand een header aan, wordt de
  // build groen, en rolt er niets uit — precies de stille overslag waarvoor
  // dit script bestaat.
  const hit = namesOf(['deploy/nginx/security-headers.conf']);
  assert.equal(hit.docs, true);
  assert.equal(hit.lawmaking, true);
  assert.equal(hit.editor, false);
  assert.equal(hit.grafana, false);
});

test('de skills raken alleen de enrich-worker', () => {
  // Drie componenten hangen aan dezelfde crate; alleen de enrich-worker neemt
  // de skills mee in zijn image.
  const hit = namesOf(['.claude/skills/law-generate/SKILL.md']);
  assert.equal(hit['enrich-worker'], true);
  assert.equal(hit['harvester-worker'], false);
  assert.equal(hit['pipeline-api'], false);
});

test('een workspace-brede wijziging raakt elk Rust-image', () => {
  for (const path of ['packages/Cargo.lock', 'packages/Cargo.toml', 'rust-toolchain.toml']) {
    const hit = namesOf([path]);
    assert.equal(hit.editor, true, path);
    assert.equal(hit.admin, true, path);
    assert.equal(hit['pipeline-api'], true, path);
    // docs compileert de engine (WASM-stage in docs/Dockerfile), dus een
    // workspace-brede wijziging raakt ook dat image.
    assert.equal(hit.docs, true, path);
  }
});

test('zonder lijst met gewijzigde bestanden bouwt alles', () => {
  // Fail-open: weten we niets, dan is een overbodige build goedkoper dan een
  // stille overslag.
  const hit = componentsFor([], null);
  for (const name of allComponents) {
    assert.equal(hit[name], true, name);
  }
});

test('elk component in de tabel levert bruikbare prefixen op', () => {
  // Vangt een tikfout in een cratenaam: die gooit, en de fallback zou dan bij
  // elke run alles bouwen zonder dat iemand het merkt.
  for (const [name, spec] of Object.entries(COMPONENTS)) {
    const prefixes = prefixesFor(spec, graph);
    assert.ok(prefixes.length > 0, `${name} leverde geen prefixen op`);
    for (const prefix of prefixes) {
      assert.equal(typeof prefix, 'string');
      assert.ok(prefix.length > 0, `${name} leverde een lege prefix op`);
    }
  }
});

// --- Het vangnet zelf ---
//
// De tests hierboven dekken de stille kant: een verkeerde check levert `false`
// op zonder te gooien. De twee hieronder dekken de luide kant, en die is het
// vangnet waar de rest op leunt. Gaat er iets stuk in de afleiding, dan moet
// alles gebouwd worden; blijft dat vangnet ongetest, dan kan het wegvallen
// zonder dat iemand het merkt, en is een storing weer een stille overslag.

test('een onbekende crate in de tabel gooit, zodat het vangnet aanslaat', () => {
  assert.throws(
    () => prefixesFor({ crate: 'regelrecht-bestaat-niet', paths: [] }, graph),
    /niet gevonden in de workspace/,
  );
});

test('faalt de afleiding, dan bouwt het script alles met een zichtbare waarschuwing', () => {
  // Het script als geheel, niet de losse functies: het vangnet zit in de
  // top-level try/catch. Zonder cargo op PATH faalt `cargo metadata`.
  const result = spawnSync(process.execPath, [SCRIPT, 'packages/auth/src/lib.rs'], {
    encoding: 'utf8',
    env: { ...process.env, PATH: '/nonexistent' },
  });

  assert.equal(result.status, 0, 'het script hoort niet te falen, maar alles te bouwen');
  assert.match(result.stdout, /::warning::/, 'de fallback hoort zichtbaar te zijn in het log');
  for (const name of allComponents) {
    assert.match(
      result.stdout,
      new RegExp(`^${name}=true$`, 'm'),
      `${name} hoort op true te staan als de afleiding faalt`,
    );
  }
});

test('een schemawijziging raakt elk Rust-image', () => {
  // Elk Rust-image doet `COPY schema/`, en corpus bakt er een schema uit in met
  // include_str!. Zonder deze regel levert een schemawijziging stille,
  // verouderde images op: de gevaarlijkste uitkomst, want niets wordt rood.
  const hit = namesOf(['schema/v0.5.6/schema.json']);
  for (const name of ['editor', 'admin', 'harvester-worker', 'enrich-worker', 'pipeline-api']) {
    assert.equal(hit[name], true, name);
  }
});

test('een Dockerfile raakt alleen de images die hem gebruiken', () => {
  // packages/pipeline/Dockerfile ligt in de cratemap van pipeline, en editor en
  // admin hangen via de graaf aan die crate. Ze gebruiken die Dockerfile niet,
  // dus ze horen niet mee te bouwen.
  const pipeline = namesOf(['packages/pipeline/Dockerfile']);
  assert.equal(pipeline['harvester-worker'], true);
  assert.equal(pipeline['enrich-worker'], true);
  assert.equal(pipeline['pipeline-api'], true);
  assert.equal(pipeline.editor, false);
  assert.equal(pipeline.admin, false);

  // En andersom blijft de crate zelf wel gewoon werken.
  const source = namesOf(['packages/pipeline/src/worker.rs']);
  assert.equal(source.editor, true);
  assert.equal(source.admin, true);
});

test('regelhet volgt zijn eigen map, de kern van de poc en het corpus dat zijn manifest noemt', () => {
  for (const pad of [
    'packages/regelhet/src/service.rs',
    'packages/regelhet/bron.yaml',
    'packages/regelhet/ui_spec.yaml',
    'packages/poc-chronolexografie/corpus/casussen/gehandicaptenparkeerkaart.yaml',
    'packages/regelhet/Dockerfile',
    'packages/poc-chronolexografie/src/kern.rs',
    'packages/poc-chronolexografie/corpus/cells/gemeente_wilgendaal/cel.yaml',
    'packages/cel/src/cell.rs',
    'packages/corpus/src/source_manifest.rs',
    'frontend-regelhet/src/App.vue',
    'packages/frontend-shared/src/chronolex/voorinvulling.ts',
  ]) {
    assert.equal(namesOf([pad]).regelhet, true, pad);
  }

  // De frontend van de poc zit niet in het image, maar ligt in de map van de
  // crate; een te ruime build is hier de goedkope kant.
  assert.equal(namesOf(['packages/poc-chronolexografie/frontend/src/App.vue']).regelhet, true);

  // Het portaal, de demo en het regelrecht-corpus raken het niet.
  assert.equal(namesOf(['packages/poc-portal/src/app.rs']).regelhet, false);
  assert.equal(namesOf(['frontend-demo/src/App.vue']).regelhet, false);
  assert.equal(namesOf(['corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml']).regelhet, false);

  // Een wijziging in alleen RegelHet raakt geen ander image.
  const alleen = namesOf(['packages/regelhet/src/api.rs']);
  for (const naam of allComponents.filter((n) => n !== 'regelhet')) {
    assert.equal(alleen[naam], false, naam);
  }
});

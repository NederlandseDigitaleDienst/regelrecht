/**
 * De Awb staat in twee corpora en moet daar hetzelfde zeggen.
 *
 * Het hoofdcorpus en het democorpus dragen allebei de overgangen van de
 * procedure van een besluit (artikelen 1:3 en 3:41) en de drie artikelen die
 * eraan haken (3:46, 6:7, 6:8). Ze zijn met de hand
 * overgezet, en juist daar ging het twee keer mis: één keer viel de laatste
 * regel van artikel 6:8 weg (`weeks: $bezwaartermijn_weken`, nu `$termijn_weken`), waardoor de
 * einddatum van de bezwaartermijn gelijk werd aan de bekendmakingsdatum, en één
 * keer de omschrijving van de fase BEZWAAR.
 *
 * Geen van beide werd ergens gezien: het blijft geldige YAML, de schemacontrole
 * keurt het goed, en geen scenario raakt artikel 6:8. Deze test vergelijkt de
 * twee stukken tekst en niets anders, want dat is precies het soort fout dat
 * verder onzichtbaar blijft.
 *
 * Dat de demo een eigen kopie heeft, is geen mooie toestand — maar zolang die
 * er is, hoort hij te kloppen.
 *
 * Eén verschil is bedoeld. In het hoofdcorpus is 6:8 geen hook meer: de
 * artikelen die bij de bekendmaking de termijn vermelden (3:45 en 6:23), halen
 * de laatste dag er met `source` op, onder de naam `laatste_dag_termijn`. De
 * demo houdt 6:8 als hook met `termijn_einddatum`. Als hook leest het daar de
 * dag van bekendmaking uit de bekendmaking waarop het vuurt
 * (`$act.bekendmaking_datum`, RFC-062), waar het in het hoofdcorpus een
 * parameter is. Voor 6:8 vergelijkt de test daarom alleen de berekening
 * (`execution`), zonder commentaar, met die ene naam gelijkgetrokken en
 * zonder de parameter die in de demo het veld van de handeling is.
 */
import { strict as assert } from 'node:assert';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
// The version of the main corpus.
const HOOFD = path.join(root, 'corpus/regulation/nl/wet/algemene_wet_bestuursrecht/2026-01-01.yaml');
const DEMO = path.join(
  root,
  'corpus/demo/regulation/nl/algemene_wet_bestuursrecht/artikel_1_1_bestuursorgaan/AWB-1994-01-01.yaml',
);

/**
 * De machine_readable van één artikel, tot het volgende artikel of het eind.
 * Alleen die: het hoofdcorpus draagt de volledige geoogste tekst, de demo een
 * eigen weergave ervan. Het nummer staat in de ene met en in de andere zonder
 * aanhalingstekens.
 */
function article(text, number) {
  let start = text.indexOf(`  - number: '${number}'\n`);
  if (start === -1) start = text.indexOf(`  - number: ${number}\n`);
  assert.ok(start !== -1, `artikel ${number} niet gevonden`);
  const next = text.indexOf('\n  - number:', start + 1);
  const body = text.slice(start, next === -1 ? undefined : next);
  const from = body.indexOf('    machine_readable:');
  assert.ok(from !== -1, `artikel ${number} heeft geen machine_readable`);
  return body.slice(from).trimEnd();
}

const hoofd = fs.readFileSync(HOOFD, 'utf8');
const demo = fs.readFileSync(DEMO, 'utf8');

/**
 * De overgangen die een artikel geeft (`procedure_transitions`), met hun
 * commentaar, tot de volgende sleutel van `machine_readable`.
 */
function transitions(machineReadable) {
  const from = machineReadable.indexOf('      procedure_transitions:');
  assert.ok(from !== -1, 'geen procedure_transitions gevonden');
  const rest = machineReadable.slice(from).split('\n');
  const end = rest.findIndex((line, i) => i > 0 && /^ {6}[a-z_]+:/.test(line));
  return (end === -1 ? rest : rest.slice(0, end)).join('\n').trimEnd();
}

for (const number of ['1:3', '3:41']) {
  test(`de overgangen van artikel ${number} zijn in beide corpora gelijk`, () => {
    assert.equal(transitions(article(demo, number)), transitions(article(hoofd, number)));
  });
}

for (const number of ['3:46', '6:7']) {
  test(`artikel ${number} is in beide corpora gelijk`, () => {
    assert.equal(article(demo, number), article(hoofd, number));
  });
}

/**
 * De berekening van een artikel: zijn `execution`, zonder regels die alleen
 * commentaar zijn.
 */
function execution(machineReadable) {
  const from = machineReadable.indexOf('      execution:');
  assert.ok(from !== -1, 'geen execution gevonden');
  return machineReadable
    .slice(from)
    .split('\n')
    .filter((line) => !line.trimStart().startsWith('#'))
    .join('\n');
}

/** De parameter `bekendmaking_datum` van 6:8 in het hoofdcorpus. */
const BEKENDMAKING_DATUM_PARAMETER = `        parameters:
          - name: bekendmaking_datum
            type: date
            required: true
            description: Datum waarop het besluit is bekendgemaakt
`;

test('artikel 6:8 rekent in beide corpora hetzelfde', () => {
  const hoofdExecution = execution(article(hoofd, '6:8'));
  assert.ok(
    hoofdExecution.includes(BEKENDMAKING_DATUM_PARAMETER),
    'artikel 6:8 van het hoofdcorpus neemt de dag van bekendmaking niet meer als parameter',
  );
  const gelijkgetrokken = hoofdExecution
    .replace(BEKENDMAKING_DATUM_PARAMETER, '')
    .replaceAll('laatste_dag_termijn', 'termijn_einddatum')
    .replaceAll('$bekendmaking_datum', '$act.bekendmaking_datum');
  assert.equal(execution(article(demo, '6:8')), gelijkgetrokken);
});

test('artikel 6:8 rekent de einddatum met een termijn en niet alleen met een datum', () => {
  // De fout die dit bestand aanleiding gaf, apart benoemd: zonder `weeks` geeft
  // DATE_ADD de bekendmakingsdatum terug, en dat is juridisch onzin.
  const zes_acht = execution(article(hoofd, '6:8'));
  assert.match(zes_acht, /output: laatste_dag_termijn\s+value:[\s\S]*weeks: \$termijn_weken/);
});

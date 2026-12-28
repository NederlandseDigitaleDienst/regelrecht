/**
 * Van scenario naar aanvraag. Een scenario van de regeling zegt al alles wat
 * een aanvraag nodig heeft: de peildatum, de parameters (wie vraagt aan), de
 * registers (wat de organisatie al weet), de oordelen van de behandelaar en
 * welke uitkomst wordt gevraagd. Hier halen we dat eruit, met dezelfde
 * grammatica en dezelfde omzetting van waarden als de testsuite.
 */
import { matchStep, parseFeature, quotedValue, tableCellValue, tableToRecords } from '@regelrecht/frontend-shared/gherkin';

const tekstArg = (raw) => String(quotedValue(raw));

/**
 * Eén scenario als situatie:
 * `{ naam, datum, parameters, bronnen: [{ naam, sleutel, wet, rijen }], oordelen, vragen: [{ wet, outputs }], verwacht: { output: waarde } }`.
 */
export function situatieUit(featureTekst, scenarioNaam) {
  const f = parseFeature(featureTekst);
  const sc = f.scenarios.find((s) => s.name === scenarioNaam);
  if (!sc) return null;
  const s = { naam: sc.name, tags: sc.tags, datum: null, parameters: {}, bronnen: [], oordelen: {}, vragen: [], verwacht: {} };
  for (const stap of [...(f.background ?? []), ...sc.steps]) {
    const m = matchStep(stap.text);
    if (!m) continue;
    const a = m.args;
    switch (m.entry.id) {
      case 'set_calculation_date': s.datum = tekstArg(a[0]); break;
      case 'set_parameter_string': s.parameters[tekstArg(a[0])] = quotedValue(a[1]); break;
      case 'set_parameter_number': s.parameters[tekstArg(a[0])] = Number(a[1]); break;
      case 'set_parameters_table':
        for (const [k, v] of stap.dataTable ?? []) if (k && v?.trim()) s.parameters[k.trim()] = tableCellValue(v);
        break;
      case 'set_parameter_collection': s.parameters[tekstArg(a[0])] = tableToRecords(stap.dataTable); break;
      case 'set_findings_table':
        for (const [k, v] of stap.dataTable ?? []) if (k && v?.trim()) s.oordelen[k.trim()] = tableCellValue(v);
        break;
      case 'set_data_source': s.bronnen.push({ naam: tekstArg(a[0]), sleutel: tekstArg(a[1]), wet: null, rijen: tableToRecords(stap.dataTable) }); break;
      case 'set_data_source_for_law': s.bronnen.push({ naam: tekstArg(a[0]), sleutel: tekstArg(a[1]), wet: tekstArg(a[2]), rijen: tableToRecords(stap.dataTable) }); break;
      case 'evaluate': s.vragen.push({ outputs: [tekstArg(a[0])], wet: tekstArg(a[1]) }); break;
      case 'evaluate_outputs': s.vragen.push({ outputs: tekstArg(a[0]).split(',').map((x) => x.trim()), wet: tekstArg(a[1]) }); break;
      case 'assert_boolean_true': s.verwacht[tekstArg(a[0])] = true; break;
      case 'assert_boolean_false': s.verwacht[tekstArg(a[0])] = false; break;
      case 'assert_equals_number': s.verwacht[tekstArg(a[0])] = Number(a[1]); break;
      case 'assert_equals_string': s.verwacht[tekstArg(a[0])] = tekstArg(a[1]); break;
      default: break;
    }
  }
  return s;
}

/** Alle scenario's van alle features, met hun bestand: om situaties uit te kiezen. */
export function alleScenarios(features) {
  return features.flatMap((f) => parseFeature(f.tekst).scenarios.map((sc) => ({ pad: f.pad, naam: sc.name, tags: sc.tags })));
}

/**
 * Waar een veld van de aanvraag zijn waarde vandaan haalt en heen schrijft.
 * `veld.bron` is `{ parameter: 'naam' }` of `{ register: 'tabel', kolom: 'naam' }`;
 * bij een register de eerste rij (die van de aanvrager).
 */
export function leesVeld(sit, veld) {
  if (veld.bron.parameter) return sit.parameters[veld.bron.parameter];
  const br = sit.bronnen.find((x) => x.naam === veld.bron.register);
  return br?.rijen?.[0]?.[veld.bron.kolom];
}
export function schrijfVeld(sit, veld, waarde) {
  if (veld.bron.parameter) { sit.parameters[veld.bron.parameter] = waarde; return; }
  const br = sit.bronnen.find((x) => x.naam === veld.bron.register);
  if (br?.rijen?.[0]) br.rijen[0][veld.bron.kolom] = waarde;
}

/** Een diepe kopie, zodat een aanvraag de situatie zelf niet wijzigt. */
export const kopie = (x) => JSON.parse(JSON.stringify(x));

/** Een waarde zoals een mens haar leest. */
export function toon(v) {
  if (v === true) return 'ja';
  if (v === false) return 'nee';
  if (v === null) return 'geen';
  if (v === undefined || v === '') return 'niet ingevuld';
  if (/^\d{4}-\d{2}-\d{2}$/.test(String(v))) return new Date(v).toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
  return String(v);
}

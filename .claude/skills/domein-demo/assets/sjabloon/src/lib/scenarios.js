/**
 * Scenario's draaien en tonen, met dezelfde runner als de RegelRecht-demo
 * (@regelrecht/frontend-shared/gherkin): de canonieke grammatica uit
 * bdd/grammar.yaml, dezelfde dispatch, dezelfde WASM-engine. Wat hier eigen is:
 * de Nederlandse weergave van de stappen en het vastleggen van de trace.
 */
import { bareValue, dispatch, ExecutionContext, matchStep, quotedValue, traceRoot } from '@regelrecht/frontend-shared/gherkin';

import * as Gherkin from '@cucumber/gherkin';
import * as Messages from '@cucumber/messages';

/**
 * De uitleg bij elk scenario: de Gherkin-beschrijving onder de titel. De
 * gedeelde parser laat haar weg, dus hier lezen we haar zelf. Per scenario
 * een lijst alinea's; begint een alinea met "Kopje: ", dan komt het kopje los.
 */
export function uitlegPerScenario(tekst) {
  const uit = [];
  try {
    const doc = new Gherkin.Parser(new Gherkin.AstBuilder(Messages.IdGenerator.uuid()), new Gherkin.GherkinClassicTokenMatcher()).parse(tekst);
    for (const c of doc.feature?.children ?? []) {
      if (!c.scenario) continue;
      const alineas = String(c.scenario.description ?? '').split(/\n\s*\n/).map((a) => a.replace(/\s+/g, ' ').trim()).filter(Boolean);
      uit.push(alineas.map((a) => {
        const m = /^([^:]{2,40}):\s+(.*)$/.exec(a);
        return m ? { kop: m[1], tekst: m[2].charAt(0).toUpperCase() + m[2].slice(1) } : { kop: null, tekst: a };
      }));
    }
  } catch {
    // Een bestand dat niet parset, toont geen uitleg; de runner meldt de fout.
  }
  return uit;
}

const ASSERTIE = /Expected output "([^"]+)" to equal (.+?), got: (.+)$/;
const alsTaal = (v) => (v === 'true' ? 'ja' : v === 'false' ? 'nee' : v.replace(/^"|"$/g, ''));
/** De foutmelding van een mislukte verwachting in gewone taal, of null. */
export function verschilInTaal(fout) {
  const m = ASSERTIE.exec(String(fout ?? ''));
  if (!m) return null;
  return { uitkomst: m[1].replaceAll('_', ' '), verwacht: alsTaal(m[2]), kreeg: alsTaal(m[3]) };
}

export const SLEUTELWOORD = { Given: 'Gegeven', When: 'Als', Then: 'Dan', And: 'En', But: 'Maar', '*': '*' };

const q = (s) => `"${s}"`;
const SJABLONEN = {
  set_calculation_date: (a) => `de peildatum is ${q(a[0])}`,
  load_law: (a) => `het regelwerk ${q(a[0])} is geladen`,
  set_parameter_string: (a) => `parameter ${q(a[0])} is ${q(a[1])}`,
  set_parameter_number: (a) => `parameter ${q(a[0])} is ${a[1]}`,
  set_parameters_table: () => 'de volgende gegevens uit de opgave:',
  set_findings_table: () => 'de behandelaar oordeelt in dit geval:',
  set_data_source: (a) => `het register ${q(a[0])} (sleutel ${q(a[1])}) bevat:`,
  set_data_source_for_law: (a) => `het register ${q(a[0])} (sleutel ${q(a[1])}) bevat, voor ${q(a[2])}:`,
  set_parameter_collection: (a) => `parameter ${q(a[0])} is de lijst:`,
  set_untranslatable_mode: (a) => `de omgang met markeringen is ${q(a[0])}`,
  evaluate: (a) => `${q(a[1])} wordt uitgevoerd voor ${q(a[0])}`,
  evaluate_outputs: (a) => `${q(a[1])} wordt uitgevoerd voor ${q(a[0])}`,
  assert_succeeds: () => 'slaagt de uitvoering',
  assert_fails: () => 'mislukt de uitvoering',
  assert_boolean_true: (a) => `is ${q(a[0])} waar`,
  assert_boolean_false: (a) => `is ${q(a[0])} onwaar`,
  assert_equals_number: (a) => `is ${q(a[0])} gelijk aan ${a[1]}`,
  assert_equals_string: (a) => `is ${q(a[0])} gelijk aan ${q(a[1])}`,
  assert_null: (a) => `is ${q(a[0])} afwezig`,
};

/** Een stap zoals het publiek hem ziet: Nederlands sleutelwoord en zin. */
export function toonStap(step) {
  const m = matchStep(step.text);
  const sjabloon = m && SJABLONEN[m.entry.id];
  return {
    sleutelwoord: SLEUTELWOORD[step.keyword?.trim()] ?? step.keyword,
    tekst: sjabloon ? sjabloon(m.args) : step.text,
    soort: m?.entry.id ?? null,
    verwachting: m?.entry.id?.startsWith('assert_') ?? false,
  };
}

/** Welke uitkomsten van welk regelwerk een scenario uitvoert. */
export function uitgevoerd(stappen) {
  const lijst = [];
  for (const s of stappen) {
    const m = matchStep(s.text);
    if (m?.entry.action === 'evaluate') lijst.push({ output: m.args[0], wet: m.args[1] });
  }
  return lijst;
}

/**
 * Voert één scenario uit op `engine` en schrijft de voortgang in `staat`
 * (reactief: de kaart volgt stap voor stap). Een `evaluate`-stap loopt hier en
 * niet via dispatch, zodat de trace bewaard blijft; met findings gaat hij via
 * de variant die ze aan elk artikel in de keten geeft.
 */
export async function voerScenarioUit(stappen, engine, staat) {
  const ctx = new ExecutionContext();
  engine.setUntranslatableMode?.('error');
  engine.clearDataSources?.();
  staat.status = 'bezig';
  staat.stappen = [];
  staat.traces = [];
  await new Promise((r) => setTimeout(r));
  for (const stap of stappen) {
    const rec = { status: 'bezig', fout: null };
    staat.stappen.push(rec);
    const m = matchStep(stap.text);
    if (!m) {
      rec.status = 'fout';
      rec.fout = 'Deze stap staat niet in de grammatica.';
      break;
    }
    const { entry, args } = m;
    const getypt = args.map((raw, i) => (entry.argTypes[i] === 'number' ? bareValue(raw) : quotedValue(raw)));
    try {
      if (entry.action === 'evaluate') {
        voerUitMetTrace(ctx, engine, String(getypt[1]), [String(getypt[0])], staat);
      } else {
        await dispatch(ctx, engine, entry.action, [...getypt, ...entry.literals], stap.dataTable ?? null, { loadDependency: async () => {} });
      }
      rec.status = 'goed';
    } catch (e) {
      rec.status = 'fout';
      rec.fout = String(e?.message ?? e?.error ?? e);
      break;
    }
  }
  staat.status = staat.stappen.some((s) => s.status === 'fout') ? 'fout' : 'goed';
}

function voerUitMetTrace(ctx, engine, wet, outputs, staat) {
  if (!ctx.calculationDate) throw new Error('Geen peildatum gezet.');
  try {
    const metOordelen = Object.keys(ctx.findings ?? {}).length > 0;
    const r = metOordelen
      ? engine.executeMultipleWithTraceAndFindings(wet, outputs, ctx.parameters, ctx.findings, ctx.calculationDate)
      : engine.executeMultipleWithTrace(wet, outputs, ctx.parameters, ctx.calculationDate);
    Object.assign(ctx, { result: r, executed: true, error: null });
    staat.traces.push({ wet, gevraagd: outputs, outputs: r.outputs ?? {}, trace: traceRoot(r.trace), fout: null });
  } catch (e) {
    Object.assign(ctx, { result: null, executed: true, error: e });
    staat.traces.push({ wet, gevraagd: outputs, outputs: {}, trace: traceRoot(e?.trace), fout: String(e?.error ?? e?.message ?? e) });
  }
}

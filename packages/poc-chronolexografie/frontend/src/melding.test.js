import { describe, expect, it } from 'vitest';
import { melding } from './melding.js';
import { state } from './state.js';

// De meldingen zoals de cel ze geeft (packages/cel: cell.rs, chronicle.rs),
// met verzonnen ids. Elk patroon in melding.js heeft hier een geval. Een
// weigering die een formulier kan veroorzaken, komt gestructureerd op een
// eigen regel onder de melding (wasm.rs); de zin komt uit die structuur.
const ids = {
  besluit: '019a0000-0000-7000-8000-00000000aaaa',
  vervanger: '019a0000-0000-7000-8000-00000000bbbb',
  beslissing: '019a0000-0000-7000-8000-00000000cccc',
};

const algemeen = 'Wat er misging, staat onder Details, in het Engels.';

/** A refusal as the cell in the browser throws it: the message, and the structure on a line of its own. */
const metWeigering = (bericht, w) => `${bericht}\nweigering: ${JSON.stringify({ ...w, bericht })}`;

describe('melding', () => {
  it('zegt dat een besluit maar één keer wordt vervangen, en door welk', () => {
    const fout =
      `refused: the decision of algemene_wet_bestuursrecht#7:11 would take a decision in the place of '${ids.besluit}', ` +
      `which the decision '${ids.beslissing}' already replaces`;
    expect(melding(fout)).toBe(
      'Besluit 0000aaaa is al vervangen door de beslissing op bezwaar 0000cccc. Een besluit kan maar één keer worden vervangen. Er is niets vastgelegd.',
    );
  });

  it('zegt dat een spel in een oudere vorm niet verder kan', () => {
    const fout =
      `setup: the chronicle of 'obs_de_klimop' is in an older form: chronolexogram '${ids.beslissing}' ` +
      `holds '${ids.vervanger}' as 'nieuw_besluit', a decision taken in turn recorded as a chronolexogram of its own; ` +
      'a decision now holds such a decision as its value, and the cell does not convert an older chronicle';
    expect(melding(fout)).toBe('Dit spel is opgeslagen in een oudere vorm en kan niet verder. Begin opnieuw met een casus.');
  });

  it('zegt dat een afschrift al ontvangen is', () => {
    const fout =
      `refused: the copy of '${ids.besluit}' of 'rechtbank' is already received, as '${ids.beslissing}': ` +
      'a copy is received once';
    expect(melding(fout)).toBe('Het afschrift van uitspraak 0000aaaa is al ontvangen. Er is niets vastgelegd.');
  });

  it('zegt dat de kroniek alleen vooruit loopt', () => {
    const fout =
      `refused: chronolexogram '${ids.besluit}' is dated 2026-10-20, before the last chronolexogram of the chronicle ` +
      `('${ids.vervanger}', 2026-11-01): the chronicle does not go back in time`;
    expect(melding(fout)).toContain('vóór de laatste stap in de kroniek (2026-11-01)');
  });

  it('zegt welke bevinding het bestuursorgaan nog niet gaf', () => {
    // De melding van de engine (packages/engine/src/service.rs).
    const engine =
      "engine: Resolution error: Required open term 'verlof_valt_buiten_schoolvakanties' on leerplichtwet_1969#13a " +
      'is decided per case by het hoofd (artikel 13a, eerste lid), and no judgement was given for this case';
    state.casus = { cel_naam: 'OBS De Klimop', rol: 'het hoofd' };
    const fout = metWeigering(engine, { soort: 'niet_beoordeeld', veld: 'verlof_valt_buiten_schoolvakanties', artikel: 'leerplichtwet_1969#13a' });
    expect(melding(fout)).toBe(
      'Het hoofd heeft "verlof valt buiten schoolvakanties" nog niet beoordeeld, en het besluit heeft die bevinding nodig.',
    );
    state.casus = null;
  });

  it('zegt dat het beleid een oordeel voor deze aanvraag aan het bestuursorgaan laat', () => {
    // De parkeerkaart zonder advies van de GGD: het beleid laat het oordeel
    // aan het college, met een eigen open begrip.
    const engine =
      "engine: Resolution error: Required open term 'langdurige_loopbeperking_volgens_college' on " +
      'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#6 is decided per case by het college ' +
      'van burgemeester en wethouders van de gemeente Wilgendaal, and no judgement was given for this case';
    state.casus = { cel_naam: 'gemeente Wilgendaal', rol: 'het college van burgemeester en wethouders' };
    // The preview gives the refusal beside its message (kern::Voorvertoning).
    const voorvertoning = {
      geweigerd: `the policy leaves 'langdurige_loopbeperking_volgens_college' to the authority for this case: ${engine}`,
      weigering: {
        soort: 'beleid_laat_over',
        veld: 'langdurige_loopbeperking_volgens_college',
        artikel: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#6',
        bericht: engine,
      },
    };
    expect(melding(voorvertoning)).toBe(
      'De regels laten "langdurige loopbeperking volgens college" voor deze aanvraag aan het college van burgemeester en wethouders over. Geef die bevinding.',
    );
    state.casus = null;
  });

  it('zegt dat de reductie van de cel op die dag nog niet geldt', () => {
    const fout =
      "setup: open term 'verlof_al_verleend_in_schooljaar' of leerplichtwet_1969#13a is filled by a reduction in " +
      'packages/poc-chronolexografie/corpus/cells/obs_de_klimop, but none is in force on 2026-07-01; the cell does not take it as a finding of the deciding authority';
    expect(melding(fout)).toBe(
      'De cel beantwoordt "verlof al verleend in schooljaar" uit haar kroniek, maar op 2026-07-01 geldt haar reductie nog niet. Kies een latere speeldatum.',
    );
  });

  it('zegt dat het besluit de cel niet om dat begrip vroeg', () => {
    const fout = `refused: the decision '${ids.besluit}' did not ask the cell of 'obs_de_klimop' for 'verlofdagen'`;
    expect(melding(fout)).toBe(
      'Besluit 0000aaaa vroeg de cel niet om "verlofdagen", dus er is geen antwoord om uit te leggen.',
    );
  });

  it('zegt dat er al besloten is', () => {
    const fout = `refused: the application '${ids.besluit}' is already decided on, by chronolexogram '${ids.vervanger}'`;
    expect(melding(fout)).toBe('Hierop is al besloten.');
  });

  it('noemt het veld dat de aanvraag mist', () => {
    const fout = metWeigering(
      `refused: the application '${ids.besluit}' lacks 'laatste_verlofdag', which the decision of leerplichtwet_1969#13a needs`,
      { soort: 'ontbreekt_in_aanvraag', veld: 'laatste_verlofdag', artikel: 'leerplichtwet_1969#13a' },
    );
    expect(melding(fout)).toContain('"laatste verlofdag"');
    // The article in words, never as a reference.
    expect(melding(fout)).toContain('13a');
    expect(melding(fout)).not.toContain('leerplichtwet_1969#');
  });

  it('noemt de bevinding die het bestuursorgaan nog moet geven', () => {
    const fout = metWeigering(
      "refused: the decision of leerplichtwet_1969#13a asks 'specifieke_aard_beroep_ouder' of the deciding authority (leerplichtwet_1969#11)",
      { soort: 'bevinding_ontbreekt', veld: 'specifieke_aard_beroep_ouder', artikel: 'leerplichtwet_1969#13a' },
    );
    expect(melding(fout)).toContain('"specifieke aard beroep ouder" nog niet gegeven');
  });

  it('noemt een waarde die niet past, met en zonder non-nullable', () => {
    for (const soort of ['non-nullable Date', 'Boolean']) {
      const fout = metWeigering(`refused: 'eerste_verlofdag' is "morgen", which does not fit a ${soort} (leerplichtwet_1969#13a)`, {
        soort: 'past_niet',
        veld: 'eerste_verlofdag',
        artikel: 'leerplichtwet_1969#13a',
      });
      expect(melding(fout)).toContain('"eerste verlofdag" past niet');
    }
  });

  it('noemt een veld dat de wet niet vraagt', () => {
    const fout = metWeigering("refused: the law does not ask 'bestemming' in the AANVRAAG of leerplichtwet_1969#13a", {
      soort: 'niet_gevraagd',
      veld: 'bestemming',
      artikel: 'leerplichtwet_1969#13a',
      indiening: 'AANVRAAG',
    });
    expect(melding(fout)).toBe('De wet vraagt niet om "bestemming" bij deze indiening.');
  });

  it('leest geen Engelse melding: zonder structuur geen zin over een veld', () => {
    const fout = "refused: the law does not ask 'bestemming' in the AANVRAAG of leerplichtwet_1969#13a";
    expect(melding(fout)).toBe(algemeen);
  });

  it('zegt dat er eerst een casus gekozen moet worden', () => {
    expect(melding('no case is chosen: choose one first')).toBe('Er is geen casus gekozen. Kies een casus.');
  });

  it('zegt dat de cel in deze browser niet laadt', () => {
    expect(melding('the cell did not load: Failed to fetch')).toContain('De cel kon in deze browser niet laden.');
  });

  it('zegt dat de cel vastliep, en dat een herlaad verder gaat', () => {
    expect(melding('the cell stopped: unreachable')).toContain('De cel is vastgelopen.');
  });

  it('valt terug op een algemene zin', () => {
    expect(melding('engine: something else')).toBe(algemeen);
    expect(melding('Failed to fetch')).toBe(algemeen);
  });
});

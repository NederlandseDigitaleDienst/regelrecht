/**
 * The demo scenarios, from simple to involved, over two cases that run in
 * the same environment. The choice screen lists them under the links to the
 * deck and the explanation page. Each one names a case and a scenario of its
 * YAML, whose guide scenarioGuides.js builds; tests/presentation.test.js
 * keeps them in step.
 *
 * - A card on the advice of the GGD: the happy flow; the advice arrives as a
 *   message, and the decision reads it from the municipality's own chronicle.
 * - An objection and a new advice: the reconsideration reads the chronicle as
 *   it stands on the day of the decision on objection, so the new advice
 *   counts.
 * - A courier company grows, and the hardship clause on objection: the
 *   municipality counts its own earlier permits in its chronicle, and reads
 *   the number of people at work from the chronicle of the Chamber of
 *   Commerce as it stands on the day of the decision; on objection the
 *   college judges that the maximum has unacceptable consequences.
 */
import { load } from 'js-yaml';
import parkeerkaart from '../../../corpus/casussen/gehandicaptenparkeerkaart.yaml?raw';
import bedrijfsparkeervergunning from '../../../corpus/casussen/bedrijfsparkeervergunning.yaml?raw';
import awb from '../../../../../corpus/regulation/nl/wet/algemene_wet_bestuursrecht/2026-01-01.yaml?raw';
import { indieningenUitWet } from '../awbStap.js';
import { guideFor } from '../scenarioGuides.js';

export const DEMO_SCENARIOS = Object.freeze([
  { casus: 'gehandicaptenparkeerkaart', naam: 'De kaart op advies van de GGD' },
  { casus: 'gehandicaptenparkeerkaart', naam: 'Bezwaar, en een nieuw advies' },
  { casus: 'bedrijfsparkeervergunning', naam: 'Een koeriersbedrijf groeit, en de hardheidsclausule na bezwaar' },
]);

// The cases as their YAML has them: the choice screen shows these scenarios
// before any case is loaded.
const YAML = { gehandicaptenparkeerkaart: parkeerkaart, bedrijfsparkeervergunning };
// The submissions the law establishes, as the game derives them once it
// loads a case: here from the Awb these demo cases run, read as it stands.
const indieningen = indieningenUitWet([load(awb)]);
const casussen = Object.fromEntries(Object.entries(YAML).map(([id, y]) => [id, { id, ...load(y), indieningen }]));

/** The demo scenarios in order, each its case (`casus`, `titel`) with its guide. */
export const demoGuides = () =>
  DEMO_SCENARIOS.map(({ casus, naam }) => ({
    casus,
    titel: casussen[casus].titel,
    guide: guideFor(casussen[casus], naam),
  }));

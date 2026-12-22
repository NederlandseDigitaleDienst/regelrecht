/** A small fictional rulework for the tree tests: a grant, a means test and an implementing regulation. */
import * as yaml from 'js-yaml';
import type { LawDocument } from '../../lib/lawFormat';

export const GRANT = `
$id: wet_boomtoelage
name: Wet boomtoelage
valid_from: 2025-01-01
articles:
  - number: '1'
    text: Wie een boom heeft en weinig vermogen, heeft recht op boomtoelage.
    machine_readable:
      open_terms:
        - { id: hoogte, type: amount, required: true }
      execution:
        parameters: [{ name: bsn, type: string, required: true }]
        input:
          - { name: heeft_boom, type: boolean, source: {} }
          - { name: vermogen, type: amount, source: { regulation: wet_vermogen, output: vermogen, parameters: { bsn: $bsn } } }
        output:
          - { name: heeft_recht, type: boolean }
          - { name: toelage, type: amount }
        actions:
          - output: heeft_recht
            value:
              operation: AND
              conditions:
                - { operation: EQUALS, subject: $heeft_boom, value: true }
                - { operation: LESS_THAN, subject: $vermogen, value: 1000 }
          - { output: toelage, value: $hoogte }
`;
export const MEANS = `
$id: wet_vermogen
valid_from: 2024-01-01
articles:
  - number: '7'
    text: Het vermogen is het spaargeld.
    machine_readable:
      execution:
        parameters: [{ name: bsn, type: string, required: true }]
        input: [{ name: spaargeld, type: amount, source: {} }]
        output: [{ name: vermogen, type: amount }]
        actions: [{ output: vermogen, value: $spaargeld }]
`;
export const REGULATION = `
$id: regeling_boomtoelage
valid_from: 2025-01-01
articles:
  - number: '2'
    text: De hoogte volgt uit de lengte van de boom.
    machine_readable:
      implements: [{ law: wet_boomtoelage, article: '1', open_term: hoogte }]
      execution:
        parameters: [{ name: lengte, type: number, required: true }]
        output: [{ name: hoogte, type: amount }]
        actions: [{ output: hoogte, value: $lengte }]
`;
export const LAWS = new Map([GRANT, MEANS, REGULATION].map((text): [string, LawDocument[]] => {
  const law = yaml.load(text) as LawDocument;
  return [String(law.$id), [law]];
}));

export const FEATURE = `Feature: Boomtoelage

  # Waarom dit scenario er is
  @basis
  Scenario: Eigenaar met spaargeld
    # entiteit aanvrager [bsn 100000009]: register.heeft_boom
    # vrije opmerking
    Given the calculation date is "2025-06-01"
    Given the following "register" data with key "bsn":
      | bsn       | heeft_boom | spaargeld | schoenmaat |
      | 100000009 | true       | 500       | 41         |
    Given parameter "bsn" is "100000009"
    Given parameter "lengte" is 12
    When I evaluate "heeft_recht" of "wet_boomtoelage"
    Then output "heeft_recht" is true

  Scenario: Zonder boom
    Given the calculation date is "2025-06-01"
    Given the following "register" data with key "bsn":
      | bsn       | heeft_boom | spaargeld | schoenmaat |
      | 100000009 | false      | 500       | 38         |
    Given parameter "bsn" is "100000009"
    Given parameter "lengte" is 12
    When I evaluate "heeft_recht" of "wet_boomtoelage"
    Then output "heeft_recht" is false
`;

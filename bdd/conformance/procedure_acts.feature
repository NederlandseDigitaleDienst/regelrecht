@tier:procedure @tier:provenance
Feature: Acts of a procedure
  As an engine that runs regelrecht laws
  I want to perform the acts of a procedure one after the other
  So that each act runs its hooks on what the acts before it established

  Background:
    Given the calculation date is "2026-03-02"
    Given parameter "oppervlakte" is 40

  Scenario Outline: From an application to an objection against the decision on it
    Given parameter "datum_ontvangst" is "2026-03-02"
    When I perform the act "AANVRAAG" of "vergunning_verleend" of "test_procedure_acts"
    Then the result contains exactly the outputs "uiterste_beslisdatum"
    Then output "uiterste_beslisdatum" equals "2026-04-27"
    When I perform the next act "BESLUIT" of "vergunning_verleend" of "test_procedure_acts"
    Then the result contains exactly the outputs "vergunning_verleend, genomen_op_aanvraag, motivering_nodig"
    Then output "vergunning_verleend" is true
    Then output "genomen_op_aanvraag" equals "test_procedure_acts#2"
    Then output "genomen_op_aanvraag" has reactive provenance
    Given the calculation date is "2026-03-10"
    Given parameter "bekendmaking_datum" is "2026-03-10"
    When I perform the next act "BEKENDMAKING" of "vergunning_verleend" of "test_procedure_acts"
    Then the result contains exactly the outputs "bezwaartermijn_einde"
    Then output "bezwaartermijn_einde" equals "2026-04-21"
    Given the calculation date is "<ontvangen>"
    Given parameter "datum_ontvangst" is "<ontvangen>"
    When I perform the next act "BEZWAAR" of "bezwaar_behandeld" of "test_procedure_acts"
    Then the result contains exactly the outputs "bezwaar_tijdig, bestreden_vergunning_verleend"
    Then output "bezwaar_tijdig" is <tijdig>
    Then output "bestreden_vergunning_verleend" is true

    Examples:
      | ontvangen  | tijdig |
      | 2026-04-21 | true   |
      | 2026-04-22 | false  |

  Scenario: An evaluation performs no act and runs no hook
    When I evaluate outputs "vergunning_verleend" of "test_procedure_acts"
    Then the result contains exactly the outputs "vergunning_verleend"

  Scenario: An act in no procedure runs the hooks on its kind
    Given parameter "dag_van_inspectie" is "2026-03-02"
    When I perform the standalone act "INSPECTIE" of article "8" of "test_procedure_acts"
    Then the result contains exactly the outputs "verslag_uiterlijk"
    Then output "verslag_uiterlijk" equals "2026-03-16"
    When I perform the standalone act "INSPECTIE" of article "2" of "test_procedure_acts"
    Then the execution fails with "requires no fact 'INSPECTIE'"

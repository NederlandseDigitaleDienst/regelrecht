@tier:procedure @tier:provenance
Feature: Acts of a procedure
  As an engine that runs regelrecht laws
  I want to perform the acts of a procedure one after the other
  So that each act runs its hooks on what the acts before it established

  Background:
    Given the calculation date is "2026-03-02"

  Scenario: An application, the decision on it and its announcement each run their own hooks
    Given parameter "oppervlakte" is 40
    Given parameter "datum_ontvangst" is "2026-03-02"
    When I perform the act "AANVRAAG" of "vergunning_verleend" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "uiterste_beslisdatum"
    Then output "uiterste_beslisdatum" equals "2026-04-27"
    When I perform the next act "BESLUIT" of "vergunning_verleend" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "vergunning_verleend, genomen_op_aanvraag, bezwaartermijn_weken"
    Then output "vergunning_verleend" is true
    Then output "vergunning_verleend" has direct provenance
    Then output "genomen_op_aanvraag" equals "test_procedure_permit#1"
    Then output "genomen_op_aanvraag" has reactive provenance
    Given the calculation date is "2026-03-10"
    Given parameter "bekendmaking_datum" is "2026-03-10"
    When I perform the next act "BEKENDMAKING" of "vergunning_verleend" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "bezwaartermijn_einde, bekendgemaakt_besluit"
    # Four weeks from the announcement: the special law shortens the period
    Then output "bezwaartermijn_einde" equals "2026-04-07"
    Then output "bekendgemaakt_besluit" equals "test_procedure_permit#1"

  Scenario Outline: An objection reads the decision it contests and its announcement, and is decided on
    Given parameter "oppervlakte" is 60
    Given parameter "datum_ontvangst" is "2026-03-02"
    When I perform the act "AANVRAAG" of "vergunning_verleend" of "test_procedure_permit"
    When I perform the next act "BESLUIT" of "vergunning_verleend" of "test_procedure_permit"
    Then output "vergunning_verleend" is false
    Given the calculation date is "2026-03-10"
    Given parameter "bekendmaking_datum" is "2026-03-10"
    When I perform the next act "BEKENDMAKING" of "vergunning_verleend" of "test_procedure_permit"
    Given the calculation date is "<ontvangen>"
    Given parameter "datum_ontvangst" is "<ontvangen>"
    When I perform the next act "BEZWAAR" of "bezwaar_ontvankelijk" of "test_procedure_acts"
    Then the execution succeeds
    Then output "bezwaar_tijdig" is <tijdig>
    Then output "bestreden_vergunning_verleend" is false
    # What the hook on the objection gave is a parameter of the decision on it
    When I perform the next act "BESLUIT" of "bezwaar_ontvankelijk" of "test_procedure_acts"
    Then the execution succeeds
    Then the result contains exactly the outputs "bezwaar_ontvankelijk, bezwaartermijn_weken"
    Then output "bezwaar_ontvankelijk" is <tijdig>

    Examples:
      | ontvangen  | tijdig |
      | 2026-04-07 | true   |
      | 2026-04-08 | false  |

  Scenario: The decision gives the outputs of the hooks on it, with the override of the special law
    Given parameter "oppervlakte" is 40
    When I perform the act "BESLUIT" of "vergunning_verleend" of "test_procedure_permit"
    Then the execution succeeds
    # Taken on no application, so the hook on a decision on one stays silent
    Then the result contains exactly the outputs "vergunning_verleend, bezwaartermijn_weken"
    Then output "bezwaartermijn_weken" equals 4
    Then output "bezwaartermijn_weken" has override provenance

  Scenario: An evaluation performs no act and runs no hook
    Given parameter "oppervlakte" is 40
    When I evaluate outputs "vergunning_verleend" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "vergunning_verleend"

  Scenario: An act needs the field that holds its date
    Given parameter "oppervlakte" is 40
    When I perform the act "BEKENDMAKING" of "vergunning_verleend" of "test_procedure_permit"
    Then the execution fails with "bekendmaking_datum"

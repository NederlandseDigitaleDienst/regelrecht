@tier:procedure @tier:provenance
Feature: An act that belongs to no procedure
  As an engine that runs regelrecht laws
  I want to perform an act no transition names
  So that the hooks on its kind run without a procedure around it

  Background:
    Given the calculation date is "2026-03-02"
    Given parameter "adres" is "Voorbeeldstraat 1"

  Scenario: A standalone act runs the hooks on its kind
    Given parameter "dag_van_inspectie" is "2026-03-02"
    When I perform the standalone act "INSPECTIE" of article "3" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "verslag_uiterlijk"
    Then output "verslag_uiterlijk" equals "2026-03-16"
    Then output "verslag_uiterlijk" has reactive provenance

  Scenario: A standalone act needs the field that holds its date
    When I perform the standalone act "INSPECTIE" of article "3" of "test_procedure_permit"
    Then the execution fails with "dag_van_inspectie"

  Scenario: An article performs no standalone act it does not name
    Given parameter "dag_van_inspectie" is "2026-03-02"
    When I perform the standalone act "INSPECTIE" of article "1" of "test_procedure_permit"
    Then the execution fails with "requires no fact 'INSPECTIE'"

  Scenario: A standalone act runs the hooks narrowed to the record it refers to
    Given the following parameters:
      | dag_van_inspectie | 2026-03-02                                                           |
      | act               | {"refers_to": {"basis": "test_procedure_permit#1", "oppervlakte": 40}} |
    When I perform the standalone act "INSPECTIE" of article "3" of "test_procedure_permit"
    Then the execution succeeds
    Then the result contains exactly the outputs "verslag_uiterlijk, inspectie_na_besluit, toegestane_oppervlakte"
    Then output "inspectie_na_besluit" equals "test_procedure_permit#1"
    Then output "toegestane_oppervlakte" equals 40

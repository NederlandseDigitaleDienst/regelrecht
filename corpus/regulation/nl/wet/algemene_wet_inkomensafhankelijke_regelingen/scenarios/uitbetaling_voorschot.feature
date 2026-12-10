Feature: Een voorschot vóór het berekeningsjaar in twaalf termijnen
  Artikel 22, eerste lid: een voorschot dat vóór de aanvang van het
  berekeningsjaar is verleend, wordt uitbetaald in twaalf gelijke termijnen.
  Bedragen in eurocent.

  Background:
    Given the calculation date is "2025-01-01"

  Scenario: Een voorschot dat deelbaar is door twaalf
    Given the following parameters:
      | voorschot | 120000 |
    When I evaluate outputs "aantal_termijnen_voorschot, termijnbedrag_voorschot" of "algemene_wet_inkomensafhankelijke_regelingen"
    Then the execution succeeds
    Then output "aantal_termijnen_voorschot" equals 12
    Then output "termijnbedrag_voorschot" equals 10000

  Scenario: Een termijn wordt niet afgerond
    Given the following parameters:
      | voorschot | 100000 |
    When I evaluate outputs "termijnbedrag_voorschot" of "algemene_wet_inkomensafhankelijke_regelingen"
    Then the execution succeeds
    Then output "termijnbedrag_voorschot" equals 8333.333333333333333333333333

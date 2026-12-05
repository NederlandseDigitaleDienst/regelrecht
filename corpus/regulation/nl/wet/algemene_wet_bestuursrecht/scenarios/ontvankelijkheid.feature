Feature: Whether an objection is admissible
  Awb 7:11 tests the period (6:9), that objection comes first (7:1) and that
  the objector is an interested party (1:2 with 8:1). For an objection that
  came in late, the authority judges whether the objector can reasonably
  not be held at fault (6:11). Both assessments are open terms of 7:11,
  which the authority gives per case as findings. An objection on time
  needs no assessment of fault.

  Background:
    Given the calculation date is "2026-03-12"

  Scenario: An objection on time by an interested party is admissible
    Given the following parameters:
      | bestreden_besluit                         | {"basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}} |
      | bezwaar_of_beroepschrift_tijdig_ingediend | true |
    Given the following findings:
      | indiener_bezwaarschrift_is_belanghebbende | true |
    When I evaluate outputs "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_ontvankelijk" is true

  Scenario: A late objection is admissible when the objector is not at fault
    Given the following parameters:
      | bestreden_besluit                         | {"basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}} |
      | bezwaar_of_beroepschrift_tijdig_ingediend | false |
    Given the following findings:
      | indiener_bezwaarschrift_niet_in_verzuim   | true |
      | indiener_bezwaarschrift_is_belanghebbende | true |
    When I evaluate outputs "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_ontvankelijk" is true

  Scenario: A late objection is not admissible when the objector is at fault
    Given the following parameters:
      | bestreden_besluit                         | {"basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}} |
      | bezwaar_of_beroepschrift_tijdig_ingediend | false |
    Given the following findings:
      | indiener_bezwaarschrift_niet_in_verzuim   | false |
      | indiener_bezwaarschrift_is_belanghebbende | true |
    When I evaluate outputs "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_ontvankelijk" is false

  Scenario: An objection by someone who is no interested party is not admissible
    Given the following parameters:
      | bestreden_besluit                         | {"basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}} |
      | bezwaar_of_beroepschrift_tijdig_ingediend | true |
    Given the following findings:
      | indiener_bezwaarschrift_is_belanghebbende | false |
    When I evaluate outputs "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_ontvankelijk" is false

  Scenario: No objection against a decision taken on objection
    Given the following parameters:
      | bestreden_besluit                         | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {}, "findings": {}, "outputs": {}} |
      | bezwaar_of_beroepschrift_tijdig_ingediend | true |
    Given the following findings:
      | indiener_bezwaarschrift_is_belanghebbende | true |
    When I evaluate outputs "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_ontvankelijk" is false

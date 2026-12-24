Feature: What the announcement of a decision states
  Awb 7:1 says whether objection comes first, 3:47 gives the statutory basis
  of the decision, and 3:45 and 6:23 give the last day of the period. The
  decision is passed by name here, as a hook would read it. A scenario that
  evaluates by output name cannot single out 3:45 for its remedy, because
  6:23 gives outputs under the same names. The hooks read the announcement
  as `act`, the decision it announces as `act.refers_to`.

  Background:
    Given the calculation date is "2026-03-12"

  Scenario: Objection comes first against a decision not taken on objection
    Given the following parameters:
      | besluit | {"basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}} |
    When I evaluate outputs "bezwaar_gaat_voor" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_gaat_voor" is true

  Scenario: No objection against a decision taken on objection
    Given the following parameters:
      | besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {}, "findings": {}, "outputs": {}} |
    When I evaluate outputs "bezwaar_gaat_voor" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_gaat_voor" is false

  Scenario: The announcement states the statutory basis and the last day of the period
    Given the following parameters:
      | act | {"kind": "BEKENDMAKING", "bekendmaking_datum": "2026-03-12", "refers_to": {"article": "fictieve_vergunningswet#3", "basis": "fictieve_vergunningswet#3", "taken_on": "fictieve_vergunningswet#3", "fields": {}, "findings": {}, "outputs": {}}} |
    When I evaluate outputs "termijn_einddatum, wettelijk_voorschrift" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "termijn_einddatum" equals "2026-04-23"
    Then output "wettelijk_voorschrift" equals "fictieve_vergunningswet#3"

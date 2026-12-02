Feature: The earliest version of the Awb in the corpus
  The corpus holds the Awb from 1 April 2002, the earliest state the
  Basiswettenbestand has of it. The act has been in force since 1 January
  1994; for the days before 1 April 2002 the corpus has no version, so the
  Awb is not in force there and a decision whose procedure it defines is
  refused instead of executed on a text that did not hold.

  Scenario: Before the earliest version the Awb has no version in force
    Given the calculation date is "2002-03-31"
    Given parameter "bekendmaking_datum" is "2002-03-29"
    When I evaluate outputs "termijn_startdatum, termijn_einddatum" of "algemene_wet_bestuursrecht"
    Then the execution fails with "not yet in force"

  Scenario: From the earliest version the objection term applies
    Given the calculation date is "2002-04-01"
    Given parameter "bekendmaking_datum" is "2002-04-01"
    When I evaluate outputs "termijn_startdatum, termijn_einddatum" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "termijn_startdatum" equals "2002-04-02"
    Then output "termijn_einddatum" equals "2002-05-13"

  Scenario: Between 2002 and 2021 the version of 2002 holds
    Given the calculation date is "2015-06-01"
    Given parameter "datum_ontvangst" is "2015-06-01"
    When I evaluate outputs "uiterste_beslisdatum, redelijke_beslistermijn_einddatum" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "uiterste_beslisdatum" equals "2015-07-27"
    Then output "redelijke_beslistermijn_einddatum" equals "2015-07-27"

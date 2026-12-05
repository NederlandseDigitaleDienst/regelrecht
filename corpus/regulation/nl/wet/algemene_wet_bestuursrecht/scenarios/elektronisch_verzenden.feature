Feature: Electronic sending only to whom made it known
  An administrative body sends a message electronically only to an addressee
  who explicitly made known that they can be reached that way (Awb 2:8, since
  1 January 2026).

  Background:
    Given the calculation date is "2026-03-02"

  Scenario: An addressee who made it known may receive the message electronically
    Given the following parameters:
      | elektronisch_bereikbaar_kenbaar_gemaakt | true |
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is true

  Scenario: An addressee who did not make it known may not
    Given the following parameters:
      | elektronisch_bereikbaar_kenbaar_gemaakt | false |
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is false

  Scenario: An addressee of whom it is not known may not
    Given the following parameters:
      | elektronisch_bereikbaar_kenbaar_gemaakt | null |
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is false

  Scenario: Whether the addressee made it known is a fact the caller supplies
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is unknown for lack of "elektronisch_bereikbaar_kenbaar_gemaakt"

# FICTIEF testcorpus voor de demo "RR Regelwerk aan de winkel" — geen geldende regelgeving.
# Bedragen in eurocent, met de hand uit de tekst berekend: inkomen tot 110% van de norm telt niet
# mee, van het meerdere 35% over twaalf maanden (beleidsregels art. 2); bijstand is het normbedrag
# min de draagkracht (art. 3); wasmachine € 450 (normbedragen).
Feature: Bijzondere bijstand duurzame gebruiksgoederen Rivierland 2026

  Background:
    Given the calculation date is "2026-12-01"
    And parameter "bsn" is "999990022"
    And parameter "gebruiksgoed" is "wasmachine"
    And parameter "bijstandsnorm_maand" is 110000
    And parameter "kosten_noodzakelijk" is "true"

  @voorbeeld
  Scenario: Een inkomen boven 110% van de norm verlaagt de bijstand met de draagkracht
    Given parameter "netto_inkomen_maand" is 130000
    When I evaluate "bijzondere_bijstand_bedrag" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "bijzondere_bijstand_bedrag" equals 7200

  @voorbeeld
  Scenario: De draagkracht is 35% van het inkomen boven 110% van de norm, over twaalf maanden
    Given parameter "netto_inkomen_maand" is 130000
    When I evaluate "draagkracht" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "draagkracht" equals 37800

  @grensgeval
  Scenario: Een inkomen van precies 110% van de norm geeft het hele normbedrag
    Given parameter "netto_inkomen_maand" is 121000
    When I evaluate "bijzondere_bijstand_bedrag" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "bijzondere_bijstand_bedrag" equals 45000

  @tegenvoorbeeld
  Scenario: Een draagkracht boven het normbedrag geeft geen bijstand
    Given parameter "netto_inkomen_maand" is 150000
    When I evaluate "bijzondere_bijstand_toegekend" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "bijzondere_bijstand_toegekend" is false

  @tegenvoorbeeld
  Scenario: Voor een goed zonder normbedrag wordt op grond van deze beleidsregels niets verleend
    Given parameter "gebruiksgoed" is "televisie"
    And parameter "netto_inkomen_maand" is 110000
    When I evaluate "bijzondere_bijstand_bedrag" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "bijzondere_bijstand_bedrag" equals 0

  @tegenvoorbeeld
  Scenario: Kosten die niet noodzakelijk zijn, geven geen bijstand
    Given parameter "kosten_noodzakelijk" is "false"
    And parameter "netto_inkomen_maand" is 110000
    When I evaluate "bijzondere_bijstand_bedrag" of "demo_beleidsregel_bijzondere_bijstand_rivierland"
    Then output "bijzondere_bijstand_bedrag" equals 0

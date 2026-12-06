# FICTIEF testcorpus voor de demo "RR Regelwerk aan de winkel" — geen geldende regelgeving.
# Bedragen in eurocent, met de hand uit de tekst berekend: kosten van bestaan 95% van de norm
# (verordening art. 3), twaalf maal het meerdere (art. 4 lid 1), daarvan 80% aangewend,
# vermogensgrens € 2.000 (beleidsregels).
Feature: Kwijtschelding gemeentelijke belastingen Ommerkerk 2026

  Background:
    Given the calculation date is "2026-11-01"
    And parameter "bsn" is "999990020"
    And parameter "belastingsoort" is "rioolheffing"
    And parameter "aanslagbedrag" is 38000
    And parameter "vermogen" is 0
    And parameter "bijzondere_omstandigheden" is "false"
    And parameter "netto_bijstandsnorm_maand" is 110000

  @voorbeeld
  Scenario: Een inkomen iets boven de kosten van bestaan geeft gedeeltelijke kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 106000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_ommerkerk"
    Then output "kosten_van_bestaan_maand" equals 104500
    And output "aan_te_wenden_bedrag" equals 14400
    And output "kwijtschelding_bedrag" equals 23600

  @grensgeval
  Scenario: Een inkomen gelijk aan 95% van de norm geeft volledige kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 104500
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_ommerkerk"
    Then output "kwijtschelding_bedrag" equals 38000

  @tegenvoorbeeld
  Scenario: Een inkomen net boven de norm geeft in Ommerkerk geen kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 112000
    When I evaluate "kwijtschelding_toegekend" of "demo_verordening_kwijtschelding_ommerkerk"
    Then output "kwijtschelding_toegekend" is false

  @tegenvoorbeeld
  Scenario: Een vermogen boven de vermogensgrens sluit kwijtschelding uit
    Given parameter "netto_besteedbaar_inkomen_maand" is 104500
    And parameter "vermogen" is 250000
    When I evaluate "kwijtschelding_toegekend" of "demo_verordening_kwijtschelding_ommerkerk"
    Then output "kwijtschelding_toegekend" is false

  @tegenvoorbeeld
  Scenario: Voor de hondenbelasting kan geen kwijtschelding worden verleend
    Given parameter "belastingsoort" is "hondenbelasting"
    And parameter "netto_besteedbaar_inkomen_maand" is 104500
    When I evaluate "belasting_is_kwijtscheldbaar" of "demo_verordening_kwijtschelding_ommerkerk"
    Then output "belasting_is_kwijtscheldbaar" is false

# FICTIEF testcorpus voor de demo "RR Regelwerk aan de winkel" — geen geldende regelgeving.
# Bedragen in eurocent. De verwachte uitkomsten zijn met de hand uit de tekst van de
# verordening en de beleidsregels berekend: kosten van bestaan 100% van de norm (art. 3),
# twaalf maal het meerdere (art. 4 lid 1), daarvan 80% aangewend (beleidsregels art. 1),
# vermogensgrens € 2.000 (beleidsregels art. 2).
Feature: Kwijtschelding gemeentelijke belastingen Vlietdorp 2027

  Background:
    Given the calculation date is "2027-03-01"
    And parameter "bsn" is "999990019"
    And parameter "belastingsoort" is "afvalstoffenheffing"
    And parameter "aanslagbedrag" is 38000
    And parameter "vermogen" is 0
    And parameter "bijzondere_omstandigheden" is "false"

  @voorbeeld
  Scenario: Een inkomen net boven de bijstandsnorm geeft gedeeltelijke kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 112000
    And parameter "netto_bijstandsnorm_maand" is 110000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_vlietdorp"
    Then the execution succeeds
    And output "kosten_van_bestaan_maand" equals 110000
    And output "betalingscapaciteit_jaar" equals 24000
    And output "aan_te_wenden_bedrag" equals 19200
    And output "kwijtschelding_bedrag" equals 18800

  @grensgeval
  Scenario: Een inkomen gelijk aan de kosten van bestaan geeft volledige kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "netto_bijstandsnorm_maand" is 110000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_bedrag" equals 38000

  @tegenvoorbeeld
  Scenario: Een inkomen ruim boven de norm geeft geen kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 150000
    And parameter "netto_bijstandsnorm_maand" is 110000
    When I evaluate "kwijtschelding_toegekend" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_toegekend" is false

  @tegenvoorbeeld
  Scenario: Een vermogen boven de vermogensgrens sluit kwijtschelding uit
    Given parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "netto_bijstandsnorm_maand" is 110000
    And parameter "vermogen" is 250000
    When I evaluate "kwijtschelding_toegekend" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_toegekend" is false

  @grensgeval
  Scenario: Een vermogen precies op de vermogensgrens sluit kwijtschelding niet uit
    Given parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "netto_bijstandsnorm_maand" is 110000
    And parameter "vermogen" is 200000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_bedrag" equals 38000

  @voorbeeld
  Scenario: In bijzondere omstandigheden scheldt het college geheel kwijt, ook boven de vermogensgrens
    Given parameter "netto_besteedbaar_inkomen_maand" is 150000
    And parameter "netto_bijstandsnorm_maand" is 110000
    And parameter "vermogen" is 250000
    And parameter "bijzondere_omstandigheden" is "true"
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_bedrag" equals 38000

  @tegenvoorbeeld
  Scenario: Voor de hondenbelasting kan geen kwijtschelding worden verleend
    Given parameter "belastingsoort" is "hondenbelasting"
    And parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "netto_bijstandsnorm_maand" is 110000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kwijtschelding_bedrag" equals 0

  @tegenvoorbeeld
  Scenario: De hondenbelasting is geen kwijtscheldbare belasting
    Given parameter "belastingsoort" is "hondenbelasting"
    When I evaluate "belasting_is_kwijtscheldbaar" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "belasting_is_kwijtscheldbaar" is false

  @voorbeeld @ronde:2
  Scenario: De kosten van bestaan zijn 100 procent van de bijstandsnorm
    When I evaluate "kosten_van_bestaan_percentage" of "demo_verordening_kwijtschelding_vlietdorp"
    Then output "kosten_van_bestaan_percentage" equals 100

  @voorbeeld @ronde:2
  Scenario: De beleidsregels wenden 80 procent aan en leggen de vermogensgrens op € 2.000
    When I evaluate "aanwendingspercentage" of "demo_beleidsregel_kwijtschelding_vlietdorp"
    Then output "aanwendingspercentage" equals 80
    When I evaluate "vermogensgrens" of "demo_beleidsregel_kwijtschelding_vlietdorp"
    Then output "vermogensgrens" equals 200000

# FICTIEF testcorpus voor de demo "RR Regelwerk aan de winkel" — geen geldende regelgeving.
# Bedragen in eurocent, met de hand uit de tekst berekend: kosten van bestaan 100% van de norm,
# twaalf maal het meerdere, daarvan 80% aangewend (verordening art. 3), vermogensgrens € 2.500
# (uitvoeringsregels art. 1).
Feature: Kwijtschelding waterschapsbelastingen Lage Weiden 2027

  Background:
    Given the calculation date is "2027-03-01"
    And parameter "bsn" is "999990021"
    And parameter "heffing" is "watersysteemheffing_ingezetenen"
    And parameter "aanslagbedrag" is 30000
    And parameter "vermogen" is 0
    And parameter "onbillijkheid_van_overwegende_aard" is "false"
    And parameter "netto_bijstandsnorm_maand" is 110000

  @voorbeeld
  Scenario: Een inkomen net boven de norm geeft gedeeltelijke kwijtschelding
    Given parameter "netto_besteedbaar_inkomen_maand" is 112000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "aan_te_wenden_bedrag" equals 19200
    And output "kwijtschelding_bedrag" equals 10800

  @grensgeval
  Scenario: Een vermogen precies op de vermogensgrens sluit kwijtschelding niet uit
    Given parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "vermogen" is 250000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "kwijtschelding_bedrag" equals 30000

  @tegenvoorbeeld
  Scenario: Een vermogen één cent boven de vermogensgrens sluit kwijtschelding uit
    Given parameter "netto_besteedbaar_inkomen_maand" is 110000
    And parameter "vermogen" is 250001
    When I evaluate "kwijtschelding_toegekend" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "kwijtschelding_toegekend" is false

  @tegenvoorbeeld
  Scenario: Voor een heffing buiten artikel 2 kan geen kwijtschelding worden verleend
    Given parameter "heffing" is "verontreinigingsheffing"
    And parameter "netto_besteedbaar_inkomen_maand" is 110000
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "kwijtschelding_bedrag" equals 0

  @tegenvoorbeeld
  Scenario: De verontreinigingsheffing is geen kwijtscheldbare heffing
    Given parameter "heffing" is "verontreinigingsheffing"
    When I evaluate "heffing_is_kwijtscheldbaar" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "heffing_is_kwijtscheldbaar" is false

  @voorbeeld
  Scenario: Bij een onbillijkheid van overwegende aard scheldt het dagelijks bestuur geheel kwijt
    Given parameter "netto_besteedbaar_inkomen_maand" is 150000
    And parameter "vermogen" is 300000
    And parameter "onbillijkheid_van_overwegende_aard" is "true"
    When I evaluate "kwijtschelding_bedrag" of "demo_verordening_kwijtschelding_lage_weiden"
    Then output "kwijtschelding_bedrag" equals 30000

  @voorbeeld
  Scenario: Wie vorig jaar volledige kwijtschelding kreeg en de toetsing doorstaat, krijgt die zonder verzoek
    Given parameter "vorig_jaar_volledige_kwijtschelding" is "true"
    And parameter "toetsing_inkomen_en_vermogen_positief" is "true"
    When I evaluate "ambtshalve_kwijtschelding" of "demo_beleidsregel_kwijtschelding_lage_weiden"
    Then output "ambtshalve_kwijtschelding" is true

  @tegenvoorbeeld
  Scenario: Zonder positieve toetsing geen kwijtschelding zonder verzoek
    Given parameter "vorig_jaar_volledige_kwijtschelding" is "true"
    And parameter "toetsing_inkomen_en_vermogen_positief" is "false"
    When I evaluate "ambtshalve_kwijtschelding" of "demo_beleidsregel_kwijtschelding_lage_weiden"
    Then output "ambtshalve_kwijtschelding" is false

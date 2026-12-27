@tier:procedure @tier:findings
Feature: The acts of a decision on application, performed one after the other
  The decision is the one on the disabled parking card (BABW, article 49); the
  applicant and the dates are fictional.

  Scenario Outline: A card is applied for, granted, announced and contested
    Given the calculation date is "2026-10-20"
    Given law "algemene_wet_bestuursrecht" is loaded
    Given the following parameters:
      | bsn_aanvrager        | 999990020  |
      | kaart_als_bestuurder | true       |
      | kaart_als_passagier  | false      |
      | dagtekening          | 2026-10-12 |
      | datum_ontvangst      | 2026-10-13 |
    When I perform the act "AANVRAAG" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    # Awb 4:13: eight weeks after the application came in
    Then output "redelijke_beslistermijn_einddatum" equals "2026-12-08"
    Given the following findings:
      | langdurige_loopbeperking                        | true  |
      | continu_afhankelijk_van_hulp_bestuurder         | false |
      | permanent_rolstoelgebonden                      | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen | false |
      | bevoegdheid_tot_verstrekken_gebruikt            | true  |
    When I perform the next act "BESLUIT" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    # Awb 3:46
    Then output "motivering_vereist" is true
    Given the calculation date is "2026-10-22"
    Given parameter "bekendmaking_datum" is "2026-10-22"
    When I perform the next act "BEKENDMAKING" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    # Awb 3:45 and 6:8: the remedy and the last day of the period
    Then output "rechtsmiddel" equals "BEZWAAR"
    Then output "termijn_einddatum" equals "2026-12-03"
    Given the calculation date is "<ontvangen>"
    Given parameter "datum_ontvangst" is "<ontvangen>"
    When I perform the next act "BEZWAAR" of "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    # Awb 6:9
    Then output "bezwaar_of_beroepschrift_tijdig_ingediend" is <tijdig>

    Examples:
      | ontvangen  | tijdig |
      | 2026-12-03 | true   |
      | 2026-12-04 | false  |

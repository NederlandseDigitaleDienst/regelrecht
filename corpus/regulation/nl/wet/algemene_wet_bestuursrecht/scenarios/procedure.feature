@tier:procedure @tier:findings
Feature: The acts of a decision on application, performed one after the other
  The Awb orders the acts: an application leads to a decision (1:3), and a
  decision takes effect once it is announced (3:40, 3:41). Each scenario
  performs those acts in that order, and the hooks of the Awb fire on each. An
  objection then reads the decision it contests, with the end of the period its
  announcement gave (6:7, 6:8, 6:9). The decision is the one on the disabled
  parking card (BABW, article 49); the applicant and the dates are fictional.

  Background:
    Given the calculation date is "2026-10-20"
    Given law "algemene_wet_bestuursrecht" is loaded
    Given the following parameters:
      | bsn_aanvrager        | 999990020  |
      | kaart_als_bestuurder | true       |
      | kaart_als_passagier  | false      |
      | dagtekening          | 2026-10-12 |
      | datum_ontvangst      | 2026-10-13 |

  Scenario: A card is applied for, granted and announced
    When I perform the act "AANVRAAG" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    # Awb 4:13: eight weeks after the application came in
    Then output "redelijke_beslistermijn_einddatum" equals "2026-12-08"
    Given the following findings:
      | langdurige_loopbeperking                        | true  |
      | continu_afhankelijk_van_hulp_bestuurder         | false |
      | permanent_rolstoelgebonden                      | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen | false |
      | bevoegdheid_tot_verstrekken_gebruikt            | true  |
    When I perform the next act "BESLUIT" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    # Awb 3:46 and 6:7
    Then output "motivering_vereist" is true
    Then output "termijn_weken" equals 6
    Given the calculation date is "2026-10-22"
    Given parameter "bekendmaking_datum" is "2026-10-22"
    When I perform the next act "BEKENDMAKING" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    # Awb 3:45 and 6:8: the remedy and the last day of the period
    Then output "rechtsmiddel" equals "BEZWAAR"
    Then output "termijn_einddatum" equals "2026-12-03"

  Scenario Outline: An objection is measured by the announcement of the decision it contests
    When I perform the act "AANVRAAG" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Given the following findings:
      | langdurige_loopbeperking                        | false |
      | continu_afhankelijk_van_hulp_bestuurder         | false |
      | permanent_rolstoelgebonden                      | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen | false |
    When I perform the next act "BESLUIT" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is false
    Given the calculation date is "2026-10-22"
    Given parameter "bekendmaking_datum" is "2026-10-22"
    When I perform the next act "BEKENDMAKING" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Given the calculation date is "<ontvangen>"
    Given parameter "datum_ontvangst" is "<ontvangen>"
    When I perform the next act "BEZWAAR" of "bezwaar_ontvankelijk" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bezwaar_of_beroepschrift_tijdig_ingediend" is <tijdig>
    # Awb 7:10: six weeks from the day after the period ends
    Then output "beslistermijn_bezwaar_einddatum" equals "2027-01-14"

    Examples:
      | ontvangen  | tijdig |
      | 2026-12-03 | true   |
      | 2026-12-04 | false  |

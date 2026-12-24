Feature: Het besluit op de aanvraag om een gehandicaptenparkeerkaart
  Het college van de gemeente waar de gehandicapte als ingezetene is
  ingeschreven, verstrekt de kaart overeenkomstig de criteria van de Regeling
  gehandicaptenparkeerkaart (artikel 49, eerste lid). Of de aanvrager aan die
  criteria voldoet, oordeelt het college na geneeskundig onderzoek. De kaart
  is vijf jaar geldig vanaf de afgifte (artikel 51, eerste lid). Hoe het
  college zijn bevoegdheid gebruikt, zegt het (fictieve) beleid van de
  gemeente: geen kaart naast een geldige. Of de aanvrager er al een heeft,
  stelt het college vast. Hier is dat een vaststelling; in de cel van de
  gemeente koppelt het beleid dat open begrip aan het antwoord van de cel,
  dat haar reductie uit haar besluiten haalt (RFC-048). Bij een weigering op
  de criteria vraagt de engine het niet. Het besluit is een beschikking: de Awb vraagt een
  motivering (3:46) en opent een bezwaartermijn van zes weken (6:7).
  Een kaart wordt niet afgegeven voordat een geneeskundig onderzoek heeft
  plaatsgehad (artikel 2, eerste lid, van de regeling). Dat toetst de
  regeling bij de afgifte, niet bij het besluit; zie
  geneeskundig_onderzoek.feature. De geldigheidsduur rekent artikel 51 ook
  bij de afgifte, vanaf de dag van afgifte.

  Elk scenario toetst ook dat de uitkomsten bij elkaar passen: een verstrekte
  kaart vermeldt de bestuurder of de passagier, een geweigerde geen van beide.

  Background:
    Given the calculation date is "2026-10-20"
    Given law "algemene_wet_bestuursrecht" is loaded

  Scenario: Een bestuurder met een langdurige loopbeperking krijgt een kaart
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | true |
      | kaart_als_passagier                               | false |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | aanvrager_heeft_geldige_gehandicaptenparkeerkaart_volgens_college | false |
      | langdurige_loopbeperking_volgens_college                          | true |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    Then output "kaart_vermeldt_bestuurder" is true
    Then output "kaart_vermeldt_passagier" is false
    When I perform the act "BESLUIT" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    Then output "motivering_vereist" is true
    Then output "motivering_vereist" has reactive provenance
    Then output "termijn_weken" equals 6
    Then output "termijn_weken" has reactive provenance

  Scenario: Zonder loopbeperking of andere ernstige beperking wordt de kaart geweigerd
    # Het geneeskundig onderzoek toont geen beperking die artikel 1 van de
    # regeling noemt.
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | true |
      | kaart_als_passagier                               | false |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | langdurige_loopbeperking_volgens_college                          | false |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is false
    Then output "kaart_vermeldt_passagier" is false
    Then output "kaart_vermeldt_bestuurder" is false
    When I perform the act "BESLUIT" of "gehandicaptenparkeerkaart_verstrekt" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then output "gehandicaptenparkeerkaart_verstrekt" is false
    Then output "motivering_vereist" is true

  Scenario: Een passagier die niet afhankelijk is van de hulp van de bestuurder krijgt geen kaart
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | false |
      | kaart_als_passagier                               | true |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | langdurige_loopbeperking_volgens_college                          | true |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is false
    Then output "kaart_vermeldt_bestuurder" is false
    Then output "kaart_vermeldt_passagier" is false

  Scenario: Wie permanent rolstoelgebonden is, krijgt een kaart als bestuurder en als passagier
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | true |
      | kaart_als_passagier                               | true |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | aanvrager_heeft_geldige_gehandicaptenparkeerkaart_volgens_college | false |
      | langdurige_loopbeperking_volgens_college                          | false |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | true |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    Then output "kaart_vermeldt_bestuurder" is true
    Then output "kaart_vermeldt_passagier" is true

  Scenario: Wie al een geldige kaart heeft, krijgt geen tweede
    # Het fictieve beleid van de gemeente vult de bevoegdheid van lid 1 zo in.
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | true |
      | kaart_als_passagier                               | false |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | aanvrager_heeft_geldige_gehandicaptenparkeerkaart_volgens_college | true |
      | langdurige_loopbeperking_volgens_college                          | true |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is false
    Then output "kaart_vermeldt_bestuurder" is false
    Then output "kaart_vermeldt_passagier" is false

  Scenario: Wie als bestuurder en als passagier vraagt en maar voor een in aanmerking komt, krijgt alleen die letter
    Given the following parameters:
      | bsn_aanvrager                                     | 999990020 |
      | kaart_als_bestuurder                              | true |
      | kaart_als_passagier                               | true |
      | dagtekening                                       | 2026-10-12 |
    Given the following findings:
      | aanvrager_heeft_geldige_gehandicaptenparkeerkaart_volgens_college | false |
      | langdurige_loopbeperking_volgens_college                          | true |
      | continu_afhankelijk_van_hulp_bestuurder_volgens_college           | false |
      | permanent_rolstoelgebonden_volgens_college                        | false |
      | ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college   | false |
    When I evaluate outputs "gehandicaptenparkeerkaart_verstrekt, kaart_vermeldt_bestuurder, kaart_vermeldt_passagier" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "gehandicaptenparkeerkaart_verstrekt" is true
    Then output "kaart_vermeldt_bestuurder" is true
    Then output "kaart_vermeldt_passagier" is false

  Scenario: De kaart is vijf jaar geldig vanaf de dag van afgifte
    # Artikel 51, eerste lid. Het artikel haakt in op de afgifte (AFGIFTE);
    # hier rekent het los, met de afgifte als parameter `act`.
    Given the following parameters:
      | act | {"kind": "AFGIFTE", "dag_van_afgifte": "2026-10-20"} |
    When I evaluate "einde_geldigheidsduur" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "einde_geldigheidsduur" equals "2031-10-19"

  Scenario: De geldigheidsduur loopt vijf jaar vanaf de dag van afgifte, ook over een schrikkeldag
    Given the following parameters:
      | act | {"kind": "AFGIFTE", "dag_van_afgifte": "2027-03-01"} |
    When I evaluate "einde_geldigheidsduur" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "einde_geldigheidsduur" equals "2032-02-29"

  Scenario: Een kaart afgegeven op 29 februari is geldig tot en met 28 februari vijf jaar later
    Given the following parameters:
      | act | {"kind": "AFGIFTE", "dag_van_afgifte": "2028-02-29"} |
    When I evaluate "einde_geldigheidsduur" of "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw"
    Then the execution succeeds
    Then output "einde_geldigheidsduur" equals "2033-02-28"

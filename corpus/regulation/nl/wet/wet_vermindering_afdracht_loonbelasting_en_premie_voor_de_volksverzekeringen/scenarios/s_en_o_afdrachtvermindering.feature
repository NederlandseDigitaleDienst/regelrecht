Feature: Het bedrag aan S&O-afdrachtvermindering in de S&O-verklaring
  Artikel 23. Onze Minister verstrekt een S&O-inhoudingsplichtige die
  speur- en ontwikkelingswerk wil verrichten een S&O-verklaring. Het bedrag
  is 16 percent van loonkosten en kosten, vermeerderd met 20 percent (34 voor
  een starter) tot € 391.020 per kalenderjaar. Bedragen in eurocent.

  Background:
    Given the calculation date is "2026-03-01"

  Scenario: Gemiddeld uurloon uit het referentiejaar en forfaitaire kosten
    Given the following parameters:
      | is_s_en_o_inhoudingsplichtige                          | true |
      | is_speur_en_ontwikkelingswerk                          | true |
      | voornemens_s_en_o_te_verrichten                        | true |
      | kiest_forfaitaire_kosten                               | true |
      | som_eerdere_perioden_kalenderjaar                      | 0 |
      | was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren | false |
      | jaren_met_s_en_o_verklaring_in_die_periode             | 0 |
      | aantal_uren                                            | 1000 |
      | heeft_s_en_o_verklaring_in_referentiejaar              | true |
      | lonen_s_en_o_werknemers_referentiejaar                 | 8000000 |
      | verloonde_uren_referentiejaar                          | 2000 |
    When I evaluate outputs "verstrekt_s_en_o_verklaring, gemiddeld_uurloon, kosten_en_uitgaven, s_en_o_afdrachtvermindering" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "verstrekt_s_en_o_verklaring" is true
    Then output "gemiddeld_uurloon" equals 4800
    Then output "kosten_en_uitgaven" equals 1000000
    Then output "s_en_o_afdrachtvermindering" equals 2088000

  Scenario: Een starter krijgt 34 percent in plaats van 20
    Given the following parameters:
      | is_s_en_o_inhoudingsplichtige                          | true |
      | is_speur_en_ontwikkelingswerk                          | true |
      | voornemens_s_en_o_te_verrichten                        | true |
      | kiest_forfaitaire_kosten                               | true |
      | som_eerdere_perioden_kalenderjaar                      | 0 |
      | was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren | true |
      | jaren_met_s_en_o_verklaring_in_die_periode             | 1 |
      | aantal_uren                                            | 1000 |
      | heeft_s_en_o_verklaring_in_referentiejaar              | true |
      | lonen_s_en_o_werknemers_referentiejaar                 | 8000000 |
      | verloonde_uren_referentiejaar                          | 2000 |
    When I evaluate outputs "is_starter, s_en_o_afdrachtvermindering" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_starter" is true
    Then output "s_en_o_afdrachtvermindering" equals 2900000

  Scenario: Zonder S&O-verklaring in het referentiejaar geldt € 29 per uur
    Given the following parameters:
      | is_s_en_o_inhoudingsplichtige                          | true |
      | is_speur_en_ontwikkelingswerk                          | true |
      | voornemens_s_en_o_te_verrichten                        | true |
      | kiest_forfaitaire_kosten                               | true |
      | som_eerdere_perioden_kalenderjaar                      | 0 |
      | was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren | false |
      | jaren_met_s_en_o_verklaring_in_die_periode             | 0 |
      | aantal_uren                                            | 1000 |
      | heeft_s_en_o_verklaring_in_referentiejaar              | false |
    When I evaluate outputs "gemiddeld_uurloon, s_en_o_afdrachtvermindering" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "gemiddeld_uurloon" equals 2900
    Then output "s_en_o_afdrachtvermindering" equals 1404000

  Scenario: Boven 1.800 uur telt het forfait € 4 per uur en de vermeerdering stopt bij de grens
    Given the following parameters:
      | is_s_en_o_inhoudingsplichtige                          | true |
      | is_speur_en_ontwikkelingswerk                          | true |
      | voornemens_s_en_o_te_verrichten                        | true |
      | kiest_forfaitaire_kosten                               | true |
      | som_eerdere_perioden_kalenderjaar                      | 37000000 |
      | was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren | false |
      | jaren_met_s_en_o_verklaring_in_die_periode             | 0 |
      | aantal_uren                                            | 2000 |
      | heeft_s_en_o_verklaring_in_referentiejaar              | false |
    When I evaluate outputs "kosten_en_uitgaven, s_en_o_afdrachtvermindering" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "kosten_en_uitgaven" equals 1880000
    Then output "s_en_o_afdrachtvermindering" equals 1649200

  Scenario: Zonder S&O-inhoudingsplichtige geen verklaring en geen bedrag
    Given the following parameters:
      | is_s_en_o_inhoudingsplichtige                          | false |
      | is_speur_en_ontwikkelingswerk                          | true |
      | voornemens_s_en_o_te_verrichten                        | true |
      | kiest_forfaitaire_kosten                               | true |
      | som_eerdere_perioden_kalenderjaar                      | 0 |
      | was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren | false |
      | jaren_met_s_en_o_verklaring_in_die_periode             | 0 |
      | aantal_uren                                            | 1000 |
      | heeft_s_en_o_verklaring_in_referentiejaar              | false |
    When I evaluate outputs "verstrekt_s_en_o_verklaring, s_en_o_afdrachtvermindering" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "verstrekt_s_en_o_verklaring" is false
    Then output "s_en_o_afdrachtvermindering" is absent

Feature: Het burgerservicenummer vermelden bij het uitwisselen van gegevens

  Noor en Kim zijn verzonnen. De persoon is de ingang; het nummer is een gegeven
  van die persoon en mag ontbreken.

  Background:
    Given the calculation date is "2025-01-01"

  Scenario: Dienst Toeslagen en de inspecteur wisselen gegevens over Noor uit
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer |
      | Noor    | 999993653           |
    Given the following "instanties" data with key "instantie":
      | instantie        | orgaan_van_publiekrechtelijke_rechtspersoon | met_openbaar_gezag_bekleed | is_degene_aan_wie_nummer_is_toegekend | gebruik_burgerservicenummer_voorgeschreven |
      | Dienst Toeslagen | true                                        | true                       | false                                 | false                                      |
      | inspecteur       | true                                        | true                       | false                                 | false                                      |
    Given the following "uitwisseling" data with key "persoon":
      | persoon | persoonsnummer_gebruikt | ander_persoonsnummer_voorgeschreven | gebruik_onwenselijk_door_bijzondere_omstandigheden |
      | Noor    | true                    | false                               | false                                              |
    Given parameter "verstrekker" is "Dienst Toeslagen"
    Given parameter "ontvanger" is "inspecteur"
    Given parameter "persoon" is "Noor"
    When I evaluate "vermelding_verplicht" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "vermelding_verplicht" is true
    When I evaluate "te_vermelden_burgerservicenummer" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "te_vermelden_burgerservicenummer" contains "999993653"

  # De plicht geldt alleen voor een persoon aan wie een nummer is toegekend.
  Scenario: Kim heeft geen burgerservicenummer
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer |
      | Kim     | null                |
    Given the following "instanties" data with key "instantie":
      | instantie        | orgaan_van_publiekrechtelijke_rechtspersoon | met_openbaar_gezag_bekleed | is_degene_aan_wie_nummer_is_toegekend | gebruik_burgerservicenummer_voorgeschreven |
      | Dienst Toeslagen | true                                        | true                       | false                                 | false                                      |
      | inspecteur       | true                                        | true                       | false                                 | false                                      |
    Given the following "uitwisseling" data with key "persoon":
      | persoon | persoonsnummer_gebruikt | ander_persoonsnummer_voorgeschreven | gebruik_onwenselijk_door_bijzondere_omstandigheden |
      | Kim     | true                    | false                               | false                                              |
    Given parameter "verstrekker" is "Dienst Toeslagen"
    Given parameter "ontvanger" is "inspecteur"
    Given parameter "persoon" is "Kim"
    When I evaluate "vermelding_verplicht" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "vermelding_verplicht" is false
    When I evaluate "te_vermelden_burgerservicenummer" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "te_vermelden_burgerservicenummer" is absent

  # Artikel 11, tweede lid, onderdeel b.
  Scenario: Het nummer is in dit geval onwenselijk
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer |
      | Noor    | 999993653           |
    Given the following "instanties" data with key "instantie":
      | instantie        | orgaan_van_publiekrechtelijke_rechtspersoon | met_openbaar_gezag_bekleed | is_degene_aan_wie_nummer_is_toegekend | gebruik_burgerservicenummer_voorgeschreven |
      | Dienst Toeslagen | true                                        | true                       | false                                 | false                                      |
      | inspecteur       | true                                        | true                       | false                                 | false                                      |
    Given the following "uitwisseling" data with key "persoon":
      | persoon | persoonsnummer_gebruikt | ander_persoonsnummer_voorgeschreven | gebruik_onwenselijk_door_bijzondere_omstandigheden |
      | Noor    | true                    | false                               | true                                               |
    Given parameter "verstrekker" is "Dienst Toeslagen"
    Given parameter "ontvanger" is "inspecteur"
    Given parameter "persoon" is "Noor"
    When I evaluate "vermelding_verplicht" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "vermelding_verplicht" is false
    When I evaluate "te_vermelden_burgerservicenummer" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "te_vermelden_burgerservicenummer" is absent

  # Artikel 1, onderdeel d.
  Scenario: Een webwinkel is geen gebruiker
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer |
      | Noor    | 999993653           |
    Given the following "instanties" data with key "instantie":
      | instantie        | orgaan_van_publiekrechtelijke_rechtspersoon | met_openbaar_gezag_bekleed | is_degene_aan_wie_nummer_is_toegekend | gebruik_burgerservicenummer_voorgeschreven |
      | Dienst Toeslagen | true                                        | true                       | false                                 | false                                      |
      | webwinkel        | false                                       | false                      | false                                 | false                                      |
    Given the following "uitwisseling" data with key "persoon":
      | persoon | persoonsnummer_gebruikt | ander_persoonsnummer_voorgeschreven | gebruik_onwenselijk_door_bijzondere_omstandigheden |
      | Noor    | true                    | false                               | false                                              |
    Given parameter "verstrekker" is "Dienst Toeslagen"
    Given parameter "ontvanger" is "webwinkel"
    Given parameter "persoon" is "Noor"
    When I evaluate "vermelding_verplicht" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "vermelding_verplicht" is false
    When I evaluate "te_vermelden_burgerservicenummer" of "wet_algemene_bepalingen_burgerservicenummer"
    Then output "te_vermelden_burgerservicenummer" is absent

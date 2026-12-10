Feature: Het prijsplafond op de eindfactuur van een kleinverbruiker
  Artikel 2.1, tweede lid: de leverancier hanteert in 2023 het plafondtarief
  in plaats van het contractuele leveringstarief, tot het volumeplafond van
  artikel 2.3. Artikel 5.2: dat geldt als het plafondtarief lager was dan het
  contractuele tarief, en de eindfactuur noemt het bedrag waarmee zij is
  aangepast. Tarieven in euro per eenheid, bedragen in eurocent. Eén
  eindfactuur over heel 2023.

  Background:
    Given the calculation date is "2023-06-01"

  Scenario: Onder het volumeplafond telt alles wat geleverd is
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | true    |
      | geleverde_elektriciteit                    | 2500    |
      | geleverd_gas                               | 1000    |
      | contractueel_leveringstarief_elektriciteit | 0.74755 |
      | contractueel_leveringstarief_gas           | 1.85734 |
    When I evaluate outputs "geleverde_elektriciteit_tot_volumeplafond, geleverd_gas_tot_volumeplafond, aanpassing_eindfactuur_elektriciteit, aanpassing_eindfactuur_gas, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "geleverde_elektriciteit_tot_volumeplafond" equals 2500
    Then output "geleverd_gas_tot_volumeplafond" equals 1000
    Then output "aanpassing_eindfactuur_elektriciteit" equals 125000
    Then output "aanpassing_eindfactuur_gas" equals 100000
    Then output "aanpassing_eindfactuur" equals 225000

  Scenario: Boven het volumeplafond telt alleen de hoeveelheid tot het plafond
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | true    |
      | geleverde_elektriciteit                    | 4000    |
      | geleverd_gas                               | 1500    |
      | contractueel_leveringstarief_elektriciteit | 0.74755 |
      | contractueel_leveringstarief_gas           | 1.85734 |
    When I evaluate outputs "geleverde_elektriciteit_tot_volumeplafond, geleverd_gas_tot_volumeplafond, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "geleverde_elektriciteit_tot_volumeplafond" equals 2900
    Then output "geleverd_gas_tot_volumeplafond" equals 1200
    Then output "aanpassing_eindfactuur" equals 265000

  Scenario: Een contracttarief onder het plafondtarief krijgt geen prijsplafond
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | true    |
      | geleverde_elektriciteit                    | 2500    |
      | geleverd_gas                               | 1000    |
      | contractueel_leveringstarief_elektriciteit | 0.20    |
      | contractueel_leveringstarief_gas           | 1.85734 |
    When I evaluate outputs "prijsplafond_toegepast_elektriciteit, prijsplafond_toegepast_gas, aanpassing_eindfactuur_elektriciteit, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "prijsplafond_toegepast_elektriciteit" is false
    Then output "prijsplafond_toegepast_gas" is true
    Then output "aanpassing_eindfactuur_elektriciteit" equals 0
    Then output "aanpassing_eindfactuur" equals 100000

  Scenario: Een tarief gelijk aan het plafondtarief krijgt geen prijsplafond
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | true    |
      | geleverde_elektriciteit                    | 2500    |
      | geleverd_gas                               | 1000    |
      | contractueel_leveringstarief_elektriciteit | 0.24755 |
      | contractueel_leveringstarief_gas           | 0.85734 |
    When I evaluate outputs "prijsplafond_toegepast_elektriciteit, prijsplafond_toegepast_gas, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "prijsplafond_toegepast_elektriciteit" is false
    Then output "prijsplafond_toegepast_gas" is false
    Then output "aanpassing_eindfactuur" equals 0

  Scenario: Zonder kleinverbruikaansluiting voor gas geldt het plafond alleen voor stroom
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | false   |
      | geleverde_elektriciteit                    | 2500    |
      | geleverd_gas                               | 1000    |
      | contractueel_leveringstarief_elektriciteit | 0.74755 |
      | contractueel_leveringstarief_gas           | 1.85734 |
    When I evaluate outputs "geleverd_gas_tot_volumeplafond, aanpassing_eindfactuur_gas, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "geleverd_gas_tot_volumeplafond" equals 0
    Then output "aanpassing_eindfactuur_gas" equals 0
    Then output "aanpassing_eindfactuur" equals 125000

  Scenario: Meer teruggeleverd dan afgenomen telt als nul
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true    |
      | is_kleinverbruikaansluiting_gas            | true    |
      | geleverde_elektriciteit                    | -300    |
      | geleverd_gas                               | 1000    |
      | contractueel_leveringstarief_elektriciteit | 0.74755 |
      | contractueel_leveringstarief_gas           | 1.85734 |
    When I evaluate outputs "geleverde_elektriciteit_tot_volumeplafond, aanpassing_eindfactuur_elektriciteit" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "geleverde_elektriciteit_tot_volumeplafond" equals 0
    Then output "aanpassing_eindfactuur_elektriciteit" equals 0

  Scenario: Een gangbaar tarief uit 2023 geeft een bedrag met een fractie van een cent
    Given the following parameters:
      | is_kleinverbruikaansluiting_elektriciteit  | true |
      | is_kleinverbruikaansluiting_gas            | true |
      | geleverde_elektriciteit                    | 2500 |
      | geleverd_gas                               | 1000 |
      | contractueel_leveringstarief_elektriciteit | 0.70 |
      | contractueel_leveringstarief_gas           | 2.50 |
    When I evaluate outputs "aanpassing_eindfactuur_elektriciteit, aanpassing_eindfactuur_gas, aanpassing_eindfactuur" of "subsidieregeling_bekostiging_plafond_energietarieven_kleinverbruikers_2023"
    Then the execution succeeds
    Then output "aanpassing_eindfactuur_elektriciteit" equals 113112.5
    Then output "aanpassing_eindfactuur_gas" equals 164266
    Then output "aanpassing_eindfactuur" equals 277378.5

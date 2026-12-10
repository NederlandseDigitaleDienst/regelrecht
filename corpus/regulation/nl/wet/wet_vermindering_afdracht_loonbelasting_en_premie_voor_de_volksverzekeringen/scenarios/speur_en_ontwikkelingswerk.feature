Feature: Wie S&O-inhoudingsplichtige is en welk werk speur- en ontwikkelingswerk is
  Artikel 1, eerste lid, onderdelen l en p, met het vierde lid. Een
  inhoudingsplichtige die een onderneming drijft is S&O-inhoudingsplichtige,
  tenzij hij een publieke kennisinstelling is. Speur- en ontwikkelingswerk is
  systematisch georganiseerd werk in de Europese Unie, direct en uitsluitend
  gericht op technisch-wetenschappelijk onderzoek of technisch nieuwe
  ontwikkeling, en geen marktonderzoek of administratief werk.

  Background:
    Given the calculation date is "2026-03-01"

  Scenario: Een onderneming met personeel die programmatuur ontwikkelt
    Given the following parameters:
      | is_inhoudingsplichtige                               | true  |
      | drijft_onderneming                                   | true  |
      | is_publieke_kennisinstelling                         | false |
      | is_s_en_o_belastingplichtige                         | false |
      | werk_systematisch_georganiseerd                      | true  |
      | werk_verricht_in_lidstaat_eu                         | true  |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | false |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling        | true  |
      | werk_valt_onder_vierde_lid                           | false |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is true
    Then output "is_speur_en_ontwikkelingswerk" is true

  Scenario: Een publieke kennisinstelling is geen S&O-inhoudingsplichtige
    Given the following parameters:
      | is_inhoudingsplichtige                               | true  |
      | drijft_onderneming                                   | true  |
      | is_publieke_kennisinstelling                         | true  |
      | is_s_en_o_belastingplichtige                         | false |
      | werk_systematisch_georganiseerd                      | true  |
      | werk_verricht_in_lidstaat_eu                         | true  |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | true  |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling        | false |
      | werk_valt_onder_vierde_lid                           | false |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is false
    Then output "is_speur_en_ontwikkelingswerk" is false

  Scenario: Marktonderzoek is geen speur- en ontwikkelingswerk
    Given the following parameters:
      | is_inhoudingsplichtige                               | true  |
      | drijft_onderneming                                   | true  |
      | is_publieke_kennisinstelling                         | false |
      | is_s_en_o_belastingplichtige                         | false |
      | werk_systematisch_georganiseerd                      | true  |
      | werk_verricht_in_lidstaat_eu                         | true  |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | true  |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling        | false |
      | werk_valt_onder_vierde_lid                           | true  |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is true
    Then output "is_speur_en_ontwikkelingswerk" is false

  Scenario: Het werk van een S&O-belastingplichtige zonder personeel telt mee
    Given the following parameters:
      | is_inhoudingsplichtige | false |
      | drijft_onderneming | true |
      | is_publieke_kennisinstelling | false |
      | is_s_en_o_belastingplichtige | true |
      | werk_systematisch_georganiseerd | true |
      | werk_verricht_in_lidstaat_eu | true |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | true |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling | false |
      | werk_valt_onder_vierde_lid | false |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is false
    Then output "is_speur_en_ontwikkelingswerk" is true

  Scenario: Werk buiten de Europese Unie telt niet mee
    Given the following parameters:
      | is_inhoudingsplichtige | true |
      | drijft_onderneming | true |
      | is_publieke_kennisinstelling | false |
      | is_s_en_o_belastingplichtige | false |
      | werk_systematisch_georganiseerd | true |
      | werk_verricht_in_lidstaat_eu | false |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | true |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling | false |
      | werk_valt_onder_vierde_lid | false |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is true
    Then output "is_speur_en_ontwikkelingswerk" is false

  Scenario: Werk dat niet systematisch is georganiseerd telt niet mee
    Given the following parameters:
      | is_inhoudingsplichtige | true |
      | drijft_onderneming | true |
      | is_publieke_kennisinstelling | false |
      | is_s_en_o_belastingplichtige | false |
      | werk_systematisch_georganiseerd | false |
      | werk_verricht_in_lidstaat_eu | true |
      | werk_gericht_op_technisch_wetenschappelijk_onderzoek | true |
      | werk_gericht_op_technisch_nieuwe_ontwikkeling | false |
      | werk_valt_onder_vierde_lid | false |
    When I evaluate outputs "is_s_en_o_inhoudingsplichtige, is_speur_en_ontwikkelingswerk" of "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen"
    Then the execution succeeds
    Then output "is_s_en_o_inhoudingsplichtige" is true
    Then output "is_speur_en_ontwikkelingswerk" is false

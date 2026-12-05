# Converted from toeslagen/zorgtoeslagwet_TOESLAGEN-2025-01-01.feature by corpus/demo/tools/convert_features.mjs
# Absence semantics applied by corpus/demo/tools/apply_absent_semantics.mjs (RFC-036)
Feature: Berekening Zorgtoeslag 2025
  Als burger
  Wil ik weten of ik recht heb op zorgtoeslag
  Zodat ik de juiste toeslag kan ontvangen

  Background:
    Given the calculation date is "2025-02-01"
    And parameter "bsn" is "999993653"

  Scenario: Persoon onder 18 heeft geen recht op zorgtoeslag
    # corrected: POC data: born 2007-01-01, the person is 18 on the calculation date 2025-02-01 and a verzekerde from that date (Wzt art. 1 lid 1 onder c); born 2008-01-01 makes the person the minor the scenario names
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | VRIJ   | GEEN            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 2008-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 0                         | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 0         | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "voldoet_aan_voorwaarden, hoogte_toeslag" of "zorgtoeslagwet"
    Then output "voldoet_aan_voorwaarden" is false
    And output "hoogte_toeslag" is absent

  Scenario: Persoon boven 18 heeft recht op zorgtoeslag
    # corrected: lid 2 makes the normpremie a percentage of the drempelinkomen, a fixed
    # amount (1,896% of 28.200,96 = 534,69), not of the income up to it; the expected
    # value encoded the old reading and the old drempelinkomen (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 2005-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 79547                     | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 0         | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "hoogte_toeslag" of "zorgtoeslagwet"
    Then output "hoogte_toeslag" equals 157731

  Scenario: Alleenstaande met laag inkomen heeft recht op zorgtoeslag
    # corrected: lid 2 makes the normpremie a percentage of the drempelinkomen, a fixed
    # amount (1,896% of 28.200,96 = 534,69), not of the income up to it; the expected
    # value encoded the old reading and the old drempelinkomen (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 1998-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 20000                     | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 10000     | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "is_verzekerde_zorgtoeslag, hoogte_toeslag" of "zorgtoeslagwet"
    Then output "is_verzekerde_zorgtoeslag" is true
    And output "hoogte_toeslag" equals 157731

  Scenario: Alleenstaande boven het drempelinkomen krijgt een afgebouwde zorgtoeslag
    # Art. 2 lid 2 en 3: 2.112 - (1,896% x 28.200,96 + 13,7% x (36.000 - 28.200,96))
    # = 2.112 - 534,69 - 1.068,47 = 508,84
    # corrected: lid 2 makes the normpremie a percentage of the drempelinkomen, a fixed
    # amount (1,896% of 28.200,96 = 534,69), not of the income up to it; the expected
    # value encoded the old reading and the old drempelinkomen (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 1998-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 3600000                   | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 0         | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "is_verzekerde_zorgtoeslag, hoogte_toeslag" of "zorgtoeslagwet"
    Then output "is_verzekerde_zorgtoeslag" is true
    And output "hoogte_toeslag" equals 50884

  Scenario: Alleenstaande ver boven het drempelinkomen heeft een zorgtoeslag van nul
    # Art. 2 lid 1: de normpremie (534,69 + 13,7% x 11.799,04 = 2.151,16) is hoger dan
    # de standaardpremie, dus geen verschil om uit te keren
    # corrected: lid 2 makes the normpremie a percentage of the drempelinkomen, a fixed
    # amount (1,896% of 28.200,96 = 534,69), not of the income up to it; the expected
    # value encoded the old reading and the old drempelinkomen (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 1998-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 4000000                   | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 0         | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "is_verzekerde_zorgtoeslag, hoogte_toeslag" of "zorgtoeslagwet"
    Then output "is_verzekerde_zorgtoeslag" is true
    And output "hoogte_toeslag" equals 0

  # Art. 2 lid 4: partner die geen verzekerde is geeft vijftig procent van het lid-1-bedrag.
  # Partner 999200003 heeft polis_status null (geen actieve zorgverzekering, geen
  # verdragsverzekering), dus zvw.is_verzekerde is false voor die bsn.
  Scenario: Partner die geen verzekerde is geeft de helft van de zorgtoeslag
    # corrected: (2 x 2.112 - 4,273% of 28.200,96) x 0,5 = 1.509,4865, rounded 150949;
    # the expected value encoded the old reading of lid 2 (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
      | 999200003 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 1998-01-01    | HUWELIJK          | 999200003   | []                | []             | NEDERLAND     |               | null  | []           |                       |
      | 999200003 | 1998-01-01    | HUWELIJK          | 999993653   | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 20000                     | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 10000     | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
      | 999200003 | null         | null        |
    When I evaluate outputs "hoogte_toeslag" of "zorgtoeslagwet"
    Then output "hoogte_toeslag" equals 150949

  Scenario: Persoon met studiefinanciering heeft recht op zorgtoeslag
    # corrected: lid 2 makes the normpremie a percentage of the drempelinkomen, a fixed
    # amount (1,896% of 28.200,96 = 534,69), not of the income up to it; the expected
    # value encoded the old reading and the old drempelinkomen (issue #1429)
    Given the following "DJI" data with key "bsn" for law "penitentiaire_beginselenwet":
      | bsn       | status | inrichting_type |
      | 999993653 | null   | null            |
    And the following "RvIG" data with key "bsn" for law "wet_brp":
      | bsn       | geboortedatum | partnerschap_type | partner_bsn | kinderen_gegevens | ouder_adressen | land_verblijf | nationaliteit | adres | medebewoners | partner_geboortedatum |
      | 999993653 | 2004-01-01    | GEEN              | null        | []                | []             | NEDERLAND     |               | null  | []           |                       |
    And the following "BELASTINGDIENST" data with key "bsn" for law "wet_inkomstenbelasting":
      | bsn       | loon_uit_dienstbetrekking | uitkeringen_en_pensioenen | winst_uit_onderneming | resultaat_overige_werkzaamheden | eigen_woning | reguliere_voordelen | vervreemdingsvoordelen | spaargeld | beleggingen | onroerend_goed | schulden | persoonsgebonden_aftrek | partner_loon_uit_dienstbetrekking | partner_uitkeringen_en_pensioenen | partner_winst_uit_onderneming | partner_resultaat_overige_werkzaamheden | partner_eigen_woning | partner_reguliere_voordelen | partner_vervreemdingsvoordelen | partner_spaargeld | partner_beleggingen | partner_onroerend_goed | partner_schulden | partner_buitenlands_inkomen | buitenlands_inkomen |
      | 999993653 | 15000                     | 0                         | 0                     | 0                               | 0            | 0                   | 0                      | 0         | 0           | 0              | 0        | 0                       | 0                                 | 0                                 | 0                             | 0                                       | 0                    | 0                           | 0                              | 0                 | 0                   | 0                      | 0                | 0                           | 0                   |
    And the following "CBS" data with key "bsn" for law "wet_op_het_centraal_bureau_voor_de_statistiek":
      | bsn       | verwachting_65 |
      | 999993653 | 20.5           |
    And the following "RVZ" data with key "bsn" for law "zvw":
      | bsn       | polis_status | registratie |
      | 999993653 | ACTIEF       | null        |
    When I evaluate outputs "is_verzekerde_zorgtoeslag, hoogte_toeslag" of "zorgtoeslagwet"
    Then output "is_verzekerde_zorgtoeslag" is true
    And output "hoogte_toeslag" equals 157731

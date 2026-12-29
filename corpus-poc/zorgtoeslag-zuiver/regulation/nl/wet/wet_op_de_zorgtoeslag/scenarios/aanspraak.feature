Feature: Aanspraak op zorgtoeslag, in de woorden van de wet

  Noor en Sam zijn verzonnen. De tabellen staan voor wat een registratie of
  een andere organisatie antwoordt, op de dag van de berekening. Het
  burgerservicenummer staat alleen daar: geen bepaling vraagt erom.

  Het minimumloon staat in een tabel per persoon omdat een tabel een sleutel
  nodig heeft; het is geen eigenschap van Noor. Bron: Staatscourant 2024, 33625.

  Background:
    Given the calculation date is "2025-01-01"
    Given law "algemene_wet_inkomensafhankelijke_regelingen" is loaded
    Given law "algemene_wet_inzake_rijksbelastingen" is loaded
    Given law "wet_inkomstenbelasting_2001" is loaded
    Given law "zorgverzekeringswet" is loaded
    Given law "regeling_standaardpremie" is loaded

  Scenario: Noor woont alleen en heeft een laag inkomen
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 79547           | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 157342.739712

  # Artikel 21, onderdeel e, van de Algemene wet inzake rijksbelastingen.
  Scenario: Noor heeft geen aanslag, het loon telt
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | false                                  | 0               | 3000000         |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 135501.213312

  Scenario: Noor is zeventien
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2007-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 79547           | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  # Artikel 1, onderdeel c: pas vanaf de eerste dag van de maand erna.
  Scenario: Noor werd deze maand achttien
    Given the calculation date is "2025-01-31"
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2007-01-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 79547           | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  Scenario: Noor werd vorige maand achttien
    Given the calculation date is "2025-02-01"
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2007-01-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 79547           | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 157342.739712

  # De zorgverzekering is dan opgeschort: artikel 24, derde lid, van de Zorgverzekeringswet.
  Scenario: Noor zit in het buitenland in detentie
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | true                         |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 79547           | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  Scenario: Noor en Sam zijn getrouwd en hebben samen een inkomen van 40.000 euro
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 142180.797856

  # Een geregistreerd partnerschap staat gelijk aan een huwelijk.
  Scenario: Noor en Sam zijn geregistreerde partners
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | Sam                       | 2020-05-01                     | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 142180.797856

  Scenario: Noor en Sam hebben een samenlevingscontract
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | Sam                      |
    Given the following "samenlevingscontract" data with key "belastingplichtige":
      | belastingplichtige | beiden_meerderjarig | contractpartner_ongehuwd | op_zelfde_woonadres_als_contractpartner |
      | Noor               | true                | true                     | true                                    |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 142180.797856

  # Artikel 3, tweede lid, onderdeel a, van de Awir.
  Scenario: Noor en Sam zijn niet getrouwd maar hebben samen een kind
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | Sam                         | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 142180.797856

  # Artikel 5 van de Awir: Sam telt pas vanaf de volgende maand als partner.
  Scenario: Noor trouwt halverwege de maand
    Given the calculation date is "2025-03-20"
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2025-03-10   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | 2025-03-10            | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | false                                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
      | Sam                | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 157342.739712

  # Artikel 2, vierde lid: de helft.
  Scenario: Sam is geen verzekerde
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | false                              | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 71090.398928

  # Artikel 4a. Het getal voor België in 2025 staat in Staatscourant 2024, 35698.
  Scenario: Sam woont in België en is verdragsgerechtigd
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | false                              | false               | true                    | false                               | false                        |
    Given the following "verdragsgerechtigden" data with key "persoon":
      | persoon | recht_op_zorg_krachtens_verordening_of_verdrag | verzekerd_krachtens_wet_langdurige_zorg | verhoudingsgetal_woonland |
      | Sam     | true                                           | false                                   | 0.7981                    |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 99539.517856

  Scenario: Noor en Sam hebben samen te veel vermogen
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
      | Sam        | true                                   | 0               | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 10000000           | 0               | true                                 |
      | Sam                | 9000000            | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  Scenario: Samen te veel vermogen, maar niet het hele jaar partners
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | false                                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
      | Sam        | true                                   | 0               | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 10000000           | 0               | false                                |
      | Sam                | 9000000            | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 301022.324256

  # Leeskeuze bij artikel 3, eerste lid: de eigen grens geldt ook met een partner.
  Scenario: Noor zit boven de eigen grens, samen blijven ze onder de gezamenlijke
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
      | Sam        | true                                   | 0               | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 15000000           | 0               | true                                 |
      | Sam                | 0                  | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  # Zelfde leeskeuze: alleen de eigen grens van degene over wie de vraag gaat, wordt getoetst.
  Scenario: Alleen Sam zit boven de eigen grens
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | true                                    |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
      | Sam        | true                                   | 0               | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | true                                 |
      | Sam                | 15000000           | 0               | true                                 |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 301022.324256

  # Artikel 3, zesde lid, van de Awir: op verzoek, voor de duur van de opname.
  Scenario: Sam is opgenomen en ze willen geen partners meer zijn
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
      | Sam     | 999993654           | 1990-03-02    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
      | Sam     | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | Sam        | 2020-05-01   | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | Sam                 | true                                 |
    Given the following "uitzonderingen_partner" data with key "belanghebbende":
      | belanghebbende | is_bloed_of_aanverwant_eerste_graad | pleeg_of_kinderbijslagkind_met_gezamenlijk_verzoek |
      | Noor           | false                               | false                                              |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "berekeningsjaar" data with key "persoon":
      | persoon | gehele_berekeningsjaar_dezelfde_partner |
      | Noor    | false                                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2500000         | 0               |
      | Sam        | true                                   | 1500000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
      | Sam     | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 0                  | 0               | false                                |
      | Sam                | 0                  | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
      | Sam            | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is true
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" equals 157342.739712

  Scenario: Noor heeft alleen te veel vermogen
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 15000000           | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  # Schulden tellen pas boven 3.800 euro: artikel 5.3, derde lid, onderdeel f, van de Wet inkomstenbelasting 2001.
  Scenario: Een schuld onder de drempel verlaagt het vermogen niet
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 14300000           | 300000          | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 0                     |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

  # Artikel 7, vijfde lid, van de Awir: buitenlandse schulden tellen mee in dezelfde grondslag, met dezelfde drempel.
  Scenario: Een buitenlandse schuld onder de drempel verlaagt het vermogen ook niet
    Given the following "personen" data with key "persoon":
      | persoon | burgerservicenummer | geboortedatum |
      | Noor    | 999993653           | 2004-06-15    |
    Given the following "zorgverzekering" data with key "persoon":
      | persoon | risico_gedekt_door_zorgverzekering | vergoeding_verleend | woont_in_het_buitenland | justitie_verantwoordelijk_voor_zorg | buiten_nederland_in_detentie |
      | Noor    | true                               | false               | false                   | false                               | false                        |
    Given the following "burgerlijke_staat" data with key "belastingplichtige":
      | belastingplichtige | gehuwd_met | dag_huwelijk | geregistreerd_partner_van | dag_geregistreerd_partnerschap | echtgenoot_heeft_oudere_verbintenis | van_tafel_en_bed_gescheiden | verzoek_tot_echtscheiding_ingediend | samenlevingscontract_met |
      | Noor               | null       | null         | null                      | null                           | false                               | false                       | false                               | null                     |
    Given the following "huisgenoten" data with key "belanghebbende":
      | belanghebbende | huisgenoot_kind_uit_relatie | huisgenoot_erkend_kind | huisgenoot_pensioenpartner | huisgenoot_gezamenlijke_woning | huisgenoot_met_minderjarig_kind | huisgenoot_partner_vorig_jaar |
      | Noor           | null                        | null                   | null                       | null                           | null                            | null                          |
    Given the following "eerder_partnerschap" data with key "belanghebbende":
      | belanghebbende | eerdere_partner_in_berekeningsjaar | partner_voor_opname | verzoek_geen_partners_tijdens_opname |
      | Noor           | null                               | null                | false                                |
    Given the following "wijzigingen_deze_maand" data with key "belanghebbende":
      | belanghebbende | dag_wijziging_partner | partner_voor_wijziging |
      | Noor           | null                  | null                   |
    Given the following "inkomen" data with key "betrokkene":
      | betrokkene | aanslag_inkomstenbelasting_vastgesteld | verzamelinkomen | belastbaar_loon |
      | Noor       | true                                   | 2000000         | 0               |
    Given the following "buitenlands_inkomen" data with key "persoon":
      | persoon | niet_in_nederland_belastbaar_inkomen |
      | Noor    | 0                                    |
    Given the following "vermogen" data with key "belastingplichtige":
      | belastingplichtige | waarde_bezittingen | waarde_schulden | gehele_kalenderjaar_dezelfde_partner |
      | Noor               | 14300000           | 0               | false                                |
    Given the following "buitenlands_vermogen" data with key "belanghebbende":
      | belanghebbende | buitenlandse_bezittingen | buitenlandse_schulden |
      | Noor           | 0                        | 300000                |
    Given the following "minimumloon" data with key "persoon":
      | persoon | minimumloon_per_maand_in_januari |
      | Noor    | 219180                           |
    Given parameter "persoon" is "Noor"
    When I evaluate "aanspraak_op_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "aanspraak_op_zorgtoeslag" is false
    When I evaluate "hoogte_zorgtoeslag" of "wet_op_de_zorgtoeslag"
    Then output "hoogte_zorgtoeslag" is absent

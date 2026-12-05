Feature: Whether an appeal is admissible, and what the judgment puts in place
  Awb 8:70 tests the period (6:9) and, for an appeal that came in late,
  whether the appellant can reasonably not be held at fault (6:11). The
  court makes that assessment per case, as a finding. The contested decision
  is a decision on an objection (7:1), passed by name as a decision value.
  A judgment that does not decide the case itself puts no decision in place
  (8:72, third paragraph, under b).

  Background:
    Given the calculation date is "2027-01-11"

  Scenario: A late appeal is not admissible when the appellant is at fault
    Given the following parameters:
      | bezwaar_of_beroepschrift_tijdig_ingediend | false |
      | bestreden_besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {"bezwaar_of_beroepschrift_tijdig_ingediend": true}, "findings": {}, "outputs": {"bezwaar_ontvankelijk": true, "heroverweging_geeft_aanleiding": false, "bestreden_besluit_herroepen": false, "nieuw_besluit": null}} |
    Given the following findings:
      | indiener_beroepschrift_niet_in_verzuim | false |
    When I evaluate outputs "uitspraak_strekt_tot, bestreden_besluit_vernietigd, uitspraak_in_de_plaats, primair_besluit_in_de_plaats" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "beroep_ontvankelijk" is false
    Then output "uitspraak_strekt_tot" equals "niet-ontvankelijkverklaring van het beroep"
    Then output "bestreden_besluit_vernietigd" is false
    Then output "primair_besluit_in_de_plaats" is absent

  Scenario: A late appeal is admissible when the appellant is not at fault
    Given the following parameters:
      | bezwaar_of_beroepschrift_tijdig_ingediend | false |
      | bestreden_besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {"bezwaar_of_beroepschrift_tijdig_ingediend": true}, "findings": {}, "outputs": {"bezwaar_ontvankelijk": true, "heroverweging_geeft_aanleiding": false, "bestreden_besluit_herroepen": false, "nieuw_besluit": null}} |
    Given the following findings:
      | indiener_beroepschrift_niet_in_verzuim | true |
      | indiener_is_belanghebbende | true |
      | rechtsregel_geschonden | false |
    When I evaluate outputs "uitspraak_strekt_tot, bestreden_besluit_vernietigd, uitspraak_in_de_plaats, primair_besluit_in_de_plaats" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "beroep_ontvankelijk" is true
    Then output "uitspraak_strekt_tot" equals "ongegrondverklaring van het beroep"
    Then output "uitspraak_in_de_plaats" is absent
    Then output "primair_besluit_in_de_plaats" is absent

  Scenario: Without an assessment of fault there is no judgment on a late appeal
    Given the following parameters:
      | bezwaar_of_beroepschrift_tijdig_ingediend | false |
      | bestreden_besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {"bezwaar_of_beroepschrift_tijdig_ingediend": true}, "findings": {}, "outputs": {"bezwaar_ontvankelijk": true, "heroverweging_geeft_aanleiding": false, "bestreden_besluit_herroepen": false, "nieuw_besluit": null}} |
    When I evaluate outputs "uitspraak_strekt_tot, bestreden_besluit_vernietigd, uitspraak_in_de_plaats, primair_besluit_in_de_plaats" of "algemene_wet_bestuursrecht"
    Then the execution fails with "indiener_beroepschrift_niet_in_verzuim"

  Scenario: An appeal on time needs no assessment of fault
    Given the following parameters:
      | bezwaar_of_beroepschrift_tijdig_ingediend | true |
      | bestreden_besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {"bezwaar_of_beroepschrift_tijdig_ingediend": true}, "findings": {}, "outputs": {"bezwaar_ontvankelijk": true, "heroverweging_geeft_aanleiding": false, "bestreden_besluit_herroepen": false, "nieuw_besluit": null}} |
    Given the following findings:
      | indiener_is_belanghebbende | true |
      | rechtsregel_geschonden | false |
    When I evaluate outputs "uitspraak_strekt_tot, bestreden_besluit_vernietigd, uitspraak_in_de_plaats, primair_besluit_in_de_plaats" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "beroep_ontvankelijk" is true

  Scenario: A well-founded appeal whose legal effects stay puts no decision in place
    Given the following parameters:
      | bezwaar_of_beroepschrift_tijdig_ingediend | true |
      | bestreden_besluit | {"basis": "algemene_wet_bestuursrecht#7:11", "taken_on": "algemene_wet_bestuursrecht#7:11", "fields": {"bezwaar_of_beroepschrift_tijdig_ingediend": true}, "findings": {}, "outputs": {"bezwaar_ontvankelijk": true, "heroverweging_geeft_aanleiding": false, "bestreden_besluit_herroepen": false, "nieuw_besluit": null}} |
    Given the following findings:
      | indiener_is_belanghebbende | true |
      | rechtsregel_geschonden | true |
      | geschonden_rechtsregel | artikel 7:12, eerste lid, van de Algemene wet bestuursrecht |
      | rechtsgevolgen_in_stand | true |
    When I evaluate outputs "uitspraak_strekt_tot, bestreden_besluit_vernietigd, uitspraak_in_de_plaats, primair_besluit_in_de_plaats" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "bestreden_besluit_vernietigd" is true
    Then output "uitspraak_in_de_plaats" is absent
    Then output "primair_besluit_in_de_plaats" is absent

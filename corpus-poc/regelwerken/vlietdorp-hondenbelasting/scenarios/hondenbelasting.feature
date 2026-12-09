# FICTIEF testcorpus voor de demo "RR Regelwerk aan de winkel" — geen geldende regelgeving.
# Bedragen in eurocent, met de hand uit de tekst berekend: € 84 voor de eerste hond, € 126 voor
# de tweede, € 168 voor elke volgende (art. 5 lid 1); vrijgestelde hulphonden tellen niet mee
# (art. 4 en art. 5 lid 2); ontheffing naar twaalfde gedeelten (beleidsregel art. 1).
# Het aantal honden komt uit de hondenregistratie (een register), niet uit de aanvraag.
# Een scenario met @ronde:N kwam er in ronde N bij; zonder die tag hoort het er sinds ronde 1 bij.
Feature: Hondenbelasting Vlietdorp 2027

  Background:
    Given the calculation date is "2027-03-01"
    And parameter "bsn" is "099990023"

  @voorbeeld
  Scenario: Eén hond
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 1             | 0                 |
    When I evaluate "belastingbedrag" of "demo_verordening_hondenbelasting_vlietdorp"
    Then output "belastingbedrag" equals 8400

  @voorbeeld
  Scenario: Twee honden
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 2             | 0                 |
    When I evaluate "belastingbedrag" of "demo_verordening_hondenbelasting_vlietdorp"
    Then output "belastingbedrag" equals 21000

  @voorbeeld
  Scenario: Drie honden
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 3             | 0                 |
    When I evaluate "belastingbedrag" of "demo_verordening_hondenbelasting_vlietdorp"
    Then output "belastingbedrag" equals 37800

  @grensgeval
  Scenario: Alleen een hulphond is vrijgesteld
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 1             | 1                 |
    When I evaluate "belastingbedrag" of "demo_verordening_hondenbelasting_vlietdorp"
    Then output "belastingbedrag" equals 0

  @grensgeval @ronde:2
  Scenario: Een hulphond telt niet mee voor de rangorde van een andere hond
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 2             | 1                 |
    When I evaluate "belastingbedrag" of "demo_verordening_hondenbelasting_vlietdorp"
    Then output "belastingbedrag" equals 8400

  @voorbeeld @ronde:2
  Scenario: Ontheffing naar tijdsgelang na het einde van het houden van een hond
    Given the following "hondenregistratie" data with key "bsn" for law "demo_verordening_hondenbelasting_vlietdorp":
      | bsn       | aantal_honden | aantal_hulphonden |
      | 099990023 | 1             | 0                 |
    And parameter "resterende_volle_maanden" is 6
    When I evaluate "ontheffing_bedrag" of "demo_beleidsregel_hondenbelasting_vlietdorp"
    Then output "ontheffing_bedrag" equals 4200

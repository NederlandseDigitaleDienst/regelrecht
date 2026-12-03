@tier:core
Feature: An override applies while the version in force declares it — RFC-007
  An override belongs to the version of the regelwerk that declares it. On a
  calculation date the engine applies the overrides that the version in force
  on that date declares: one a later version drops still applies to the dates
  before it, and one a later version adds does not apply to them.

  The fictional special rule overrides the amount of the general rule in its
  version of 2024 and the supplement in its version of 2026.

  Scenario: An override that a later version drops applies to an earlier date
    Given the calculation date is "2025-06-01"
    When I evaluate "uitkomst_bedrag" of "test_override_bijzonder"
    Then the execution succeeds
    Then output "uitkomst_bedrag" equals 250

  Scenario: An override that a later version adds does not apply to an earlier date
    Given the calculation date is "2025-06-01"
    When I evaluate "uitkomst_toeslag" of "test_override_bijzonder"
    Then the execution succeeds
    Then output "uitkomst_toeslag" equals 10

  Scenario: The general rule stands once the version in force drops the override
    Given the calculation date is "2026-06-01"
    When I evaluate "uitkomst_bedrag" of "test_override_bijzonder"
    Then the execution succeeds
    Then output "uitkomst_bedrag" equals 100

  Scenario: An override applies from the version that adds it
    Given the calculation date is "2026-06-01"
    When I evaluate "uitkomst_toeslag" of "test_override_bijzonder"
    Then the execution succeeds
    Then output "uitkomst_toeslag" equals 20

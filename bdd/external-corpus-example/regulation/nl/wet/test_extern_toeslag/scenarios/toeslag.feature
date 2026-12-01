Feature: A regelwerk of an outside corpus reads one from corpus/regulation
  The example caller of the reusable BDD workflow runs this as bucket A, with
  corpus/regulation loaded beside it. test_extern_toeslag is fictional; it
  doubles the standaardpremie that regeling_standaardpremie of the central
  corpus sets for 2024 (1.987 euro).

  Scenario: The toeslag is twice the standaardpremie of the central corpus
    Given the calculation date is "2024-06-01"
    When I evaluate "toeslag" of "test_extern_toeslag"
    Then the execution succeeds
    Then output "toeslag" equals 397400

@tier:core
Feature: Typing of a parameter value — bdd/grammar.yaml value_typing
  The language writes the same value three ways: `is "42"`, `is 42`, and a
  table cell. All three name the same value: the content decides what it is,
  and the quotes are only there because the language has no bare form for a
  boolean or a date. Two forms are text whatever they hold: a table cell in
  double quotes, and digits behind a leading zero, which as a number would
  lose the zero.

  The engine then holds the value against the type its field declares
  (RFC-055). A field declared `number` refuses text, which shows what the step
  delivered. A field declared `string` takes an integer as its text, so an
  identifier written without quotes is still the code it denotes; a decimal it
  refuses.

  Background:
    Given the calculation date is "2025-01-01"

  Scenario: A quoted number is a number
    Given parameter "getal" is "42"
    When I evaluate outputs "getal_is_42" of "test_value_typing"
    Then the execution succeeds
    Then output "getal_is_42" is true

  Scenario: A bare number is the same number
    Given parameter "getal" is 42
    When I evaluate outputs "getal_is_42" of "test_value_typing"
    Then the execution succeeds
    Then output "getal_is_42" is true

  Scenario: A table cell reads the same way
    Given the following parameters:
      | getal | 42 |
    When I evaluate outputs "getal_is_42" of "test_value_typing"
    Then the execution succeeds
    Then output "getal_is_42" is true

  Scenario: A table cell in double quotes is text, whatever it looks like
    Given the following parameters:
      | getal | "42" |
    When I evaluate outputs "getal_is_42" of "test_value_typing"
    Then the execution fails with "expected number for parameter 'getal'"

  Scenario: A value that is not a number literal stays text
    Given parameter "getal" is "GM0384"
    When I evaluate outputs "getal_is_42" of "test_value_typing"
    Then the execution fails with "expected number for parameter 'getal'"

  Scenario: An integer enters a field declared string as its text
    Given parameter "tekst" is 42
    When I evaluate outputs "tekst_is_42" of "test_value_typing"
    Then the execution succeeds
    Then output "tekst_is_42" is true

  Scenario: An integer in a table cell enters a field declared string as its text
    Given the following parameters:
      | tekst | 42 |
    When I evaluate outputs "tekst_is_42" of "test_value_typing"
    Then the execution succeeds
    Then output "tekst_is_42" is true

  Scenario: A decimal does not enter a field declared string
    Given parameter "tekst" is 1.5
    When I evaluate outputs "tekst_is_42" of "test_value_typing"
    Then the execution fails with "expected string for parameter 'tekst'"

  Scenario: Digits behind a leading zero stay a code
    Given parameter "tekst" is "014"
    When I evaluate outputs "tekst_is_code, tekst_is_14" of "test_value_typing"
    Then the execution succeeds
    Then output "tekst_is_code" is true
    Then output "tekst_is_14" is false

  Scenario: A table cell keeps the leading zero too
    Given the following parameters:
      | tekst | 014 |
    When I evaluate outputs "tekst_is_code, tekst_is_14" of "test_value_typing"
    Then the execution succeeds
    Then output "tekst_is_code" is true
    Then output "tekst_is_14" is false

  Scenario: A code with a leading zero is no number
    Given parameter "getal" is "014"
    When I evaluate outputs "getal_is_14" of "test_value_typing"
    Then the execution fails with "expected number for parameter 'getal'"

  Scenario: The same digits without the zero are a number
    Given parameter "getal" is "14"
    When I evaluate outputs "getal_is_14" of "test_value_typing"
    Then the execution succeeds
    Then output "getal_is_14" is true

@tier:core
Feature: A percentage of a number — RFC-055
  PERCENTAGE_OF gives the percentage times the number, divided by a hundred.
  The percentage is written in hundredths: 21 for 21 percent, so a share
  written as 0.21 is 0.21 percent. The result is exact. Nothing rounds it but
  a ROUND, CEIL or FLOOR the rulework writes, and a null or unknown operand is
  treated as in the other arithmetic.

  Laws involved: test_percentage_of. Article 1 takes both operands from the
  fields of a record, article 2 takes a declared rate of a declared amount
  less an exempt part and rounds it, and article 3 reads the percentage from a
  register.

  Background:
    Given the calculation date is "2025-01-01"
    Given parameter "bsn" is "999993653"

  Scenario: A percentage of a number is that many hundredths of it
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                 |
      | 999993653 | {"percentage": 21, "geheel": 10000} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution succeeds
    Then output "deel" equals 2100

  Scenario: A share written as a ratio is read as a percentage
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                   |
      | 999993653 | {"percentage": 0.21, "geheel": 10000} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution succeeds
    Then output "deel" equals 21

  Scenario: The result keeps its decimals
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                |
      | 999993653 | {"percentage": 5.5, "geheel": 333} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution succeeds
    Then output "deel" equals 18.315

  Scenario: More than a hundred percent and a negative number are taken as they are
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                 |
      | 999993653 | {"percentage": 143, "geheel": -200} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution succeeds
    Then output "deel" equals -286

  Scenario: A percentage of an amount is taken of the nested result and rounded only where the rulework says
    Given parameter "grondslag" is 12345
    When I evaluate outputs "heffing, verschuldigde_heffing" of "test_percentage_of"
    Then the execution succeeds
    # 21 percent of 2345 cents.
    Then output "heffing" equals 492.45
    Then output "verschuldigde_heffing" equals 492

  Scenario: An absent percentage is refused
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                   |
      | 999993653 | {"percentage": null, "geheel": 10000} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution fails with "operand is null"
    Then the execution fails with "PERCENTAGE_OF"

  Scenario: An absent number to take the percentage of is refused
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | rij                                |
      | 999993653 | {"percentage": 21, "geheel": null} |
    When I evaluate "deel" of "test_percentage_of"
    Then the execution fails with "operand is null"
    Then the execution fails with "PERCENTAGE_OF"

  Scenario: An unknown percentage makes the result unknown
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | kortingspercentage |
      | 999993653 |                    |
    When I evaluate "korting" of "test_percentage_of"
    Then the execution succeeds
    Then output "korting" is unknown for lack of "kortingspercentage"

  Scenario: A known percentage from the register is taken of the amount
    Given the following "register" data with key "bsn" for law "test_percentage_of":
      | bsn       | kortingspercentage |
      | 999993653 | 12.5               |
    When I evaluate "korting" of "test_percentage_of"
    Then the execution succeeds
    Then output "korting" equals 5000

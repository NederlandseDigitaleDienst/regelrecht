import { describe, it, expect } from 'vitest';
import { parseFeature } from './parser';

/** `value`, after asserting it is there: a missing value fails the test at this point. */
function defined<T>(value: T | null | undefined): T {
  expect(value).toBeDefined();
  expect(value).not.toBeNull();
  return value as T;
}

describe('parseFeature', () => {
  it('parses a simple feature', () => {
    const text = `
Feature: Simple test

  Scenario: Hello world
    Given the calculation date is "2025-01-01"
    When I evaluate "output" of "law_id"
    Then the execution succeeds
`;

    const result = parseFeature(text);
    expect(result.feature).toBe('Simple test');
    expect(result.scenarios).toHaveLength(1);
    expect(defined(result.scenarios[0]).name).toBe('Hello world');
    expect(defined(result.scenarios[0]).steps).toHaveLength(3);
    expect(defined(defined(result.scenarios[0]).steps[0]).keyword).toBe('Given');
    expect(defined(defined(result.scenarios[0]).steps[0]).text).toBe('the calculation date is "2025-01-01"');
  });

  it('parses background steps', () => {
    const text = `
Feature: With background

  Background:
    Given the calculation date is "2025-01-01"

  Scenario: Test
    When I evaluate "x" of "y"
`;

    const result = parseFeature(text);
    expect(result.background).toHaveLength(1);
    expect(defined(defined(result.background)[0]).keyword).toBe('Given');
    expect(result.scenarios).toHaveLength(1);
  });

  it('parses data tables', () => {
    const text = `
Feature: Data tables

  Scenario: With table
    Given the following "data" data with key "bsn":
      | bsn | name  |
      | 123 | Alice |
      | 456 | Bob   |
`;

    const result = parseFeature(text);
    const step = defined(defined(result.scenarios[0]).steps[0]);
    expect(step.dataTable).toBeDefined();
    const dataTable = defined(step.dataTable);
    expect(dataTable).toHaveLength(3);
    expect(dataTable[0]).toEqual(['bsn', 'name']);
    expect(dataTable[1]).toEqual(['123', 'Alice']);
  });

  it('returns empty result for empty feature', () => {
    const text = 'Feature: Empty';
    const result = parseFeature(text);
    expect(result.feature).toBe('Empty');
    expect(result.scenarios).toHaveLength(0);
  });
});

describe('comments between scenarios', () => {
  it('go by their indentation', () => {
    const text = `Feature: F

  Scenario: One
    Given parameter "a" is 1
    # Given parameter "b" is 2

  # About two
  Scenario: Two
    Given parameter "a" is 1
    # last
`;
    const [one, two] = parseFeature(text).scenarios;
    expect(one!.comments).toEqual(['# Given parameter "b" is 2']);
    expect(two!.leadingComments).toEqual(['# About two']);
    expect(two!.comments).toEqual(['# last']);
  });

  it('stay with the scenario whose tags they stand below', () => {
    const text = `Feature: F

  Scenario: One
    Given parameter "a" is 1

  @t1
    # About two
  @t2
  # Also about two
  Scenario: Two
    Given parameter "a" is 1
`;
    const [one, two] = parseFeature(text).scenarios;
    expect(one!.comments).toBeUndefined();
    expect(two!.leadingComments).toEqual(['# About two', '# Also about two']);
  });
});

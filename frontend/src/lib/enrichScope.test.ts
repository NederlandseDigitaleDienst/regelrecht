import { describe, it, expect } from 'vitest';
import { runTouchesArticle } from './enrichScope';

describe('runTouchesArticle', () => {
  it('counts a run for the whole regelwerk as touching every article', () => {
    expect(runTouchesArticle(null, '5')).toBe(true);
    expect(runTouchesArticle(undefined, '5')).toBe(true);
    expect(runTouchesArticle([], '5')).toBe(true);
  });

  it('leaves an article the run was not asked for alone', () => {
    expect(runTouchesArticle(['3', '4'], '5')).toBe(false);
  });

  it('touches the articles the run was asked for, also as a number', () => {
    expect(runTouchesArticle(['3', '5'], '5')).toBe(true);
    expect(runTouchesArticle(['5'], 5)).toBe(true);
  });

  it('follows what the harvest hung under an article, not a longer number', () => {
    expect(runTouchesArticle(['69'], '69.1')).toBe(true);
    expect(runTouchesArticle(['69.1'], '69')).toBe(true);
    expect(runTouchesArticle(['69'], '690')).toBe(false);
  });

  it('touches no article when none is open', () => {
    expect(runTouchesArticle(['3'], null)).toBe(false);
  });
});

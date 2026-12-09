import { describe, expect, it } from 'vitest';
import { onder } from './basis';

describe('onder', () => {
  it('leaves a path at the root as it is', () => {
    expect(onder('/', '/api/ik')).toBe('/api/ik');
  });

  it('puts a path under the prefix of the build', () => {
    expect(onder('/regelhet/', '/api/ik')).toBe('/regelhet/api/ik');
    expect(onder('/regelhet', '/auth/logout')).toBe('/regelhet/auth/logout');
  });
});

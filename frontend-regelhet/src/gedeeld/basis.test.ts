import { describe, expect, it } from 'vitest';
import { basisVan, onder } from './basis';

describe('onder', () => {
  it('leaves a path at the root as it is', () => {
    expect(onder('/', '/api/ik')).toBe('/api/ik');
  });

  it('puts a path under the prefix of the build', () => {
    expect(onder('/regelhet/', '/api/ik')).toBe('/regelhet/api/ik');
    expect(onder('/regelhet', '/auth/logout')).toBe('/regelhet/auth/logout');
  });
});

describe('basisVan', () => {
  it('takes the path the server named in the page', () => {
    const doc = document.implementation.createHTMLDocument('x');
    const meta = doc.createElement('meta');
    meta.setAttribute('name', 'regelhet-basis');
    meta.setAttribute('content', '/regelhet/ggd/');
    doc.head.append(meta);
    expect(basisVan(doc, './')).toBe('/regelhet/ggd/');
  });

  it('keeps the base of the build without one', () => {
    const doc = document.implementation.createHTMLDocument('x');
    expect(basisVan(doc, '/regelhet/')).toBe('/regelhet/');
    expect(basisVan(undefined, '/')).toBe('/');
  });
});

import { describe, expect, it } from 'vitest';
import { focusFirstError } from './formErrors';

function form(html: string): HTMLFormElement {
  const f = document.createElement('form');
  f.innerHTML = html;
  document.body.replaceChildren(f);
  return f;
}

describe('focusFirstError', () => {
  it('marks a control that names an unmet requirement invalid and focuses the first invalid control', () => {
    const f = form('<input id="a"><input id="b" unmet="b-iban"><input id="c" unmet="c-email">');
    const first = focusFirstError(f);
    expect(first?.id).toBe('b');
    expect(document.activeElement?.id).toBe('b');
    expect(f.querySelector('#b')?.hasAttribute('invalid')).toBe(true);
    expect(f.querySelector('#c')?.hasAttribute('invalid')).toBe(true);
    expect(f.querySelector('#a')?.hasAttribute('invalid')).toBe(false);
  });

  it('focuses a control the browser marked before one the app named, in document order', () => {
    const f = form('<input id="a" invalid><input id="b" unmet="b-iban">');
    expect(focusFirstError(f)?.id).toBe('a');
  });

  it('leaves a control alone whose `unmet` is empty', () => {
    const f = form('<input id="a" unmet="">');
    expect(focusFirstError(f)).toBeNull();
    expect(f.querySelector('#a')?.hasAttribute('invalid')).toBe(false);
  });

  it('does nothing without a form', () => {
    expect(focusFirstError(null)).toBeNull();
  });
});

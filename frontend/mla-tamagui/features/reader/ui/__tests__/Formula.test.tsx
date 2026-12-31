// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import Formula from '../Formula';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('Given a narrow History row, when the equation wraps, then every term remains in order', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // jsdom creates MathML elements without the browser's style property.
  const create = document.createElementNS.bind(document);
  vi.spyOn(document, 'createElementNS').mockImplementation((namespace, name) => {
    const node = create(namespace, name);
    if (!('style' in node)) Object.defineProperty(node, 'style', { value: {} });
    return node;
  });
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    }
  );
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(200);
  vi.spyOn(Element.prototype, 'scrollWidth', 'get').mockImplementation(function (this: Element) {
    return this.querySelectorAll('math').length > 1 ? 200 : 400;
  });
  const container = document.createElement('div');
  const root = createRoot(container);
  try {
    act(() =>
      root.render(
        <Formula
          expression={String.raw`dp[j+1]=dp[j]\land\text{dictionary word }s[j:j+1]\text{ exists}`}
          fallback="unrendered"
          compact
        />
      )
    );
    const lines = [...container.querySelectorAll('math')];
    expect(lines.length).toBeGreaterThan(1);
    expect(
      lines
        .map((line) => line.textContent)
        .join('')
        .replace(/\s/g, '')
    ).toBe('dp[j+1]=dp[j]∧dictionarywords[j:j+1]exists');
  } finally {
    act(() => root.unmount());
  }
});
